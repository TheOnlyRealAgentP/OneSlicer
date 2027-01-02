//! Somebody who sees everything that is about to go to a printer and can keep it from going, and what comes back. The
//! app never has one; the program for trying a real printer does (`src/bin/one-printer.rs`), so that nothing leaves it
//! that is not on its list, whatever the rest of this crate would like to send.

use crate::error::Result;
use std::net::SocketAddr;
use std::sync::Arc;

/// Something that is about to go out.
#[derive(Clone, Copy, Debug)]
pub enum Out<'a> {
    /// A new connection.
    Open(SocketAddr),
    /// A request to a web server. `file`: a file goes with it.
    Request { method: &'a str, path: &'a str, body: &'a [u8], file: bool },
    /// Words over an open WebSocket.
    Words(&'a str),
}

pub trait Watch: Send + Sync {
    /// An error keeps it from going out.
    fn goes(&self, what: Out<'_>) -> Result<()>;
    /// What came back: a whole answer of a web server, or one message of a WebSocket.
    fn came(&self, from: &str, status: u16, what: &[u8]);
}

#[derive(Clone, Default)]
pub struct Watcher(pub Option<Arc<dyn Watch>>);

impl std::fmt::Debug for Watcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "Watcher(on)" } else { "Watcher(off)" })
    }
}

impl Watcher {
    pub fn goes(&self, what: Out<'_>) -> Result<()> {
        self.0.as_ref().map_or(Ok(()), |w| w.goes(what))
    }

    pub fn came(&self, from: &str, status: u16, what: &[u8]) {
        if let Some(w) = &self.0 {
            w.came(from, status, what);
        }
    }
}
