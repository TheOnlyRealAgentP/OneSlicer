//! Asks the local network for services by name (mDNS). Nothing is sent before a person starts a search or types a name.

use super::Places;
use super::dns::{self, Data, Name, Record};
use crate::net::stop::Stop;
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::BTreeMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

pub const GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
pub const PORT: u16 = 5353;
const PACKET_MAX: usize = 9000;

/// The IPv4 addresses of this device, without the loopback one if there is any other.
pub fn own_addresses() -> Vec<Ipv4Addr> {
    let all = if_addrs::get_if_addrs().unwrap_or_default();
    let mut out: Vec<Ipv4Addr> = all.iter().filter(|i| !i.is_loopback()).filter_map(|i| v4(i.ip())).collect();
    if out.is_empty() {
        out = all.iter().filter_map(|i| v4(i.ip())).collect();
    }
    out.sort();
    out.dedup();
    out
}

/// The addresses that reach everybody in the networks of this device.
pub fn broadcasts() -> Vec<Ipv4Addr> {
    let mut out = vec![Ipv4Addr::BROADCAST];
    for interface in if_addrs::get_if_addrs().unwrap_or_default() {
        if let if_addrs::IfAddr::V4(v4) = &interface.addr
            && !interface.is_loopback()
            && let Some(broadcast) = v4.broadcast
        {
            out.push(broadcast);
        }
    }
    out.sort();
    out.dedup();
    out
}

fn v4(ip: IpAddr) -> Option<Ipv4Addr> {
    match ip {
        IpAddr::V4(ip) => Some(ip),
        IpAddr::V6(_) => None,
    }
}

/// A socket that other programs may share, able to send to everybody.
pub fn socket(at: SocketAddrV4) -> io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    if at.port() != 0 {
        socket.set_reuse_address(true)?;
        #[cfg(unix)]
        socket.set_reuse_port(true)?;
    }
    socket.set_broadcast(true)?;
    socket.bind(&SocketAddr::V4(at).into())?;
    Ok(socket.into())
}

/// One socket per network of this device, and one on the usual port for answers that go to everybody.
fn sockets(places: &Places) -> Vec<UdpSocket> {
    let mut out = Vec::new();
    let own = own_addresses();
    for ip in &own {
        let made = socket(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)).and_then(|s| {
            if places.mdns.ip().is_multicast() {
                let s = Socket::from(s);
                s.set_multicast_if_v4(ip)?;
                s.set_multicast_ttl_v4(255)?;
                return Ok(s.into());
            }
            Ok(s)
        });
        out.extend(made);
    }
    if places.mdns.ip().is_multicast()
        && let Ok(shared) = socket(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, places.mdns.port()))
    {
        // more than one network may work, so an error for one of them does not matter
        if own.iter().filter(|ip| shared.join_multicast_v4(places.mdns.ip(), ip).is_ok()).count() > 0 {
            out.push(shared);
        }
    }
    for socket in &out {
        let _ = socket.set_read_timeout(Some(Duration::from_millis(40)));
    }
    out
}

/// What is known about one service.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Service {
    pub name: Name,
    pub port: u16,
    pub host: Name,
    pub text: Vec<(String, String)>,
    pub ips: Vec<IpAddr>,
}

