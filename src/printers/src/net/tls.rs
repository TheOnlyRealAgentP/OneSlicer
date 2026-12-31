//! Encrypted connections to devices that make their own certificates.
//!
//! No authority vouches for a printer, so its key is remembered the first time and has to be the same ever after.
//! The proof that the other side really holds that key is checked on every connection.

use crate::error::{Error, Kind, Result};
use crate::json::{self, Look};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::{ClientConfig, Resumption};
use rustls::crypto::{CryptoProvider, ring as provider};
use rustls::pki_types::{CertificateDer, ServerName, SubjectPublicKeyInfoDer, UnixTime};
use rustls::{CertificateError, DigitallySignedStruct, SignatureScheme};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// SHA-256 as lower case hex.
pub fn sha256(bytes: &[u8]) -> String {
    hex(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref())
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// What a certificate says, read without judging it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Certificate {
    /// The public key with its algorithm, as DER.
    pub key: Vec<u8>,
    /// The name inside (common name), the serial number on Bambu Lab printers.
    pub name: String,
    pub fingerprint: String,
}

impl Certificate {
    /// Reads X.509 of any version. `None` when it is not a certificate.
    pub fn read(der: &[u8]) -> Option<Self> {
        let (tag, certificate, _) = element(der)?;
        let (inner, signed, _) = element(certificate)?;
        if tag != 0x30 || inner != 0x30 {
            return None;
        }
        let mut rest = signed;
        // the version is optional
        if rest.first() == Some(&0xa0) {
            rest = element(rest)?.2;
        }
        // serial number, signature algorithm, issuer, validity
        for want in [0x02, 0x30, 0x30, 0x30] {
            let (tag, _, after) = element(rest)?;
            if tag != want {
                return None;
            }
            rest = after;
        }
        let (tag, subject, after) = element(rest)?;
        let (key_tag, _, end) = element(after)?;
        if tag != 0x30 || key_tag != 0x30 {
            return None;
        }
        let key = after[..after.len() - end.len()].to_vec();
        Some(Self { key, name: common_name(subject), fingerprint: sha256(der) })
    }
}

/// One DER element: tag, contents, what comes after.
fn element(der: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = der.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        let count = usize::from(first & 0x7f);
        if count == 0 || count > 4 || rest.len() < count {
            return None;
        }
        let length = rest[..count].iter().fold(0usize, |sum, &b| sum << 8 | usize::from(b));
        (length, &rest[count..])
    };
    (rest.len() >= length).then(|| (tag, &rest[..length], &rest[length..]))
}

fn common_name(mut names: &[u8]) -> String {
    const COMMON_NAME: [u8; 3] = [0x55, 0x04, 0x03];
    while let Some((_, set, after)) = element(names) {
        if let Some((_, pair, _)) = element(set)
            && let Some((0x06, kind, value)) = element(pair)
            && kind == COMMON_NAME
            && let Some((_, text, _)) = element(value)
        {
            return json::clean(&String::from_utf8_lossy(text));
        }
        names = after;
    }
    String::new()
}

/// A remembered key.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Pin {
    /// SHA-256 of the key. Empty when the person accepted a certificate that has not been met again yet.
    key: String,
    /// SHA-256 of the whole certificate.
    fingerprint: String,
    name: String,
    since: u64,
}

impl Pin {
    fn fits(&self, certificate: &Certificate) -> bool {
        if self.key.is_empty() { self.fingerprint == certificate.fingerprint } else { self.key == sha256(&certificate.key) }
    }
}

#[derive(Default)]
struct Book {
    file: Option<PathBuf>,
    pins: BTreeMap<(String, u16), Pin>,
    configs: BTreeMap<(String, u16), (Arc<ClientConfig>, Arc<Checker>)>,
}

/// The keys of the printers this device has met, kept in one small file. Holds nothing secret.
#[derive(Clone, Default)]
pub struct Trust(Arc<Mutex<Book>>);

