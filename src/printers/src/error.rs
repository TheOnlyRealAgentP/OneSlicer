//! What went wrong, in words a person can act on.
//!
//! `text` and `hint` are fixed sentences (so that they can be translated); anything technical is in `detail`.

use serde_json::{Value, json};
use std::borrow::Cow;
use std::io;

/// The sort of a problem. The names (see [`Kind::name`]) are part of the interface and stay as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Nothing answers at the address.
    Unreachable,
    /// It answered once, then no longer in time.
    Timeout,
    /// The connection broke.
    Lost,
    /// A code, key or password is missing or wrong.
    Secret,
    /// The printer does not let other programs in: a switch at the printer is off.
    Locked,
    /// The certificate is not the one remembered.
    Certificate,
    /// Something else answers there, or another printer than expected.
    WrongPrinter,
    /// The printer is doing something else right now.
    Busy,
    /// No room left on the printer.
    Full,
    /// No card or stick, or it cannot be written to.
    Storage,
    /// The file or thing asked for is not on the printer.
    NotFound,
    /// The printer said no.
    Refused,
    /// This printer or connection cannot do that.
    Unsupported,
    /// The answer made no sense.
    Protocol,
    /// The file on this device cannot be sent.
    File,
    /// Stopped by the person.
    Canceled,
    /// The program asked in a wrong way.
    Argument,
    /// A fault in this library.
    Internal,
}

