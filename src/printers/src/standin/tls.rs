//! Certificates and encrypted connections for the stand-ins.

use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::io;
use std::net::TcpStream;
use std::sync::{Arc, Mutex};

/// A certificate a device made for itself, with its key.
#[derive(Clone)]
pub struct Identity(Arc<CertifiedKey>);

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Identity")
    }
}

fn odd(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

impl Identity {
    /// Only the common name, no other names, like the certificates of Bambu Lab printers.
    pub fn new(name: &str) -> io::Result<Self> {
        let key = KeyPair::generate().map_err(odd)?;
        let mut params = CertificateParams::default();
        params.distinguished_name = DistinguishedName::new();
        params.distinguished_name.push(DnType::CommonName, name);
        let certificate = params.self_signed(&key).map_err(odd)?;
        Self::from_parts(certificate.der().to_vec(), &key)
    }

    /// The same key in a certificate of the first version (from before 1996), as some small devices still make them.
    pub fn old(name: &str) -> io::Result<Self> {
        let key = KeyPair::generate().map_err(odd)?;
        let mut params = CertificateParams::default();
        params.distinguished_name = DistinguishedName::new();
        params.distinguished_name.push(DnType::CommonName, name);
        let new = params.self_signed(&key).map_err(odd)?;
        let public = crate::net::tls::Certificate::read(new.der()).ok_or_else(|| odd("own certificate"))?.key;
        // what comes in a certificate without a version: number, method, issuer, time, name, key
        let algorithm = der(0x30, &[0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02]);
        let word = der(0x30, &[der(0x06, &[0x55, 0x04, 0x03]), der(0x0c, name.as_bytes())].concat());
        let who = der(0x30, &der(0x31, &word));
        let time = der(0x30, &[der(0x17, b"200101000000Z"), der(0x17, b"400101000000Z")].concat());
        let inner = der(0x30, &[der(0x02, &[1]), algorithm.clone(), who.clone(), time, who, public].concat());
        let signature = der(0x03, &[0, 1, 2, 3]);
        Self::from_parts(der(0x30, &[inner, algorithm, signature].concat()), &key)
    }

    fn from_parts(certificate: Vec<u8>, key: &KeyPair) -> io::Result<Self> {
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        let key = rustls::crypto::ring::sign::any_supported_type(&key).map_err(odd)?;
        Ok(Self(Arc::new(CertifiedKey::new(vec![CertificateDer::from(certificate)], key))))
    }
}

fn der(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    match body.len() {
        n if n < 128 => out.push(n as u8),
        n if n < 256 => out.extend([0x81, n as u8]),
        n => out.extend([0x82, (n >> 8) as u8, n as u8]),
    }
    out.extend_from_slice(body);
    out
}

/// Settings for the encrypted doors of one printer. The certificate can be swapped while it runs.
#[derive(Clone)]
pub struct Encryption {
    config: Arc<Mutex<Arc<ServerConfig>>>,
    old: bool,
}

#[derive(Debug)]
struct Shown(Identity);

impl ResolvesServerCert for Shown {
    fn resolve(&self, _: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        Some(self.0.0.clone())
    }
}

pub type Encrypted = StreamOwned<ServerConnection, TcpStream>;

fn config(identity: Identity, old: bool) -> io::Result<Arc<ServerConfig>> {
    let versions: &[&rustls::SupportedProtocolVersion] =
        if old { &[&rustls::version::TLS12] } else { &[&rustls::version::TLS13, &rustls::version::TLS12] };
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ServerConfig::builder_with_provider(provider).with_protocol_versions(versions).map_err(odd)?;
    Ok(Arc::new(config.with_no_client_auth().with_cert_resolver(Arc::new(Shown(identity)))))
}

impl Encryption {
    /// `old`: only TLS 1.2, as small devices do.
    pub fn new(identity: Identity, old: bool) -> io::Result<Self> {
        Ok(Self { config: Arc::new(Mutex::new(config(identity, old)?)), old })
    }

    /// A new certificate. The sessions with the old one are forgotten, as after a repair.
    pub fn show(&self, identity: Identity) -> io::Result<()> {
        *super::lock(&self.config) = config(identity, self.old)?;
        Ok(())
    }

    pub fn accept(&self, socket: TcpStream) -> io::Result<Encrypted> {
        let mut line = StreamOwned::new(ServerConnection::new(super::lock(&self.config).clone()).map_err(odd)?, socket);
        while line.conn.is_handshaking() {
            line.conn.complete_io(&mut line.sock)?;
        }
        Ok(line)
    }
}

/// True if the client took up an earlier session instead of starting from nothing.
pub fn resumed(line: &Encrypted) -> bool {
    line.conn.handshake_kind() == Some(rustls::HandshakeKind::Resumed)
}
