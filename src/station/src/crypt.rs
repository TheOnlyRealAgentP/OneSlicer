//! Pairing and encryption.
//!
//! **Pairing.** The station shows six digits, the person types them into the page. Both sides run SPAKE2 with them: whoever
//! listens learns nothing, and whoever sits in between gets one guess per try, never something to try codes on at home. Both
//! then prove that they have the same result, the page first. From it they keep one key for this browser.
//!
//! **Later.** Every connection is a Noise session (`NNpsk0`): fresh keys each time, the browser's key mixed in. A message
//! that was changed, repeated, left out or put in another order does not open, and old recordings stay closed even if the
//! key is stolen later. No clock is needed, which matters for devices that do not know the time.

use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use snow::{Builder, HandshakeState, TransportState};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use std::fmt;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

const NOISE: &str = "Noise_NNpsk0_25519_ChaChaPoly_SHA256";
const VERSION: &[u8] = b"print-station.1";
const BROWSER: &[u8] = b"print-station.1 browser";
const STATION: &[u8] = b"print-station.1 station";

/// The most a Noise message can hold, less its seal.
pub const PIECE: usize = 65_535 - 16;
pub const PROOF: usize = 32;
/// Length of the first message of either side when pairing.
pub const SHARE: usize = 33;

/// Something did not fit together. On purpose without a reason: the reason helps only those who try things out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Broken;

impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the message could not be opened")
    }
}
impl std::error::Error for Broken {}

/// Names a paired browser. Not secret.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Id(pub [u8; 16]);

/// The key that a station and one browser share.
#[derive(Clone, Zeroize, ZeroizeOnDrop, PartialEq, Eq)]
pub struct Key(pub [u8; 32]);

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(…)")
    }
}

pub fn random<const N: usize>() -> [u8; N] {
    let mut out = [0; N];
    // without random numbers nothing here is safe, so there is no way on
    getrandom::fill(&mut out).expect("the system gives no random numbers");
    out
}

/// Six digits, every number equally likely.
pub fn new_code() -> String {
    loop {
        let n = u32::from_le_bytes(random());
        // the last incomplete million would make small numbers a little more likely
        if n < u32::MAX - u32::MAX % 1_000_000 {
            return format!("{:06}", n % 1_000_000);
        }
    }
}

struct Rng;
impl rand_core::RngCore for Rng {
    fn next_u32(&mut self) -> u32 {
        u32::from_le_bytes(random())
    }
    fn next_u64(&mut self) -> u64 {
        u64::from_le_bytes(random())
    }
    fn fill_bytes(&mut self, out: &mut [u8]) {
        getrandom::fill(out).expect("the system gives no random numbers");
    }
    fn try_fill_bytes(&mut self, out: &mut [u8]) -> Result<(), rand_core::Error> {
        self.fill_bytes(out);
        Ok(())
    }
}
impl rand_core::CryptoRng for Rng {}

/// One side of a pairing, waiting for the other side's share.
pub struct Pairing {
    spake: Spake2<Ed25519Group>,
    own: Vec<u8>,
    browser: bool,
}

/// What both sides have after the shares were exchanged; worth something only when the proofs match.
pub struct Paired {
    base: Hkdf<Sha256>,
}

impl Pairing {
    /// Spaces and dashes in the code do not matter.
    pub fn new(code: &str, browser: bool) -> (Self, Vec<u8>) {
        let digits: Zeroizing<String> = Zeroizing::new(code.chars().filter(char::is_ascii_digit).collect());
        let (password, a, b) = (Password::new(digits.as_bytes()), Identity::new(BROWSER), Identity::new(STATION));
        let (spake, own) =
            if browser { Spake2::start_a_with_rng(&password, &a, &b, Rng) } else { Spake2::start_b_with_rng(&password, &a, &b, Rng) };
        (Self { spake, own: own.clone(), browser }, own)
    }

    pub fn finish(self, other: &[u8]) -> Result<Paired, Broken> {
        if other.len() != SHARE {
            return Err(Broken);
        }
        let secret = Zeroizing::new(self.spake.finish(other).map_err(|_| Broken)?);
        let (a, b) = if self.browser { (self.own.as_slice(), other) } else { (other, self.own.as_slice()) };
        let salt = Sha256::new().chain_update(VERSION).chain_update(a).chain_update(b).finalize();
        Ok(Paired { base: Hkdf::new(Some(&salt), &secret) })
    }
}