impl Trust {
    /// Only for as long as the program runs.
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// Kept in `file`. A broken file is put aside, never silently overwritten.
    pub fn load(file: PathBuf) -> Self {
        let mut pins = BTreeMap::new();
        if let Ok(bytes) = std::fs::read(&file) {
            match json::parse(&bytes) {
                Ok(book) if book.at("printers").is_object() => {
                    for (id, ports) in book.at("printers").as_object().into_iter().flatten() {
                        for (port, pin) in ports.as_object().into_iter().flatten() {
                            let pin = Pin {
                                key: pin.raw("key").unwrap_or_default().to_owned(),
                                fingerprint: pin.raw("fingerprint").unwrap_or_default().to_owned(),
                                name: pin.text("name").unwrap_or_default(),
                                since: pin.int("since").and_then(|s| u64::try_from(s).ok()).unwrap_or(0),
                            };
                            if let Ok(port) = port.parse()
                                && pin.fingerprint.len() == 64
                            {
                                pins.insert((id.clone(), port), pin);
                            }
                        }
                    }
                }
                _ => {
                    let _ = std::fs::rename(&file, file.with_extension("broken"));
                }
            }
        }
        Self(Arc::new(Mutex::new(Book { file: Some(file), pins, ..Book::default() })))
    }

    fn lock(&self) -> MutexGuard<'_, Book> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The person says that the new certificate is fine. From now on exactly this one is expected at this door, and at
    /// the other doors of the printer that had the same key before.
    pub fn accept(&self, id: &str, port: u16, fingerprint: &str) {
        let mut book = self.lock();
        let old = book.pins.get(&(id.to_owned(), port)).map(|pin| pin.key.clone());
        let new = Pin { key: String::new(), fingerprint: fingerprint.to_ascii_lowercase(), name: String::new(), since: now() };
        for ((who, _), pin) in &mut book.pins {
            if who == id && old.as_ref() == Some(&pin.key) {
                *pin = new.clone();
            }
        }
        book.pins.insert((id.to_owned(), port), new);
        book.configs.retain(|(who, _), _| who != id);
        book.save();
    }

    /// Forgets everything about printer `id`.
    pub fn forget(&self, id: &str) {
        let mut book = self.lock();
        book.pins.retain(|(who, _), _| who != id);
        book.configs.retain(|(who, _), _| who != id);
        book.save();
    }

    /// What is remembered, for showing: `[{"port", "name", "fingerprint", "since"}]`.
    pub fn known(&self, id: &str) -> Value {
        let book = self.lock();
        let list = book.pins.iter().filter(|((who, _), _)| who == id);
        list.map(|((_, port), pin)| json!({"port": port, "name": pin.name, "fingerprint": pin.fingerprint, "since": pin.since})).collect()
    }

    /// The settings for connections to one door of one printer. Shared, so that sessions can be taken up again.
    pub(super) fn config(&self, id: &str, port: u16) -> Result<(Arc<ClientConfig>, Arc<Checker>)> {
        let mut book = self.lock();
        let door = (id.to_owned(), port);
        if let Some((config, checker)) = book.configs.get(&door) {
            return Ok((config.clone(), checker.clone()));
        }
        let known = book.pins.get(&door).cloned();
        // printers know RSA and elliptic curves at best; ring builds everywhere without more tools and stays small
        #[allow(deprecated)]
        let provider = Arc::new(provider::default_provider());
        let checker = Arc::new(Checker { provider: provider.clone(), known: Mutex::new(known), seen: Mutex::new(None) });
        let mut config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| Error::new(Kind::Internal).detail(e.to_string()))?
            .dangerous()
            .with_custom_certificate_verifier(checker.clone())
            .with_no_client_auth();
        config.resumption = Resumption::in_memory_sessions(8);
        let config = Arc::new(config);
        book.configs.insert(door, (config.clone(), checker.clone()));
        Ok((config, checker))
    }

    /// After a finished handshake: remembers a key seen for the first time.
    pub(super) fn met(&self, id: &str, port: u16, certificate: &Certificate, checker: &Checker) {
        let mut book = self.lock();
        let door = (id.to_owned(), port);
        let since = match book.pins.get(&door) {
            Some(pin) if !pin.key.is_empty() => return,
            Some(pin) => pin.since,
            None => now(),
        };
        let pin =
            Pin { key: sha256(&certificate.key), fingerprint: certificate.fingerprint.clone(), name: certificate.name.clone(), since };
        *checker.known.lock().unwrap_or_else(PoisonError::into_inner) = Some(pin.clone());
        book.pins.insert(door, pin);
        book.save();
    }
}

