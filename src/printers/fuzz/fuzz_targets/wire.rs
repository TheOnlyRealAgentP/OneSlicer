//! Everything that reads raw bytes from the network. The first byte picks the reader.
#![no_main]
use libfuzzer_sys::fuzz_target;
use printers::camera::Cutter;
use printers::find::{dns, from_bambu, from_elegoo_cc, from_elegoo_cc2, from_flashforge};
use printers::net::{ftps::Answer, http::Challenge, http::Head, mqtt, tls::Certificate, url, ws::Frame};
use printers::{family, json};
use std::net::IpAddr;

fuzz_target!(|data: &[u8]| {
    let Some((pick, data)) = data.split_first() else { return };
    let text = String::from_utf8_lossy(data);
    let from = IpAddr::from([192, 0, 2, 1]);
    let mut buf = data.to_vec();
    match pick % 14 {
        0 => drop(Head::read(data)),
        1 => drop(Challenge::read(&text)),
        2 => while let Ok(Some(_)) = Frame::take(&mut buf, 1000) {},
        3 => while let Ok(Some(packet)) = mqtt::Packet::take(&mut buf, 1000) {
            let _ = mqtt::message(&packet);
        },
        4 => while let Ok(Some(answer)) = Answer::take(&mut buf) {
            answer.port();
        },
        5 => drop(dns::read(data)),
        6 => drop(dns::questions(data)),
        7 => drop(Certificate::read(data)),
        8 => {
            let mut cutter = Cutter::default();
            for piece in data.chunks(7) {
                cutter.add(piece);
                while let Ok(Some(picture)) = cutter.next() {
                    assert!(picture.starts_with(&[0xff, 0xd8]) && picture.ends_with(&[0xff, 0xd9]));
                }
            }
        }
        9 => {
            family::zip_list(data);
            family::zip_entries(data);
        }
        10 => if let Ok(place) = url::Place::parse(&text) {
            assert_eq!(url::Place::parse(&place.text()).unwrap().text(), place.text());
        },
        11 => {
            assert_eq!(url::decode(&url::encode(&text)), text);
            json::color(&text);
            json::clean(&text);
        }
        12 => drop(family::moonraker::names(&text)),
        _ => {
            from_bambu(&text, from);
            from_elegoo_cc(data, from);
            from_elegoo_cc2(data, from);
            from_flashforge(data, from);
        }
    }
});