impl Paired {
    fn part(&self, name: &str) -> Zeroizing<[u8; 32]> {
        let mut out = Zeroizing::new([0; 32]);
        self.base.expand(name.as_bytes(), out.as_mut_slice()).expect("32 bytes are always possible");
        out
    }

    fn mac(&self, browser: bool, about: &[u8]) -> Hmac<Sha256> {
        let key = self.part(if browser { "proof of the browser" } else { "proof of the station" });
        let mut mac = Hmac::<Sha256>::new_from_slice(key.as_slice()).expect("any length is fine");
        mac.update(about);
        mac
    }

    /// Shows that this side knew the code, and that `about` comes from it.
    pub fn prove(&self, browser: bool, about: &[u8]) -> [u8; PROOF] {
        self.mac(browser, about).finalize().into_bytes().into()
    }

    pub fn check(&self, browser: bool, about: &[u8], proof: &[u8]) -> Result<(), Broken> {
        self.mac(browser, about).verify_slice(proof).map_err(|_| Broken)
    }

    pub fn key(&self) -> Key {
        Key(*self.part("key of the browser"))
    }
}

/// The first half of a session, on the side that opens it.
pub struct Opening(Box<HandshakeState>);

/// An open session. Messages have to be opened in the order they were sealed.
pub struct Session(Box<TransportState>);

fn noise<'a>(id: &'a [u8], key: &'a Key) -> Result<Builder<'a>, Broken> {
    let params = NOISE.parse().map_err(|_| Broken)?;
    Builder::new(params).prologue(id).and_then(|b| b.psk(0, &key.0)).map_err(|_| Broken)
}

fn prologue(id: &Id) -> Vec<u8> {
    [VERSION, &id.0].concat()
}

impl Opening {
    /// The browser's first message.
    pub fn new(id: &Id, key: &Key) -> Result<(Self, Vec<u8>), Broken> {
        let about = prologue(id);
        let mut state = noise(&about, key)?.build_initiator().map_err(|_| Broken)?;
        let mut out = vec![0; 128];
        let n = state.write_message(&[], &mut out).map_err(|_| Broken)?;
        out.truncate(n);
        Ok((Self(Box::new(state)), out))
    }

    pub fn finish(mut self, answer: &[u8]) -> Result<Session, Broken> {
        self.0.read_message(answer, &mut [0; 128]).map_err(|_| Broken)?;
        Ok(Session(Box::new(self.0.into_transport_mode().map_err(|_| Broken)?)))
    }
}

impl Session {
    /// The station's side: takes the first message and gives the answer to it.
    pub fn accept(id: &Id, key: &Key, first: &[u8]) -> Result<(Self, Vec<u8>), Broken> {
        let about = prologue(id);
        let mut state = noise(&about, key)?.build_responder().map_err(|_| Broken)?;
        state.read_message(first, &mut [0; 128]).map_err(|_| Broken)?;
        let mut out = vec![0; 128];
        let n = state.write_message(&[], &mut out).map_err(|_| Broken)?;
        out.truncate(n);
        Ok((Self(Box::new(state.into_transport_mode().map_err(|_| Broken)?)), out))
    }

    /// At most [`PIECE`] bytes.
    pub fn seal(&mut self, plain: &[u8]) -> Result<Vec<u8>, Broken> {
        let mut out = vec![0; plain.len() + 16];
        let n = self.0.write_message(plain, &mut out).map_err(|_| Broken)?;
        out.truncate(n);
        Ok(out)
    }