impl Service {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.text.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// Puts the records of many answers together.
#[derive(Default)]
pub struct Notes {
    services: BTreeMap<String, Service>,
    hosts: BTreeMap<String, Vec<IpAddr>>,
    /// Names that are not services with a port, such as Creality's `_Creality-xyz._udp.local`.
    pub loose: BTreeMap<String, (Name, Vec<IpAddr>)>,
}

/// Nobody has more printers than this; everything beyond is noise.
const NOTES_MAX: usize = 512;

impl Notes {
    pub fn add(&mut self, records: Vec<Record>, from: IpAddr) {
        for record in records {
            if self.services.len() + self.hosts.len() + self.loose.len() > NOTES_MAX {
                return;
            }
            let key = record.name.key();
            match record.data {
                Data::Ptr(name) if record.name.is("_services._dns-sd._udp.local") => {
                    let ips = &mut self.loose.entry(name.key()).or_insert_with(|| (name, Vec::new())).1;
                    if !ips.contains(&from) {
                        ips.push(from);
                    }
                }
                Data::Ptr(name) => {
                    let service = self.services.entry(name.key()).or_default();
                    service.name = name;
                    if !service.ips.contains(&from) {
                        service.ips.push(from);
                    }
                }
                Data::Srv { port, host } => {
                    let service = self.services.entry(key).or_default();
                    (service.name, service.port, service.host) = (record.name, port, host);
                }
                Data::Txt(text) => {
                    let service = self.services.entry(key).or_default();
                    (service.name, service.text) = (record.name, text);
                }
                Data::A(ip) => note(&mut self.hosts, key, ip.into()),
                Data::Aaaa(ip) => note(&mut self.hosts, key, ip.into()),
                Data::Other(_) => {}
            }
        }
    }

    /// Services of one kind with a port and an address. The address of the sender is used when none was given.
    pub fn services(&self, kind: &str) -> Vec<Service> {
        let mut out = Vec::new();
        for service in self.services.values().filter(|s| s.port > 0 && s.name.ends_with(kind)) {
            let mut service = service.clone();
            if let Some(ips) = self.hosts.get(&service.host.key()) {
                service.ips = ips.clone();
                service.ips.sort_by_key(IpAddr::is_ipv6);
            }
            if !service.ips.is_empty() {
                out.push(service);
            }
        }
        out
    }

    /// Services that were named but not described yet.
    fn open(&self) -> Vec<(Name, u16)> {
        self.services
            .values()
            .filter(|s| s.port == 0)
            .take(20)
            .flat_map(|s| [(s.name.clone(), dns::SRV), (s.name.clone(), dns::TXT)])
            .collect()
    }

