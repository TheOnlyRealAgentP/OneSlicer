//! One question and one answer over UDP: how some printers tell who they are.

use crate::net::Net;
use std::net::UdpSocket;
use std::time::{Duration, Instant};

/// Asks one device and waits for its answer. `None`: it said nothing in time.
pub fn ask(net: &Net, host: &str, port: u16, question: &[u8], time: Duration) -> Option<Vec<u8>> {
    let place = net.resolve(host, port).ok()?.into_iter().next()?;
    let socket = UdpSocket::bind(if place.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }).ok()?;
    socket.set_read_timeout(Some(Duration::from_millis(100))).ok()?;
    let end = Instant::now() + time;
    let mut next = Instant::now();
    let mut packet = [0; 4096];
    while Instant::now() < end && !net.stop.is_stopped() {
        if Instant::now() >= next {
            // packets get lost in Wi-Fi, so the question is repeated
            let _ = socket.send_to(question, place);
            next += Duration::from_millis(500);
        }
        if let Ok((size, from)) = socket.recv_from(&mut packet)
            && from.ip() == place.ip()
        {
            return Some(packet[..size].to_vec());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn asks_again_and_gives_up() {
        let net = Net::new("t", Default::default(), Default::default());
        let printer = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = printer.local_addr().unwrap().port();
        let answers = thread::spawn(move || {
            let mut packet = [0; 100];
            // the first question gets lost
            printer.recv_from(&mut packet).unwrap();
            let (size, from) = printer.recv_from(&mut packet).unwrap();
            printer.send_to(&[b"re:", &packet[..size]].concat(), from).unwrap();
        });
        assert_eq!(ask(&net, "127.0.0.1", port, b"who", Duration::from_secs(5)).unwrap(), b"re:who");
        answers.join().unwrap();
        let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
        assert_eq!(ask(&net, "127.0.0.1", silent.local_addr().unwrap().port(), b"who", Duration::from_millis(300)), None);
        net.stop.stop();
        assert_eq!(ask(&net, "127.0.0.1", port, b"who", Duration::from_secs(60)), None);
    }
}
