//! FTP client for sending files: encrypted from the first byte (Bambu Lab) or plain (old Creality Wi-Fi boxes).

use super::http::{Feed, unreadable};
use super::{Conn, Net};
use crate::error::{Error, Kind, Result};
use crate::json;
use crate::secret::Secret;
use std::io::{SeekFrom, Write};
use std::time::{Duration, Instant};

const PIECE: usize = 64 * 1024;
const LINE_MAX: usize = 4096;

pub struct Ftp {
    net: Net,
    host: String,
    port: u16,
    /// The name for the encryption (the serial number); `None` for a plain connection.
    name: Option<String>,
    control: Conn,
    buf: Vec<u8>,
}

/// One answer: `226 Transfer complete`, also over several lines (`220-hello` ... `220 end`).
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub code: u16,
    pub text: String,
}

impl Answer {
    /// Takes one answer off the front of `buf`. `Ok(None)`: more is needed.
    pub fn take(buf: &mut Vec<u8>) -> Result<Option<Self>> {
        let mut first: Option<(u16, String)> = None;
        let mut at = 0;
        while let Some(length) = buf[at..].iter().position(|&b| b == b'\n') {
            if length > LINE_MAX {
                return Err(broken("endless line"));
            }
            let line = String::from_utf8_lossy(&buf[at..at + length]).trim_end().to_owned();
            at += length + 1;
            let code = line.get(..3).filter(|c| c.bytes().all(|b| b.is_ascii_digit())).and_then(|c| c.parse::<u16>().ok());
            let more = line.as_bytes().get(3) == Some(&b'-');
            match (&first, code) {
                (None, Some(code)) if more => first = Some((code, line[4..].to_owned())),
                (None, Some(code)) => {
                    let text = json::clean(line.get(4..).unwrap_or_default());
                    buf.drain(..at);
                    return Ok(Some(Self { code, text }));
                }
                (Some((want, text)), Some(code)) if *want == code && !more => {
                    let answer = Self { code, text: json::clean(text) };
                    buf.drain(..at);
                    return Ok(Some(answer));
                }
                (Some(_), _) => {}
                (None, None) if line.is_empty() => {}
                (None, None) => return Err(broken("not an FTP server")),
            }
            if at > 16 * LINE_MAX {
                return Err(broken("endless answer"));
            }
        }
        if buf.len() - at > LINE_MAX { Err(broken("endless line")) } else { Ok(None) }
    }

    /// The port in `Entering Passive Mode (1,2,3,4,p1,p2)` or `(|||port|)`. The address in it is never believed.
    pub fn port(&self) -> Option<u16> {
        let inside = self.text.split_once('(')?.1.split(')').next()?;
        if let Some(rest) = inside.strip_prefix("|||") {
            return rest.trim_end_matches('|').parse().ok().filter(|p| *p > 0);
        }
        let numbers: Vec<u16> =
            inside.split(',').map(|n| n.trim().parse::<u8>().map(u16::from)).collect::<std::result::Result<_, _>>().ok()?;
        let [_, _, _, _, high, low] = numbers[..] else { return None };
        Some(high << 8 | low).filter(|p| *p > 0)
    }

    fn error(&self) -> Error {
        let text = self.text.to_lowercase();
        let kind = match self.code {
            421 => Kind::Busy,
            430 | 530 | 532 => Kind::Secret,
            452 | 552 => Kind::Full,
            _ if text.contains("space") || text.contains("full") => Kind::Full,
            425 | 426 => Kind::Lost,
            450 | 451 | 550 | 553 => Kind::Storage,
            502 | 504 => Kind::Unsupported,
            _ => Kind::Refused,
        };
        Error::new(kind).detail(format!("FTP: {} {}", self.code, self.text))
    }
}

fn broken(why: &str) -> Error {
    Error::new(Kind::Protocol).detail(format!("FTP: {why}"))
}

impl Ftp {
    /// Connects and signs in. `name` is given for encrypted connections.
    pub fn open(net: &Net, host: &str, port: u16, name: Option<&str>, user: &str, secret: &Secret) -> Result<Self> {
        let control = match name {
            Some(name) => net.tls(host, port, Some(name))?,
            None => net.tcp(host, port)?,
        };
        let name = name.map(str::to_owned);
        let mut out = Self { net: net.clone(), host: host.to_owned(), port, name, control, buf: Vec::new() };
        out.want(&[220])?;
        let answer = out.ask(&format!("USER {user}"))?;
        match answer.code {
            230 => {}
            331 => {
                // not through `ask`: the password must not get near an error text
                let answer = out.ask_quietly(&format!("PASS {}", secret.expose()))?;
                if !matches!(answer.code, 200..=299) {
                    return Err(Error::new(Kind::Secret).detail(format!("FTP: {}", answer.code)));
                }
            }
            _ => return Err(answer.error()),
        }
        if out.name.is_some() {
            // some servers do not know these but encrypt anyway
            let _ = out.ask("PBSZ 0")?;
            let _ = out.ask("PROT P")?;
        }
        out.command("TYPE I")?;
        Ok(out)
    }

