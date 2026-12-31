//! The page's side of a conversation, without a network: bytes in, bytes out. Whoever has a WebSocket can use it.

use crate::crypt::{Id, Opening, PIECE, PROOF as PROOF_LENGTH, Pairing, Session};
use crate::wire::*;
use serde::Deserialize;

/// Pairing, seen from the page.
pub struct Pair {
    pairing: Option<Pairing>,
    paired: Option<crate::crypt::Paired>,
    label: String,
    address: String,
}

/// What to do after a message of the station.
pub enum Next<T> {
    /// send this and wait on
    Send(Vec<u8>),
    /// finished
    Done(T),
}

fn message(kind: u8, content: &[u8]) -> Vec<u8> {
    [&[kind], content].concat()
}

/// The station answered with something that is no answer: another program, or somebody in between.
fn odd() -> Trouble {
    Trouble::new("protocol", "This does not sound like a print station.", "Check the address.")
}

fn refusal(content: &[u8]) -> Trouble {
    #[derive(Deserialize)]
    struct Why {
        why: Refusal,
    }
    serde_json::from_slice::<Why>(content).map_or_else(|_| odd(), |w| w.why.into())
}

#[derive(serde::Serialize, Deserialize)]
pub(crate) struct Given {
    pub id: Id,
    pub name: String,
}

impl Pair {
    /// `label` is how the station lists this browser: "Chrome on Windows". The bytes are the first message.
    pub fn new(address: &str, code: &str, label: &str) -> (Self, Vec<u8>) {
        let (pairing, share) = Pairing::new(code, true);
        let new = Self { pairing: Some(pairing), paired: None, label: tidy(label, 40), address: address.trim().into() };
        (new, message(PAIR, &share))
    }

    pub fn take(&mut self, bytes: &[u8]) -> Result<Next<Pass>, Trouble> {
        match (bytes.split_first(), self.pairing.take(), self.paired.take()) {
            (Some((&REFUSED, content)), ..) => Err(refusal(content)),
            (Some((&PAIR, share)), Some(pairing), _) => {
                let paired = pairing.finish(share).map_err(|_| odd())?;
                let proof = paired.prove(true, self.label.as_bytes());
                self.paired = Some(paired);
                Ok(Next::Send(message(PROOF, &[&proof, self.label.as_bytes()].concat())))
            }
            (Some((&PROOF, content)), _, Some(paired)) if content.len() > PROOF_LENGTH => {
                let (proof, about) = content.split_at(PROOF_LENGTH);
                paired.check(false, about, proof).map_err(|_| odd())?;
                let given: Given = serde_json::from_slice(about).map_err(|_| odd())?;
                Ok(Next::Done(Pass { address: self.address.clone(), station: tidy(&given.name, 60), id: given.id, key: paired.key() }))
            }
            _ => Err(odd()),
        }
    }
}

/// An encrypted conversation, seen from the page.
pub struct Talk {
    opening: Option<Opening>,
    session: Option<Session>,
    text: Vec<u8>,
    next: u64,
}

impl Talk {
    /// The bytes are the first message.
    pub fn new(pass: &Pass) -> Result<(Self, Vec<u8>), Trouble> {
        let (opening, first) = Opening::new(&pass.id, &pass.key).map_err(|_| odd())?;
        Ok((Self { opening: Some(opening), session: None, text: Vec::new(), next: 0 }, message(OPEN, &[&pass.id.0[..], &first].concat())))
    }

    pub fn is_open(&self) -> bool {
        self.session.is_some()
    }

    /// Takes a message of the station. `None`: nothing to tell, such as the first half of a long text, or that it is open.
    pub fn take(&mut self, bytes: &[u8]) -> Result<Option<Reply>, Trouble> {
        match (bytes.split_first(), &mut self.session) {
            (Some((&REFUSED, content)), None) => Err(refusal(content)),
            (Some((&OPEN, answer)), None) => {
                let opening = self.opening.take().ok_or_else(odd)?;
                self.session = Some(opening.finish(answer).map_err(|_| odd())?);
                Ok(None)
            }
            (Some((&SEALED, sealed)), Some(session)) => {
                let plain = session
                    .open(sealed)
                    .map_err(|_| Trouble::new("protocol", "The connection to the station was disturbed.", "Try again."))?;
                let (&kind, content) = plain.split_first().ok_or_else(odd)?;
                gather(&mut self.text, kind, content)
                    .map_err(|()| odd())?
                    .map(|text| serde_json::from_slice(&text).map_err(|_| Refusal::Version.into()))
                    .transpose()
            }
            _ => Err(odd()),
        }
    }

    /// The messages that ask for `what`, and the number its answer will have.
    pub fn ask(&mut self, what: Request) -> Result<(u64, Vec<Vec<u8>>), Trouble> {
        self.next += 1;
        let n = self.next;
        let text = serde_json::to_vec(&Asked { n, what }).map_err(|_| odd())?;
        Ok((n, seal_text(self.session.as_mut().ok_or_else(odd)?, &text)?))
    }

    /// A piece of the file, at most [`Talk::PIECE`] bytes. Only after the answer [`Outcome::Job`].
    pub fn piece(&mut self, bytes: &[u8]) -> Result<Vec<u8>, Trouble> {
        seal(self.session.as_mut().ok_or_else(odd)?, FILE, bytes)
    }

    pub const PIECE: usize = PIECE - 1;
}

fn seal(session: &mut Session, kind: u8, content: &[u8]) -> Result<Vec<u8>, Trouble> {
    Ok(message(SEALED, &session.seal(&message(kind, content)).map_err(|_| odd())?))
}

pub(crate) fn seal_text(session: &mut Session, text: &[u8]) -> Result<Vec<Vec<u8>>, Trouble> {
    let mut pieces = text.chunks(PIECE - 1).peekable();
    let mut out = Vec::new();
    while let Some(piece) = pieces.next() {
        out.push(seal(session, if pieces.peek().is_some() { MORE } else { TEXT }, piece)?);
    }
    Ok(out)
}

/// Puts a long text together. `Some` when it is complete.
pub(crate) fn gather(text: &mut Vec<u8>, kind: u8, content: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    if !matches!(kind, TEXT | MORE) || text.len() + content.len() > LONGEST_TEXT {
        return Err(());
    }
    text.extend_from_slice(content);
    Ok((kind == TEXT).then(|| std::mem::take(text)))
}
