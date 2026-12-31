//! The page's side for programs: the same conversation as in a browser, over an ordinary socket. For the tests and the
//! command line.

use crate::talk::{Next, Pair, Talk};
use crate::wire::*;
use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};
use tungstenite::client::IntoClientRequest;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, Message, WebSocket};

fn gone() -> Trouble {
    Trouble::new("gone", "The connection to the station has ended.", "")
}

/// A connection to a station, with nothing said yet.
pub struct Socket(pub WebSocket<TcpStream>);

impl Socket {
    /// `origin` is the web page this program speaks for.
    pub fn connect(address: &str, origin: &str) -> Result<Self, Trouble> {
        let none = |_| Trouble::new("unreachable", "No print station answered.", "Check the address and that it is switched on.");
        let (host, port) = place(address)?;
        let to = (host.trim_matches(['[', ']']), port).to_socket_addrs().ok().and_then(|mut a| a.next()).ok_or(()).map_err(none)?;
        let stream = TcpStream::connect_timeout(&to, Duration::from_secs(5)).map_err(|_| none(()))?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(20)));
        let mut request = format!("ws://{host}:{port}/").into_client_request().map_err(|_| none(()))?;
        let fields = request.headers_mut();
        fields.insert("Origin", origin.parse().map_err(|_| none(()))?);
        fields.insert("Sec-WebSocket-Protocol", PROTOCOL.parse().map_err(|_| none(()))?);
        let config = WebSocketConfig::default().max_message_size(Some(LONGEST)).max_frame_size(Some(LONGEST));
        let (socket, _) = tungstenite::client::client_with_config(request, stream, Some(config))
            .map_err(|_| Trouble::new("refused", "The station does not take part.", ""))?;
        Ok(Self(socket))
    }

    pub fn send(&mut self, bytes: Vec<u8>) -> Result<(), Trouble> {
        self.0.send(Message::binary(bytes)).map_err(|_| gone())
    }

    /// The next message, `None` when none comes in time.
    pub fn next(&mut self, wait: Duration) -> Result<Option<Vec<u8>>, Trouble> {
        let until = Instant::now() + wait;
        loop {
            let left = until.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
            let _ = self.0.get_ref().set_read_timeout(Some(left));
            match self.0.read() {
                Ok(Message::Binary(bytes)) => return Ok(Some(bytes.to_vec())),
                Ok(Message::Ping(_) | Message::Pong(_)) => {}
                Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                _ => return Err(gone()),
            }
            if Instant::now() >= until {
                return Ok(None);
            }
        }
    }
}

const ANSWER: Duration = Duration::from_secs(10);

pub fn pair(address: &str, origin: &str, code: &str, label: &str) -> Result<Pass, Trouble> {
    let mut socket = Socket::connect(address, origin)?;
    let (mut pair, first) = Pair::new(address, code, label);
    socket.send(first)?;
    loop {
        match pair.take(&socket.next(ANSWER)?.ok_or_else(gone)?)? {
            Next::Send(bytes) => socket.send(bytes)?,
            Next::Done(pass) => return Ok(pass),
        }
    }
}

pub struct Client {
    pub socket: Socket,
    pub talk: Talk,
    /// what was heard while waiting for an answer
    pub news: Vec<News>,
}

impl Client {
    pub fn open(pass: &Pass, origin: &str) -> Result<(Self, Welcome), Trouble> {
        let mut socket = Socket::connect(&pass.address, origin)?;
        let (mut talk, first) = Talk::new(pass)?;
        socket.send(first)?;
        while !talk.is_open() {
            talk.take(&socket.next(ANSWER)?.ok_or_else(gone)?)?;
        }
        let mut client = Self { socket, talk, news: Vec::new() };
        match client.ask(Request::Hello)? {
            Outcome::Welcome(welcome) => Ok((client, welcome)),
            _ => Err(Refusal::Version.into()),
        }
    }

    pub fn ask(&mut self, what: Request) -> Result<Outcome, Trouble> {
        let (number, messages) = self.talk.ask(what)?;
        for m in messages {
            self.socket.send(m)?;
        }
        let until = Instant::now() + ANSWER;
        while Instant::now() < until {
            match self.hear(until.saturating_duration_since(Instant::now()))? {
                Some(Reply::To { n, is: Outcome::No(trouble) }) if n == number => return Err(trouble),
                Some(Reply::To { n, is }) if n == number => return Ok(is),
                Some(Reply::News(news)) => self.news.push(news),
                _ => {}
            }
        }
        Err(Trouble::new("timeout", "The station does not answer.", ""))
    }

    fn hear(&mut self, wait: Duration) -> Result<Option<Reply>, Trouble> {
        match self.socket.next(wait)? {
            Some(bytes) => self.talk.take(&bytes),
            None => Ok(None),
        }
    }

    pub fn next_news(&mut self, wait: Duration) -> Result<Option<News>, Trouble> {
        if !self.news.is_empty() {
            return Ok(Some(self.news.remove(0)));
        }
        let until = Instant::now() + wait;
        while Instant::now() < until {
            if let Some(Reply::News(news)) = self.hear(until.saturating_duration_since(Instant::now()))? {
                return Ok(Some(news));
            }
        }
        Ok(None)
    }

    /// Sends the file and follows it to the end.
    pub fn print(&mut self, order: Order, file: &[u8], tell: &mut dyn FnMut(&Job)) -> Result<Job, Trouble> {
        let Outcome::Job(job) = self.ask(Request::Print(Order { size: file.len() as u64, ..order }))? else {
            return Err(Refusal::Version.into());
        };
        let (mut sent, mut taken) = (0, 0);
        loop {
            while sent < file.len() && (sent as u64) < taken + WINDOW {
                let piece = &file[sent..file.len().min(sent + Talk::PIECE)];
                let sealed = self.talk.piece(piece)?;
                self.socket.send(sealed)?;
                sent += piece.len();
            }
            match self.next_news(Duration::from_secs(60))?.ok_or_else(gone)? {
                News::Taken { job: of, bytes } if of == job.job => taken = bytes,
                News::Job(now) if now.job == job.job => {
                    tell(&now);
                    if now.stage.is_end() {
                        return Ok(now);
                    }
                }
                News::Bye => return Err(gone()),
                _ => {}
            }
        }
    }
}
