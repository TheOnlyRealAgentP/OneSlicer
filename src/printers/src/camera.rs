//! Pictures from the cameras in and at printers.

use crate::error::{Error, Kind, Result};
use crate::json::Look;
use crate::model::CameraKind;
use crate::net::http::Http;
use crate::net::{Conn, Net};
use crate::secret::Secret;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::time::Duration;

/// More than any printer camera makes.
pub const PICTURE_MAX: usize = 8 << 20;

/// Where the pictures come from.
#[derive(Clone, Debug)]
pub enum Camera {
    /// Bambu Lab A1 and P1: pictures over an encrypted connection of their own kind.
    Bambu { net: Net, host: String, port: u16, serial: String, code: Secret },
    /// An endless answer with one JPEG after the other.
    Stream { http: Http, path: String },
    /// One JPEG per question.
    Snapshots { http: Http, path: String, every: Duration },
    /// For a video player. The address has the access code in it.
    Rtsp { url: Secret },
    /// The printer wants the greeting of a WebRTC player here.
    WebRtc { http: Http, path: String },
}

impl Camera {
    pub fn kind(&self) -> CameraKind {
        match self {
            Camera::Bambu { .. } | Camera::Stream { .. } => CameraKind::Pictures,
            Camera::Snapshots { .. } => CameraKind::Snapshots,
            Camera::Rtsp { .. } => CameraKind::Rtsp,
            Camera::WebRtc { .. } => CameraKind::WebRtc,
        }
    }

    /// For the app. The address of a video has a secret in it, so it is given only here and marked as such.
    pub fn json(&self) -> Value {
        match self {
            Camera::Rtsp { url } => json!({"kind": self.kind().name(), "url": url.expose(), "secret": true}),
            _ => json!({"kind": self.kind().name()}),
        }
    }

    /// Fetches pictures and hands them to `show` until it returns false, the switch goes off or the connection ends.
    pub fn watch(&self, show: &mut dyn FnMut(&[u8]) -> bool) -> Result<()> {
        match self {
            Camera::Bambu { net, host, port, serial, code } => {
                let mut conn = net.tls(host, *port, Some(serial))?;
                conn.write_all(&greeting(code)).map_err(Error::from)?;
                conn.flush().map_err(Error::from)?;
                bambu(&mut conn, show)
            }
            Camera::Stream { http, path } => {
                let (head, mut stream, _) = http.get(path).open()?;
                if head.status != 200 {
                    return Err(Error::new(Kind::Unsupported).say("The camera does not answer.").detail(format!("HTTP {}", head.status)));
                }
                stream.conn().set_until(None);
                let mut cutter = Cutter::default();
                let mut piece = vec![0; 32 * 1024];
                loop {
                    let count = stream.read(&mut piece).map_err(Error::from)?;
                    if count == 0 {
                        return Err(Error::new(Kind::Lost).detail("the pictures ended"));
                    }
                    cutter.add(&piece[..count]);
                    while let Some(picture) = cutter.next()? {
                        if !show(&picture) {
                            return Ok(());
                        }
                    }
                }
            }
            Camera::Snapshots { http, path, every } => loop {
                let reply = http.get(path).max(PICTURE_MAX).send()?.good()?;
                if is_picture(&reply.body) && !show(&reply.body) {
                    return Ok(());
                }
                http.net.stop.wait(*every)?;
            },
            Camera::Rtsp { .. } | Camera::WebRtc { .. } => Err(Error::new(Kind::Unsupported).detail("no single pictures")),
        }
    }

    /// Passes the greeting (SDP offer) of a WebRTC player on and returns the printer's answer.
    pub fn greet(&self, offer: &str) -> Result<String> {
        let Camera::WebRtc { http, path } = self else { return Err(Error::new(Kind::Unsupported).detail("not a WebRTC camera")) };
        let body = STANDARD.encode(json!({"type": "offer", "sdp": offer}).to_string());
        let reply = http.post(path).bytes("text/plain", body.into_bytes()).send()?.good()?;
        let text = reply.text();
        let answer = STANDARD
            .decode(text.trim())
            .ok()
            .and_then(|bytes| crate::json::parse(&bytes).ok())
            // some firmware answers with bare JSON
            .or_else(|| reply.json().ok())
            .ok_or_else(|| Error::new(Kind::Protocol).detail("the camera's answer cannot be read"))?;
        answer.raw("sdp").map(str::to_owned).ok_or_else(|| Error::new(Kind::Protocol).detail("the camera's answer has no description"))
    }
}

fn is_picture(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xd8, 0xff]) || bytes.starts_with(b"\x89PNG")
}