    fn answer(&mut self, wait: Duration) -> Result<Option<Answer>> {
        let end = Instant::now() + wait;
        loop {
            if let Some(answer) = Answer::take(&mut self.buf)? {
                return Ok(Some(answer));
            }
            let mut piece = [0; 1024];
            match self.control.read_within(&mut piece, end.saturating_duration_since(Instant::now()))? {
                Some(0) => return Err(Error::new(Kind::Lost).detail("FTP: the printer hung up")),
                Some(count) => self.buf.extend_from_slice(&piece[..count]),
                None => return Ok(None),
            }
        }
    }

    fn wait_answer(&mut self, wait: Duration) -> Result<Answer> {
        self.answer(wait)?.ok_or_else(|| Error::new(Kind::Timeout).detail("FTP: no answer in time"))
    }

    fn want(&mut self, codes: &[u16]) -> Result<Answer> {
        let answer = self.wait_answer(self.net.limits.reply)?;
        if codes.contains(&answer.code) { Ok(answer) } else { Err(answer.error()) }
    }

    fn ask_quietly(&mut self, line: &str) -> Result<Answer> {
        if line.bytes().any(|b| b < b' ') {
            return Err(Error::new(Kind::Argument).detail("FTP: control characters"));
        }
        self.control.write_all(format!("{line}\r\n").as_bytes()).map_err(Error::from)?;
        self.control.flush().map_err(Error::from)?;
        self.wait_answer(self.net.limits.reply)
    }

    fn ask(&mut self, line: &str) -> Result<Answer> {
        self.ask_quietly(line)
    }

    /// A command that has to work.
    pub fn command(&mut self, line: &str) -> Result<Answer> {
        let answer = self.ask(line)?;
        if matches!(answer.code, 200..=399) { Ok(answer) } else { Err(answer.error()) }
    }

    /// The size of a file on the printer, if it tells.
    pub fn size(&mut self, path: &str) -> Result<Option<u64>> {
        let answer = self.ask(&format!("SIZE {path}"))?;
        Ok((answer.code == 213).then(|| answer.text.trim().parse().ok()).flatten())
    }

    /// True if it is gone now.
    pub fn delete(&mut self, path: &str) -> Result<bool> {
        Ok(matches!(self.ask(&format!("DELE {path}"))?.code, 200..=299))
    }

    fn data(&mut self) -> Result<Conn> {
        let port = match self.ask("PASV")? {
            answer if answer.code == 227 => answer.port(),
            _ => self.command("EPSV")?.port(),
        };
        self.net.tcp(&self.host, port.ok_or_else(|| broken("no port for the file"))?)
    }

    /// Fetches a whole file. `NotFound` if it is not there.
    pub fn download(&mut self, path: &str, max: u64, out: &mut dyn Write) -> Result<u64> {
        let data = self.data()?;
        let answer = self.ask(&format!("RETR {path}"))?;
        if !matches!(answer.code, 125 | 150) {
            return Err(if answer.code == 550 { Error::new(Kind::NotFound).detail("FTP: 550") } else { answer.error() });
        }
        let mut data = match &self.name {
            Some(name) => self.net.encrypt(data, &self.host, self.port, Some(name.as_str()))?,
            None => data,
        };
        let mut piece = vec![0; PIECE];
        let mut got = 0;
        loop {
            self.net.stop.check()?;
            match data.read_within(&mut piece, self.net.limits.stall)? {
                Some(0) => break,
                Some(count) => {
                    got += count as u64;
                    if got > max {
                        return Err(Error::new(Kind::File).say("The file on the printer is too large to look into."));
                    }
                    out.write_all(&piece[..count]).map_err(unreadable)?;
                }
                None => return Err(Error::new(Kind::Timeout).detail("FTP: the file stopped coming")),
            }
        }
        drop(data);
        // some servers forget to say that it is over
        match self.answer(Duration::from_secs(5))? {
            Some(answer) if answer.code >= 400 => Err(answer.error()),
            _ => Ok(got),
        }
    }

    /// Sends a file. An unfinished file is taken away again when that is possible.
    pub fn upload(&mut self, path: &str, feed: Feed<'_>) -> Result<()> {
        let out = self.store(path, feed);
        if let Err(e) = &out
            && e.kind != Kind::Canceled
            && !e.broke_link()
        {
            let _ = self.delete(path);
        }
        out
    }

