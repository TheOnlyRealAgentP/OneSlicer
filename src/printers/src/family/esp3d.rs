//! Boards with ESP3D. It passes files and single lines on to the printer but usually does not pass answers back over
//! HTTP, so little is known about what the printer is doing.

use super::mks::heats;
use super::{Link, LocalFile, Sent, Uploader, split_name, wrong_sort};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::json;
use crate::model::{Action, Can, Info, Options, Status, Target};
use crate::net::Net;
use crate::net::http::{Feed, Http, Login};
use crate::net::url::encode;
use std::time::Duration;

pub struct Esp3d {
    http: Http,
    info: Info,
    status: Status,
}

impl Esp3d {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        let mut http = Http::new(net.clone(), target.address.clone(), Login::None);
        let reply = http.get(&command("[ESP800]")).send()?;
        if let Some(place) = &reply.moved {
            http.place = place.clone();
        }
        let words = reply.good().map_err(|_| Error::new(Kind::WrongPrinter).say("ESP3D does not answer at this address."))?.text();
        let info =
            Info { name: "ESP3D".into(), model: "ESP3D".into(), firmware: version(&words), web: http.place.text(), ..Info::default() };
        let can = vec![Can::Upload, Can::Start, Can::Pause, Can::Stop, Can::Nozzle, Can::Bed, Can::Speed];
        let mut out = Self { http, info, status: Status { can, ..Status::default() } };
        out.step()?;
        Ok(out)
    }

    fn line(&self, line: &str) -> Result<String> {
        Ok(self.http.get(&command(line)).send()?.good()?.text())
    }
}

fn command(line: &str) -> String {
    format!("/command?plain={}", encode(line))
}

/// `FW version: 2.1.1 # FW target: ...`, or the same as JSON in newer versions.
fn version(words: &str) -> String {
    let rest = words.split_once("FW version:").or_else(|| words.split_once("\"FWVersion\":")).map_or("", |(_, rest)| rest);
    json::clean_to(rest.trim_start_matches([' ', '"']).split(['#', '"', ',', '\n']).next().unwrap_or_default(), 40)
}

impl Link for Esp3d {
    fn info(&self) -> &Info {
        &self.info
    }

    fn status(&self) -> &Status {
        &self.status
    }

    fn step(&mut self) -> Result<Duration> {
        let all = heats(&self.line("M105")?);
        let find = |name: &str| all.iter().find(|(n, _)| n == name).map(|(_, h)| *h);
        if let Some(nozzle) = find("T0").or_else(|| find("T")) {
            self.status.nozzles = vec![nozzle];
        }
        self.status.bed = find("B").or(self.status.bed);
        // every question goes through the printer's slow serial line
        Ok(self.http.net.limits.poll * 5)
    }

    fn act(&mut self, action: &Action) -> Result<()> {
        match action {
            Action::Pause => self.line("M25"),
            Action::Resume => self.line("M24"),
            Action::Stop => self.line("M524"),
            Action::Start { file, .. } => {
                // the serial line is still busy right after a file
                self.http.net.stop.wait(Duration::from_millis(1500))?;
                self.line(&format!("M23 {file}"))?;
                self.line("M24")
            }
            Action::Nozzle { index, degrees } => self.line(&format!("M104 T{index} S{degrees:.0}")),
            Action::Bed { degrees } => self.line(&format!("M140 S{degrees:.0}")),
            Action::Speed { percent } => self.line(&format!("M220 S{percent}")),
            Action::Refresh => self.line("M105"),
            Action::Chamber { .. }
            | Action::Light { .. }
            | Action::ClearProblem
            | Action::Skip { .. }
            | Action::Spool { .. }
            | Action::Refill { .. }
            | Action::Load { .. }
            | Action::Unload
            | Action::Reread { .. }
            | Action::Dry { .. }
            | Action::Fill { .. }
            | Action::Fan { .. }
            | Action::Flow { .. }
            | Action::Offset { .. }
            | Action::Advance { .. }
            | Action::Limits { .. }
            | Action::Emergency
            | Action::Line { .. }
            | Action::Move { .. }
            | Action::Home { .. } => {
                return Err(super::unsupported());
            }
        }
        .map(drop)
    }

    fn uploader(&self, net: Net) -> Result<Box<dyn Uploader>> {
        Ok(Box::new(Sender { http: Http::new(net, self.http.place.clone(), Login::None) }))
    }

    fn camera(&mut self, _: Net) -> Result<Camera> {
        Err(super::no_camera())
    }
}

/// Eight letters and a three-letter ending; longer names crash Marlin.
pub fn short_name(wanted: &str) -> String {
    let (stem, end) = split_name(wanted.rsplit(['/', '\\']).next().unwrap_or(wanted));
    let stem: String = stem.chars().filter(char::is_ascii_alphanumeric).take(8).collect();
    let end = if end.is_empty() { ".gco" } else { &end[..end.len().min(4)] };
    format!("{}{}", if stem.is_empty() { "print" } else { &stem }, end.to_ascii_lowercase())
}

struct Sender {
    http: Http,
}

impl Uploader for Sender {
    fn name(&self, wanted: &str) -> String {
        short_name(wanted)
    }

    fn send(&mut self, file: &mut LocalFile, name: &str, _: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        if !matches!(name.rsplit('.').next(), Some("gco" | "g")) {
            return Err(wrong_sort("This printer needs a .gcode file."));
        }
        let size = file.size;
        let feed = Feed { before: Vec::new(), file: &mut file.file, from: 0, size, after: Vec::new(), told };
        // the file trickles through the serial line, which can take very long
        let mut http = self.http.clone();
        http.net.limits.stall = Duration::from_secs(300);
        http.post("/upload_serial").wait(Duration::from_secs(600)).multipart(&[], "file", name, feed).send()?.good()?;
        Ok(Sent { file: name.to_owned(), started: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_versions() {
        for (wanted, want) in [
            ("My long benchy name.gcode", "Mylongbe.gco"),
            ("a.g", "a.g"),
            ("ä.gcode", "print.gco"),
            ("x/y z.GCODE", "yz.gco"),
            ("", "print.gco"),
        ] {
            assert_eq!(short_name(wanted), want, "{wanted}");
        }
        assert_eq!(version("FW version: 2.1.1 # FW target:smoothieware # FW HW:Direct SD"), "2.1.1");
        assert_eq!(version(r#"{"cmd":"800","status":"ok","data":{"FWVersion":"3.0.0.a111","x":1}}"#), "3.0.0.a111");
        assert_eq!(version("<html>"), "");
    }
}