impl Book {
    fn save(&self) {
        let Some(file) = &self.file else { return };
        let mut printers = serde_json::Map::new();
        for ((id, port), pin) in &self.pins {
            printers.entry(id.clone()).or_insert_with(|| json!({}))[port.to_string()] =
                json!({"key": pin.key, "fingerprint": pin.fingerprint, "name": pin.name, "since": pin.since});
        }
        let text = json!({"version": 1, "printers": printers}).to_string();
        // written next to it first, so that the old one stays whole if the power goes
        let new = file.with_extension("new");
        if std::fs::write(&new, text).is_ok() {
            let _ = std::fs::rename(&new, file);
        }
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

/// Compares the key of the other side with the remembered one.
#[derive(Debug)]
pub(super) struct Checker {
    provider: Arc<CryptoProvider>,
    known: Mutex<Option<Pin>>,
    /// The certificate that did not match, for the message to the person.
    seen: Mutex<Option<(Certificate, Option<Pin>)>>,
}

impl Checker {
    /// If the last handshake failed because of the key: the error for the person.
    pub(super) fn complaint(&self, port: u16) -> Option<Error> {
        let (new, old) = self.seen.lock().unwrap_or_else(PoisonError::into_inner).take()?;
        let old = old?;
        Some(Error::new(Kind::Certificate).detail(format!("certificate {} instead of {}", new.fingerprint, old.fingerprint)).extra(json!({
            "port": port,
            "fingerprint": new.fingerprint,
            "name": new.name,
            "known_fingerprint": old.fingerprint,
            "known_name": old.name,
            "known_since": old.since,
        })))
    }
}

impl ServerCertVerifier for Checker {
    fn verify_server_cert(
        &self,
        certificate: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        let certificate = Certificate::read(certificate).ok_or(rustls::Error::InvalidCertificate(CertificateError::BadEncoding))?;
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if known.as_ref().is_some_and(|pin| !pin.fits(&certificate)) {
            *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = Some((certificate, known));
            return Err(rustls::Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.verify_signature(message, certificate, signed)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.verify_signature(message, certificate, signed)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

impl Checker {
    /// Checked against the bare key, because small devices have certificates (version 1, no names) that are refused elsewhere.
    fn verify_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        let bad = |problem| rustls::Error::InvalidCertificate(problem);
        let certificate = Certificate::read(certificate).ok_or(bad(CertificateError::BadEncoding))?;
        let key = SubjectPublicKeyInfoDer::from(certificate.key.as_slice());
        let key = webpki::RawPublicKeyEntity::try_from(&key).map_err(|_| bad(CertificateError::BadEncoding))?;
        let algorithms = self.provider.signature_verification_algorithms;
        let (_, usable) =
            algorithms.mapping.iter().find(|(scheme, _)| *scheme == signed.scheme).ok_or(bad(CertificateError::BadSignature))?;
        for algorithm in usable.iter() {
            match key.verify_signature(*algorithm, message, signed.signature()) {
                Ok(()) => return Ok(HandshakeSignatureValid::assertion()),
                Err(webpki::Error::UnsupportedSignatureAlgorithmForPublicKeyContext(_)) => {}
                Err(_) => break,
            }
        }
        Err(bad(CertificateError::BadSignature))
    }
}