/// The 80 bytes a Bambu Lab camera wants to see first.
fn greeting(code: &Secret) -> Vec<u8> {
    let mut out = Vec::with_capacity(80);
    for number in [0x40u32, 0x3000, 0, 0] {
        out.extend_from_slice(&number.to_le_bytes());
    }
    for text in [crate::family::bambu::USER, code.expose()] {
        let mut field = [0; 32];
        let bytes = &text.as_bytes()[..text.len().min(32)];
        field[..bytes.len()].copy_from_slice(bytes);
        out.extend_from_slice(&field);
    }
    out
}

/// Each picture has 16 bytes in front; the first four are its size.
fn bambu(conn: &mut Conn, show: &mut dyn FnMut(&[u8]) -> bool) -> Result<()> {
    let mut first = true;
    loop {
        let mut head = [0; 16];
        if let Err(e) = conn.read_exact(&mut head) {
            let error = Error::from(e);
            // a wrong code is answered by hanging up
            return Err(if first && error.kind == Kind::Lost {
                Error::new(Kind::Secret)
                    .say("The camera did not accept the access code.")
                    .hint("Check the access code, and that the camera is allowed in the printer's settings.")
            } else {
                error
            });
        }
        let size = picture_size(&head)?;
        let mut picture = vec![0; size];
        conn.read_exact(&mut picture).map_err(Error::from)?;
        first = false;
        if is_picture(&picture) && !show(&picture) {
            return Ok(());
        }
    }
}

/// The size in the 16 bytes in front of a picture.
pub fn picture_size(head: &[u8; 16]) -> Result<usize> {
    let size = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
    if size == 0 || size > PICTURE_MAX { Err(Error::new(Kind::Protocol).detail(format!("picture of {size} bytes"))) } else { Ok(size) }
}

/// Cuts a stream into JPEG pictures by the marks inside them. The lines between the pictures are not looked at, because
/// many printers get them wrong.
#[derive(Default)]
pub struct Cutter {
    buf: Vec<u8>,
    /// How far the picture at the start of `buf` has been looked through.
    at: usize,
    /// Inside the image data, where only the end mark counts.
    data: bool,
}

impl Cutter {
    pub fn add(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// The next whole picture, if there is one.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Result<Option<Vec<u8>>> {
        loop {
            if self.at == 0 {
                match self.buf.windows(3).position(|w| w == [0xff, 0xd8, 0xff]) {
                    Some(start) => {
                        self.buf.drain(..start);
                        self.at = 2;
                        self.data = false;
                    }
                    None => {
                        let keep = self.buf.len().min(2);
                        self.buf.drain(..self.buf.len() - keep);
                        return Ok(None);
                    }
                }
            }
            match self.walk() {
                Step::Done(end) => {
                    let picture = self.buf.drain(..end).collect();
                    self.at = 0;
                    return Ok(Some(picture));
                }
                Step::More if self.buf.len() > PICTURE_MAX => {
                    return Err(Error::new(Kind::Protocol).detail("endless picture"));
                }
                Step::More => return Ok(None),
                Step::Broken => {
                    // not a picture after all, look further on
                    self.buf.drain(..2);
                    self.at = 0;
                }
            }
        }
    }

    fn walk(&mut self) -> Step {
        loop {
            let rest = &self.buf[self.at..];
            if self.data {
                // inside image data an 0xff is followed by 0 or a restart mark, anything else ends it
                let Some(mark) = rest.windows(2).position(|w| w[0] == 0xff && w[1] != 0 && w[1] != 0xff && !(0xd0..=0xd7).contains(&w[1]))
                else {
                    self.at = self.buf.len().saturating_sub(1).max(self.at);
                    return Step::More;
                };
                self.at += mark;
                self.data = false;
                continue;
            }
            let [first, kind, ..] = rest[..] else { return Step::More };
            match (first, kind) {
                (0xff, 0xff) => self.at += 1,
                (0xff, 0xd9) => return Step::Done(self.at + 2),
                (0xff, 0x01 | 0xd0..=0xd7) => self.at += 2,
                // these are not used by any picture, so it was noise that only looked like a beginning
                (0xff, 0xd8 | 0..0xc0) => return Step::Broken,
                (0xff, kind) => {
                    let Some(size) = rest.get(2..4) else { return Step::More };
                    let size = usize::from(u16::from_be_bytes([size[0], size[1]]));
                    if size < 2 {
                        return Step::Broken;
                    }
                    if rest.len() < 2 + size {
                        return Step::More;
                    }
                    self.at += 2 + size;
                    self.data = kind == 0xda;
                }
                _ => return Step::Broken,
            }
        }
    }
}

enum Step {
    Done(usize),
    More,
    Broken,
}