    pub fn open(&mut self, sealed: &[u8]) -> Result<Vec<u8>, Broken> {
        let mut out = vec![0; sealed.len()];
        let n = self.0.read_message(sealed, &mut out).map_err(|_| Broken)?;
        out.truncate(n);
        Ok(out)
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let digits: Vec<u8> = text.bytes().map(|b| (b as char).to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
    let bytes: Vec<u8> = digits.chunks(2).map(|p| p[0] << 4 | p.get(1).copied().unwrap_or(0)).collect();
    if digits.len() == 2 * N { bytes.try_into().ok() } else { None }
}

impl serde::Serialize for Id {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&hex(&self.0))
    }
}
impl<'de> serde::Deserialize<'de> for Id {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = <String as serde::Deserialize>::deserialize(d)?;
        unhex(&text).map(Id).ok_or_else(|| serde::de::Error::custom("no id"))
    }
}
impl serde::Serialize for Key {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&Zeroizing::new(hex(&self.0)))
    }
}
impl<'de> serde::Deserialize<'de> for Key {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = Zeroizing::new(<String as serde::Deserialize>::deserialize(d)?);
        unhex(&text).map(Key).ok_or_else(|| serde::de::Error::custom("no key"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(a: &str, b: &str) -> (Paired, Paired) {
        let ((page, to_station), (station, to_page)) = (Pairing::new(a, true), Pairing::new(b, false));
        (page.finish(&to_page).unwrap(), station.finish(&to_station).unwrap())
    }

    #[test]
    fn the_right_code_gives_both_the_same_key() {
        let (page, station) = pair("123 456", "123456");
        assert_eq!(page.key(), station.key());
        station.check(true, b"Chrome", &page.prove(true, b"Chrome")).unwrap();
        page.check(false, b"x", &station.prove(false, b"x")).unwrap();
        // a proof says who gave it and what about
        assert!(station.check(true, b"Chromf", &page.prove(true, b"Chrome")).is_err());
        assert!(station.check(true, b"x", &station.prove(false, b"x")).is_err());
    }

    #[test]
    fn a_wrong_code_gives_nothing() {
        let (page, station) = pair("123456", "123457");
        assert_ne!(page.key(), station.key());
        assert!(station.check(true, b"", &page.prove(true, b"")).is_err());
    }

    #[test]
    fn odd_shares_are_refused() {
        for share in [vec![], vec![0; 32], vec![0; 33], vec![0xff; 33], vec![0x42; 34]] {
            assert!(Pairing::new("1", false).0.finish(&share).is_err(), "{share:?}");
        }
        // the own share sent back
        let (page, own) = Pairing::new("123456", true);
        assert!(page.finish(&own).is_err());
    }

    fn session() -> (Session, Session) {
        let (id, key) = (Id(random()), Key(random()));
        let (opening, first) = Opening::new(&id, &key).unwrap();
        let (station, answer) = Session::accept(&id, &key, &first).unwrap();
        (opening.finish(&answer).unwrap(), station)
    }

    #[test]
    fn a_session_carries_messages_once_and_in_order() {
        let (mut page, mut station) = session();
        let (one, two, three) = (page.seal(b"one").unwrap(), page.seal(b"two").unwrap(), page.seal(&vec![7; PIECE]).unwrap());
        assert!(station.open(&two).is_err(), "out of order");
        assert_eq!(station.open(&one).unwrap(), b"one");
        assert!(station.open(&one).is_err(), "again");
        let mut changed = two.clone();
        changed[0] ^= 1;
        assert!(station.open(&changed).is_err());
        assert_eq!(station.open(&two).unwrap(), b"two");
        assert_eq!(station.open(&three).unwrap().len(), PIECE);
        assert!(page.seal(&vec![7; PIECE + 1]).is_err());
        // what goes one way does not open on the way back
        let back = page.seal(b"x").unwrap();
        assert!(page.open(&back).is_err());
    }

    #[test]
    fn a_session_needs_the_key_and_the_name_that_belongs_to_it() {
        let (id, key) = (Id(random()), Key(random()));
        let (_, first) = Opening::new(&id, &key).unwrap();
        assert!(Session::accept(&id, &Key(random()), &first).is_err());
        assert!(Session::accept(&Id(random()), &key, &first).is_err());
        assert!(Session::accept(&id, &key, &first[1..]).is_err());
        // the same first message twice gives two sessions that share nothing
        let (mut a, _) = Session::accept(&id, &key, &first).unwrap();
        let (mut b, _) = Session::accept(&id, &key, &first).unwrap();
        let sealed = a.seal(b"hello").unwrap();
        assert_ne!(sealed, b.seal(b"hello").unwrap());
    }

    #[test]
    fn codes_have_six_digits() {
        let codes: std::collections::HashSet<_> = (0..200).map(|_| new_code()).collect();
        assert!(codes.len() > 190 && codes.iter().all(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_digit())));
    }

    #[test]
    fn keys_stay_out_of_messages() {
        let key = Key([0xab; 32]);
        assert_eq!(format!("{key:?}"), "Key(…)");
        assert_eq!(serde_json::from_str::<Key>(&serde_json::to_string(&key).unwrap()).unwrap(), key);
        assert!(
            serde_json::from_str::<Key>("\"abc\"").is_err()
                && serde_json::from_str::<Id>("\"zz\"").is_err()
                && serde_json::from_str::<Id>("\"é\"").is_err()
        );
    }
}