impl Kind {
    pub const ALL: [Kind; 18] = [
        Kind::Unreachable,
        Kind::Timeout,
        Kind::Lost,
        Kind::Secret,
        Kind::Locked,
        Kind::Certificate,
        Kind::WrongPrinter,
        Kind::Busy,
        Kind::Full,
        Kind::Storage,
        Kind::NotFound,
        Kind::Refused,
        Kind::Unsupported,
        Kind::Protocol,
        Kind::File,
        Kind::Canceled,
        Kind::Argument,
        Kind::Internal,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Unreachable => "unreachable",
            Kind::Timeout => "timeout",
            Kind::Lost => "lost",
            Kind::Secret => "secret",
            Kind::Locked => "locked",
            Kind::Certificate => "certificate",
            Kind::WrongPrinter => "wrong_printer",
            Kind::Busy => "busy",
            Kind::Full => "full",
            Kind::Storage => "storage",
            Kind::NotFound => "not_found",
            Kind::Refused => "refused",
            Kind::Unsupported => "unsupported",
            Kind::Protocol => "protocol",
            Kind::File => "file",
            Kind::Canceled => "canceled",
            Kind::Argument => "argument",
            Kind::Internal => "internal",
        }
    }

    fn words(self) -> (&'static str, &'static str) {
        match self {
            Kind::Unreachable => (
                "The printer does not answer.",
                "Check that it is switched on, that it is in the same network as this device, and that the address is right.",
            ),
            Kind::Timeout => ("The printer took too long to answer.", "Move it closer to the Wi-Fi router or try again."),
            Kind::Lost => ("The connection to the printer broke.", "Check the Wi-Fi and try again."),
            Kind::Secret => ("The printer did not accept the sign-in.", "Check the code, key or password in the printer's settings."),
            Kind::Locked => {
                ("The printer does not let other programs control it.", "Switch on access over the local network at the printer.")
            }
            Kind::Certificate => (
                "The printer shows a different certificate than last time.",
                "This is normal after a reset or a repair of the printer. If neither happened, do not go on: another device may be posing as your printer.",
            ),
            Kind::WrongPrinter => ("Another device answers at this address.", "Search for the printer again or check the address."),
            Kind::Busy => ("The printer is busy.", "Wait until it is done and try again."),
            Kind::Full => ("There is not enough room on the printer.", "Delete old files on the printer and try again."),
            Kind::Storage => ("The printer has no card or stick it can write to.", "Put one in, or check that it is not locked."),
            Kind::NotFound => ("The printer does not have this file.", "Send the file again."),
            Kind::Refused => ("The printer refused this.", "Look at the screen of the printer, it may show the reason."),
            Kind::Unsupported => ("This printer cannot do that over the network.", "Do it at the printer."),
            Kind::Protocol => ("The printer sent an answer that makes no sense.", "Restart the printer and update its software."),
            Kind::File => ("The file cannot be sent.", "Slice the model again and send the new file."),
            Kind::Canceled => ("Canceled.", ""),
            Kind::Argument => ("The app asked for something in a wrong way.", "This is a fault in the app."),
            Kind::Internal => ("Something went wrong in the app.", "Try again."),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    pub kind: Kind,
    pub text: Cow<'static, str>,
    pub hint: Cow<'static, str>,
    /// For the log and for helpers, never shown first. Never holds a secret once it left the library.
    pub detail: String,
    /// More for the app, such as the fingerprints of a changed certificate.
    pub extra: Value,
}

impl Error {
    pub fn new(kind: Kind) -> Self {
        let (text, hint) = kind.words();
        Self { kind, text: text.into(), hint: hint.into(), detail: String::new(), extra: Value::Null }
    }

    /// Another sentence than the usual one of this kind.
    pub fn say(mut self, text: impl Into<Cow<'static, str>>) -> Self {
        self.text = text.into();
        self
    }

    pub fn hint(mut self, hint: impl Into<Cow<'static, str>>) -> Self {
        self.hint = hint.into();
        self
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    pub fn extra(mut self, extra: Value) -> Self {
        self.extra = extra;
        self
    }

    /// Trying again by itself will not help, a person has to do something first.
    pub fn needs_person(&self) -> bool {
        matches!(
            self.kind,
            Kind::Secret | Kind::Locked | Kind::Certificate | Kind::WrongPrinter | Kind::Unsupported | Kind::Argument | Kind::Internal
        )
    }

    /// The connection is gone, everything on it has to start over.
    pub fn broke_link(&self) -> bool {
        matches!(self.kind, Kind::Unreachable | Kind::Timeout | Kind::Lost | Kind::Protocol) || self.needs_person()
    }

    pub fn json(&self) -> Value {
        let mut out = json!({"kind": self.kind.name(), "text": self.text, "hint": self.hint, "detail": self.detail});
        if !self.extra.is_null() {
            out["extra"] = self.extra.clone();
        }
        out
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.text)?;
        if !self.hint.is_empty() {
            write!(f, " {}", self.hint)?;
        }
        if !self.detail.is_empty() {
            write!(f, " ({})", self.detail)?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

/// Carries one of our errors through code that only knows `io::Error` (the streams under TLS, HTTP and WebSocket).
impl From<Error> for io::Error {
    fn from(error: Error) -> Self {
        let kind = match error.kind {
            Kind::Timeout => io::ErrorKind::TimedOut,
            _ => io::ErrorKind::Other,
        };
        io::Error::new(kind, error)
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        use io::ErrorKind as E;
        if error.get_ref().is_some_and(|inner| inner.is::<Error>()) {
            return *error.into_inner().and_then(|inner| inner.downcast::<Error>().ok()).unwrap_or_default();
        }
        let kind = match error.kind() {
            E::ConnectionRefused | E::HostUnreachable | E::NetworkUnreachable | E::AddrNotAvailable | E::NetworkDown => Kind::Unreachable,
            E::TimedOut | E::WouldBlock => Kind::Timeout,
            E::ConnectionReset | E::ConnectionAborted | E::BrokenPipe | E::UnexpectedEof | E::NotConnected | E::WriteZero => Kind::Lost,
            E::InvalidData => Kind::Protocol,
            _ => Kind::Lost,
        };
        Error::new(kind).detail(error.to_string())
    }
}

impl Default for Error {
    fn default() -> Self {
        Error::new(Kind::Internal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_name_and_words() {
        let mut names = std::collections::HashSet::new();
        for kind in Kind::ALL {
            assert!(names.insert(kind.name()), "{} is there twice", kind.name());
            let error = Error::new(kind);
            assert!(error.text.ends_with('.'));
            assert!(kind == Kind::Canceled || error.hint.ends_with('.'), "{kind:?} says nothing about what to do");
            for words in [&error.text, &error.hint] {
                assert!(!words.to_lowercase().contains("utili"));
                assert!(!words.contains(" - ") && !words.contains('—'));
            }
        }
    }

    #[test]
    fn our_errors_survive_the_way_through_io() {
        let error = Error::new(Kind::Certificate).detail("x").extra(json!({"a": 1}));
        assert_eq!(Error::from(io::Error::from(error.clone())), error);
        let error = Error::new(Kind::Timeout).say("Too slow.");
        assert_eq!(io::Error::from(error.clone()).kind(), io::ErrorKind::TimedOut);
        assert_eq!(Error::from(io::Error::from(error.clone())), error);
        assert_eq!(Error::from(io::Error::from(io::ErrorKind::ConnectionRefused)).kind, Kind::Unreachable);
        assert_eq!(Error::from(io::Error::other("odd")).kind, Kind::Lost);
    }

    #[test]
    fn json_has_what_the_app_needs() {
        let out = Error::new(Kind::Busy).detail("409").json();
        assert_eq!(out["kind"], "busy");
        assert!(out["text"].as_str().unwrap().contains("busy"));
        assert_eq!(out["detail"], "409");
        assert!(out.get("extra").is_none());
    }
}