/// A small valid JPEG frame for tests and the printers made of code (gray, 8 x 8), with `id` in a comment.
pub fn test_picture(id: u32) -> Vec<u8> {
    let mut out = vec![0xff, 0xd8, 0xff, 0xe0, 0, 16];
    out.extend_from_slice(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
    out.extend_from_slice(&[0xff, 0xfe, 0, 6]);
    out.extend_from_slice(&id.to_be_bytes());
    out.extend_from_slice(&[0xff, 0xdb, 0, 67, 0]);
    out.extend_from_slice(&[1; 64]);
    out.extend_from_slice(&[0xff, 0xc0, 0, 11, 8, 0, 8, 0, 8, 1, 1, 0x11, 0]);
    // one Huffman table with the single code "0" for each of DC and AC
    for class in [0x00, 0x10] {
        out.extend_from_slice(&[0xff, 0xc4, 0, 20, class, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
    out.extend_from_slice(&[0xff, 0xda, 0, 8, 1, 1, 0, 0, 63, 0, 0x3f, 0xff, 0xd9]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn greeting_of_the_documentation() {
        let out = greeting(&Secret::new("12345678"));
        assert_eq!(out.len(), 80);
        assert_eq!(out[..16], [0x40, 0, 0, 0, 0, 0x30, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!((&out[16..21], &out[48..57]), (&b"bblp\0"[..], &b"12345678\0"[..]));
        assert_eq!(greeting(&Secret::new("x".repeat(100))).len(), 80);
    }

    #[test]
    fn sizes() {
        let head = |size: u32| {
            let mut head = [0; 16];
            head[..4].copy_from_slice(&size.to_le_bytes());
            picture_size(&head)
        };
        assert_eq!(head(1234).unwrap(), 1234);
        assert!(head(0).is_err() && head(u32::MAX).is_err());
    }

    /// A picture with a small picture inside (as cameras put previews in) and marks in its data.
    fn tricky(id: u32) -> Vec<u8> {
        let inner = test_picture(7);
        let mut out = vec![0xff, 0xd8, 0xff, 0xe1];
        out.extend_from_slice(&(inner.len() as u16 + 2).to_be_bytes());
        out.extend_from_slice(&inner);
        let plain = test_picture(id);
        let data = plain.len() - 3;
        out.extend_from_slice(&plain[2..data]);
        out.extend_from_slice(&[0x12, 0xff, 0x00, 0xd9, 0xff, 0xd3, 0x44, 0xff, 0xff, 0xd9]);
        out
    }

    fn cut(bytes: &[u8], step: usize) -> Vec<Vec<u8>> {
        let mut cutter = Cutter::default();
        let mut out = Vec::new();
        for piece in bytes.chunks(step) {
            cutter.add(piece);
            while let Some(picture) = cutter.next().unwrap() {
                out.push(picture);
            }
        }
        out
    }

    #[test]
    fn pictures_with_and_without_good_manners() {
        let (a, b, c) = (test_picture(1), tricky(2), test_picture(3));
        let mut stream = b"--wrong\r\nContent-Type: image/jpeg\r\nContent-Length: 99999\r\n\r\n".to_vec();
        for picture in [&a, &b, &c] {
            stream.extend_from_slice(picture);
            stream.extend_from_slice(b"\r\n--x\r\n\xff\xd8\xffnot a picture\r\n\r\n");
        }
        for step in [1, 2, 3, 7, 64, 100_000] {
            assert_eq!(cut(&stream, step), [a.clone(), b.clone(), c.clone()], "in steps of {step}");
        }
    }

    #[test]
    fn endless_pictures_are_refused() {
        let mut cutter = Cutter::default();
        cutter.add(&test_picture(1)[..60]);
        cutter.add(&[0xff, 0xda, 0, 2]);
        cutter.add(&vec![0; PICTURE_MAX + 1]);
        let mut result = cutter.next();
        // the start may have been taken for a broken picture, then the rest is just noise and thrown away
        if matches!(result, Ok(None)) {
            assert!(cutter.buf.len() <= PICTURE_MAX);
            let mut cutter = Cutter::default();
            let picture = test_picture(1);
            cutter.add(&picture[..picture.len() - 2]);
            cutter.add(&vec![0; PICTURE_MAX + 1]);
            result = cutter.next();
        }
        assert_eq!(result.unwrap_err().kind, Kind::Protocol);
    }

    proptest! {
        #[test]
        fn noise_between_pictures_does_not_matter(noise in proptest::collection::vec(any::<u8>(), 0..100), step in 1usize..50) {
            // an 0xff at the end of the noise could join the picture
            let noise: Vec<u8> = noise.into_iter().filter(|b| *b != 0xff).collect();
            let picture = tricky(9);
            let stream = [noise.as_slice(), &picture, &noise, &picture].concat();
            prop_assert_eq!(cut(&stream, step), vec![picture.clone(), picture]);
        }

        #[test]
        fn any_bytes_are_handled(bytes in proptest::collection::vec(prop_oneof![Just(0xffu8), Just(0xd8), Just(0xd9), Just(0xda), any::<u8>()], 0..400), step in 1usize..50) {
            cut(&bytes, step);
        }
    }
}