    fn store(&mut self, path: &str, feed: Feed<'_>) -> Result<()> {
        let data = self.data()?;
        let answer = self.ask(&format!("STOR {path}"))?;
        if !matches!(answer.code, 125 | 150) {
            return Err(answer.error());
        }
        let mut data = match &self.name {
            // the key is the one of the control connection, and its session is taken up again: some servers insist on it
            Some(name) => self.net.encrypt(data, &self.host, self.port, Some(name.as_str()))?,
            None => data,
        };
        data.set_idle(self.net.limits.stall);
        if let Err(e) = self.pour(&mut data, feed) {
            if matches!(e.kind, Kind::Canceled | Kind::File) {
                return Err(e);
            }
            // the reason comes over the other connection
            return Err(match self.answer(Duration::from_secs(3)) {
                Ok(Some(answer)) if answer.code >= 400 => answer.error(),
                _ => e,
            });
        }
        data.finish()?;
        // only let go of the connection once the printer has said that it has everything
        let answer = self.wait_answer(self.net.limits.digest);
        drop(data);
        let answer = answer?;
        if matches!(answer.code, 200..=299) { Ok(()) } else { Err(answer.error()) }
    }

    fn pour(&mut self, data: &mut Conn, feed: Feed<'_>) -> Result<()> {
        feed.file.seek(SeekFrom::Start(feed.from)).map_err(unreadable)?;
        let mut piece = vec![0; PIECE];
        let mut sent = 0;
        (feed.told)(0);
        for round in 0u32.. {
            if sent >= feed.size {
                break;
            }
            let want = usize::try_from(feed.size - sent).unwrap_or(PIECE).min(PIECE);
            let count = feed.file.read(&mut piece[..want]).map_err(unreadable)?;
            if count == 0 {
                return Err(Error::new(Kind::File).say("The file became shorter while it was sent."));
            }
            data.write_all(&piece[..count]).map_err(Error::from)?;
            sent += count as u64;
            (feed.told)(sent);
            // does the printer complain already?
            if round % 16 == 15
                && let Some(answer) = self.answer(Duration::from_millis(1))?
                && answer.code >= 400
            {
                return Err(answer.error());
            }
        }
        data.flush().map_err(Error::from)
    }

    pub fn close(mut self) {
        let _ = self.control.write_all(b"QUIT\r\n");
        self.control.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn take(text: &str) -> Result<Option<Answer>> {
        Answer::take(&mut text.as_bytes().to_vec())
    }

    #[test]
    fn answers() {
        assert_eq!(take("220 hello\r\n").unwrap().unwrap(), Answer { code: 220, text: "hello".into() });
        assert_eq!(take("220-one\r\n two\r\n220-three\r\n220 end\r\n").unwrap().unwrap(), Answer { code: 220, text: "one".into() });
        assert_eq!(take("226\r\n").unwrap().unwrap().code, 226);
        assert_eq!(take("220 hel").unwrap(), None);
        assert_eq!(take("220-one\r\n").unwrap(), None);
        assert!(take("SSH-2.0\r\n").is_err());
        assert!(take(&"9".repeat(10_000)).is_err());
        let mut two = b"150 a\r\n226 b\r\n".to_vec();
        assert_eq!(Answer::take(&mut two).unwrap().unwrap().code, 150);
        assert_eq!(Answer::take(&mut two).unwrap().unwrap().code, 226);
        assert!(two.is_empty());
    }

    #[test]
    fn ports() {
        let port = |text: &str| Answer { code: 227, text: text.into() }.port();
        assert_eq!(port("Entering Passive Mode (0,0,0,0,195,80)"), Some(50_000));
        assert_eq!(port("Entering Extended Passive Mode (|||50000|)"), Some(50_000));
        for bad in ["", "(1,2,3,4,5)", "(1,2,3,4,0,0)", "(1,2,3,4,256,1)", "(|||x|)", "(|||0|)", "1,2,3,4,5,6"] {
            assert_eq!(port(bad), None, "{bad}");
        }
    }

    #[test]
    fn errors() {
        let kind = |code, text: &str| Answer { code, text: text.into() }.error().kind;
        assert_eq!(kind(552, ""), Kind::Full);
        assert_eq!(kind(451, "No space left on device"), Kind::Full);
        assert_eq!(kind(550, "Permission denied"), Kind::Storage);
        assert_eq!(kind(421, ""), Kind::Busy);
        assert_eq!(kind(530, ""), Kind::Secret);
    }

    proptest! {
        #[test]
        fn any_bytes_are_handled(mut bytes in proptest::collection::vec(any::<u8>(), 0..200), text in "[0-9]{3}[- ].{0,30}\r\n") {
            let _ = Answer::take(&mut bytes);
            if let Ok(Some(answer)) = take(&text) {
                answer.port();
            }
        }
    }
}