    fn unknown_hosts(&self) -> Vec<(Name, u16)> {
        let missing = self.services.values().filter(|s| s.port > 0 && !self.hosts.contains_key(&s.host.key()));
        missing.take(20).map(|s| (s.host.clone(), dns::A)).collect()
    }
}

fn note(hosts: &mut BTreeMap<String, Vec<IpAddr>>, key: String, ip: IpAddr) {
    let ips = hosts.entry(key).or_default();
    if !ips.contains(&ip) && ips.len() < 16 {
        ips.push(ip);
    }
}

/// Asks for all `kinds` and reports after every new answer until `time` is over or `stop` goes off.
pub fn search(places: &Places, kinds: &[&str], time: Duration, stop: &Stop, mut news: impl FnMut(&Notes)) {
    let sockets = sockets(places);
    let mut notes = Notes::default();
    let first: Vec<(Name, u16)> = kinds.iter().map(|kind| (Name::new(kind), dns::PTR)).collect();
    let start = Instant::now();
    // packets get lost in Wi-Fi, so the question is repeated
    let mut rounds = [0, 700, 2000, 4000, 7000].iter().map(|ms| start + Duration::from_millis(*ms)).peekable();
    while start.elapsed() < time && !stop.is_stopped() {
        if rounds.next_if(|at| *at <= Instant::now()).is_some() {
            let mut questions = first.clone();
            questions.extend(notes.open());
            questions.extend(notes.unknown_hosts());
            for some in questions.chunks(12) {
                let packet = dns::ask(some);
                for socket in &sockets {
                    // one network may be down
                    let _ = socket.send_to(&packet, places.mdns);
                }
            }
        }
        if listen(&sockets, &mut notes) {
            news(&notes);
            // what is still missing is asked for right away
            let mut missing = notes.open();
            missing.extend(notes.unknown_hosts());
            if !missing.is_empty() && start.elapsed() < Duration::from_secs(4) {
                for socket in &sockets {
                    let _ = socket.send_to(&dns::ask(&missing[..missing.len().min(12)]), places.mdns);
                }
            }
        }
        if sockets.is_empty() {
            break;
        }
    }
}

fn listen(sockets: &[UdpSocket], notes: &mut Notes) -> bool {
    let mut heard = false;
    let mut packet = [0; PACKET_MAX];
    for socket in sockets {
        while let Ok((size, from)) = socket.recv_from(&mut packet) {
            if let Some(records) = dns::read(&packet[..size]) {
                notes.add(records, from.ip());
                heard = true;
            }
        }
    }
    heard
}

/// The addresses of a `.local` name, for systems that cannot look it up themselves.
pub fn host(name: &str, stop: &Stop) -> Vec<IpAddr> {
    host_at(&Places::default(), name, Duration::from_secs(3), stop)
}

pub fn host_at(places: &Places, name: &str, time: Duration, stop: &Stop) -> Vec<IpAddr> {
    let sockets = sockets(places);
    let mut notes = Notes::default();
    let question = dns::ask(&[(Name::new(name), dns::A), (Name::new(name), dns::AAAA)]);
    let start = Instant::now();
    let mut next = start;
    while start.elapsed() < time && !stop.is_stopped() && !sockets.is_empty() {
        if Instant::now() >= next {
            for socket in &sockets {
                let _ = socket.send_to(&question, places.mdns);
            }
            next += Duration::from_millis(800);
        }
        listen(&sockets, &mut notes);
        if let Some(ips) = notes.hosts.get(&Name::new(name).key()) {
            return ips.clone();
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_from_several_answers() {
        let from = IpAddr::from([192, 0, 2, 9]);
        let mut notes = Notes::default();
        let instance = Name(vec!["My. Printer".into(), "_moonraker".into(), "_tcp".into(), "local".into()]);
        let record = |name: &Name, data| Record { name: name.clone(), data, ttl: 120 };
        notes.add(vec![record(&Name::new("_moonraker._tcp.local"), Data::Ptr(instance.clone()))], from);
        assert!(notes.services("_moonraker._tcp.local").is_empty(), "no port yet");
        assert_eq!(notes.open().len(), 2);
        notes.add(vec![record(&instance, Data::Srv { port: 7125, host: Name::new("Voron.local") })], from);
        assert_eq!(notes.services("_moonraker._tcp.local")[0].ips, [from], "the sender will do");
        assert_eq!(notes.unknown_hosts().len(), 1);
        notes.add(
            vec![
                record(&instance, Data::Txt(vec![("uuid".into(), "abc".into())])),
                record(&Name::new("voron.LOCAL"), Data::A([192, 0, 2, 7].into())),
            ],
            from,
        );
        let service = &notes.services("_moonraker._tcp.local")[0];
        assert_eq!((service.port, service.get("uuid"), service.ips[0]), (7125, Some("abc"), [192, 0, 2, 7].into()));
        assert_eq!(service.name.first(), "My. Printer");
        assert!(notes.services("_http._tcp.local").is_empty());
    }

    #[test]
    fn creality_names_are_loose() {
        let mut notes = Notes::default();
        let name = Name::new("_Creality-ABC._udp.local");
        let record = Record { name: Name::new("_services._dns-sd._udp.local"), data: Data::Ptr(name.clone()), ttl: 1 };
        notes.add(vec![record.clone(), record], [192, 0, 2, 1].into());
        assert_eq!(notes.loose.len(), 1);
        assert_eq!(notes.loose[&name.key()].1, [IpAddr::from([192, 0, 2, 1])]);
    }

    #[test]
    fn noise_does_not_fill_the_memory() {
        let mut notes = Notes::default();
        for i in 0..5000 {
            let name = Name::new(&format!("h{i}.local"));
            notes.add(vec![Record { name, data: Data::A([1, 2, 3, 4].into()), ttl: 1 }], [192, 0, 2, 1].into());
        }
        assert!(notes.hosts.len() <= NOTES_MAX + 1);
    }
}
