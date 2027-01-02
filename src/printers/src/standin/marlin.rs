//! A board with Marlin at the other end of a cable: it checks numbers and checksums, answers, throws away what waits after an
//! error, and forgets lines it has already had, as `queue.cpp` of Marlin 2.1.2.5 does. The cable between can lose and break bytes.

use std::collections::VecDeque;

/// The small memory for what comes in; more is lost.
const MEMORY: usize = 128;

#[derive(Debug, Default)]
pub struct Board {
    memory: VecDeque<u8>,
    line: Vec<u8>,
    last: i64,
    /// Everything that was carried out, without number and checksum.
    pub done: Vec<String>,
    /// Every byte that arrived, up to a limit; also over a restart.
    pub all: Vec<u8>,
    /// What it wants to say.
    pub out: Vec<u8>,
    pub nozzle: (f64, f64),
    pub bed: (f64, f64),
    /// so many milliseconds each command takes, and those that heat or home
    pub each: u64,
    pub slow: u64,
    busy: u64,
    /// says "busy" while it takes long
    pub keepalive: bool,
    keep: u64,
    pub reports: bool,
    every: Option<u64>,
    since: u64,
    /// the command that is being carried out
    now: Option<String>,
    /// it has stopped for safety
    pub halted: bool,
    /// and does that by itself after so many seconds without a move; 0: never
    pub halts: u32,
    /// where its head is, and whether numbers are steps from there
    pub at: [f64; 3],
    relative: bool,
    /// broken lines it asked for again
    pub again: u32,
    /// something was started at its screen and is printed from the card; how far it has read, and a place that it names whatever it does
    pub card: bool,
    read: u64,
    pub place: Option<(u64, u64)>,
    /// it was built without a card and doesn't know the question for it
    pub cardless: bool,
}

impl Board {
    pub fn new() -> Self {
        Self { nozzle: (21.5, 0.0), bed: (21.0, 0.0), each: 1, slow: 50, keepalive: true, reports: true, ..Self::default() }
    }

    fn say(&mut self, text: &str) {
        self.out.extend_from_slice(text.as_bytes());
        self.out.push(b'\n');
    }

    /// Switched on, or restarted because the cable was plugged in.
    pub fn start(&mut self) {
        let (done, all, again) = (std::mem::take(&mut self.done), std::mem::take(&mut self.all), self.again);
        *self =
            Self { done, all, again, cardless: self.cardless, each: self.each, slow: self.slow, keepalive: self.keepalive, reports: self.reports, halts: self.halts, ..Self::new() };
        self.say("start");
        self.say("echo:Marlin 2.1.2.5");
    }

    pub fn halt(&mut self, why: &str) {
        self.say(&format!("Error:{why}"));
        self.say("Error:Printer halted. kill() called!");
        (self.halted, self.nozzle.1, self.bed.1) = (true, 0.0, 0.0);
    }

    /// It does something else for so long and carries out nothing meanwhile.
    pub fn works(&mut self, ms: u64) {
        self.busy = ms;
    }

    /// Everything that arrived is a question without a value or a number: nothing was set, heated or moved.
    pub fn only_asked(&self) -> bool {
        String::from_utf8_lossy(&self.all).split('\n').all(|l| ["", "M27", "M105", "M115", "M85"].contains(&l))
    }

    pub fn hear(&mut self, bytes: &[u8]) {
        if self.all.len() < 1 << 16 {
            self.all.extend_from_slice(bytes);
        }
        for b in bytes {
            if self.memory.len() < MEMORY {
                self.memory.push_back(*b);
            }
        }
    }

    fn wrong(&mut self, why: &str) {
        self.again += 1;
        self.say(&format!("Error:{why}, Last Line: {}", self.last));
        self.memory.clear();
        self.line.clear();
        self.say(&format!("Resend: {}", self.last + 1));
        self.say("ok");
    }

    fn temperatures(&self) -> String {
        format!("T:{:.2} /{:.2} B:{:.2} /{:.2} @:0 B@:0", self.nozzle.0, self.nozzle.1, self.bed.0, self.bed.1)
    }

    /// `ms` have passed; `time` is the clock.
    pub fn tick(&mut self, time: u64, ms: u64) {
        if self.halted {
            return;
        }
        for heat in [&mut self.nozzle, &mut self.bed] {
            let goal = if heat.1 > 0.0 { heat.1 } else { 21.0 };
            heat.0 += (goal - heat.0) * (ms as f64 / 500.0).min(1.0);
        }
        if self.every.is_some_and(|every| time.saturating_sub(self.since) >= every) {
            self.since = time;
            let text = format!(" {}", self.temperatures());
            self.say(&text);
        }
        let mut left = ms;
        loop {
            if self.busy > 0 {
                let part = self.busy.min(left);
                self.busy -= part;
                left -= part;
                self.keep += part;
                if self.busy > 0 {
                    if self.keepalive && self.keep >= 2_000 {
                        self.keep = 0;
                        self.say("echo:busy: processing");
                    }
                    // it reads on while it works, but only what needs no number
                    self.early();
                    return;
                }
            }
            if let Some(line) = self.now.take() {
                self.finish(&line);
            }
            let Some(line) = self.next() else { return };
            let code = line.split(' ').next().unwrap_or_default();
            self.busy = if matches!(code, "G28" | "G29" | "M109" | "M190" | "M400") { self.slow } else { self.each };
            self.keep = 0;
            self.now = Some(line);
            if self.busy == 0 {
                continue;
            }
            if left == 0 {
                return;
            }
        }
    }

    fn early(&mut self) {
        let bytes: Vec<u8> = self.memory.iter().copied().collect();
        let text = String::from_utf8_lossy(&bytes);
        // built with EMERGENCY_PARSER, as most are
        if text.lines().any(|l| l == "M112") {
            self.memory.clear();
            self.now = None;
            self.busy = 0;
            return self.halt("M112 Shutdown");
        }
        if text.lines().any(|l| l == "M108" || l == "M410") {
            self.busy = 0;
            self.nozzle.1 = self.nozzle.0;
        }
    }

    /// The next good line out of the memory.
    fn next(&mut self) -> Option<String> {
        while let Some(b) = self.memory.pop_front() {
            if b != b'\n' && b != b'\r' {
                if self.line.len() < 95 {
                    self.line.push(b);
                }
                continue;
            }
            if self.line.is_empty() {
                continue;
            }
            let line = String::from_utf8_lossy(&std::mem::take(&mut self.line)).trim_start().to_owned();
            let Some(rest) = line.strip_prefix('N') else { return Some(line) };
            let reset = line.contains("M110");
            let digits = |t: &str| {
                let end = t.char_indices().find(|(i, c)| !(c.is_ascii_digit() || *i == 0 && *c == '-')).map_or(t.len(), |(i, _)| i);
                t[..end].parse::<i64>().unwrap_or(0)
            };
            let number = match line.get(4..).and_then(|t| t.find('N').map(|i| &t[i + 1..])).filter(|_| reset) {
                Some(second) => digits(second),
                None => digits(rest),
            };
            if number != self.last + 1 && !reset {
                if (self.last - 1..=self.last).contains(&number) {
                    // had it already: not a word
                    continue;
                }
                self.wrong("Line Number is not Last Line Number+1");
                return None;
            }
            let Some(star) = line.rfind('*') else {
                self.wrong("No Checksum with line number");
                return None;
            };
            let sum = line.as_bytes()[..star].iter().fold(0u8, |a, b| a ^ b);
            if digits(&line[star + 1..]) != i64::from(sum) {
                self.wrong("checksum mismatch");
                return None;
            }
            self.last = number;
            let text = line[..star].split_once(' ').map_or("", |(_, t)| t);
            return Some(text.to_owned());
        }
        None
    }

    fn finish(&mut self, line: &str) {
        // what is left of a line whose first letters got lost is no command
        if !line.starts_with(['G', 'M', 'T']) {
            let text = format!("echo:Unknown command: \"{line}\"");
            self.say(&text);
            return self.say("ok");
        }
        self.done.push(line.to_owned());
        let value = |letter: char| line.split(' ').find_map(|w| w.strip_prefix(letter)?.parse::<f64>().ok());
        match line.split(' ').next().unwrap_or_default() {
            "M105" => {
                let text = format!("ok {}", self.temperatures());
                return self.say(&text);
            }
            // without a number it does nothing
            "M104" | "M109" => self.nozzle.1 = value('S').unwrap_or(self.nozzle.1),
            "M140" | "M190" => self.bed.1 = value('S').unwrap_or(self.bed.1),
            "M155" if self.reports => self.every = value('S').filter(|s| *s > 0.0).map(|s| (s * 1000.0) as u64),
            "M115" => {
                self.say("FIRMWARE_NAME:Marlin 2.1.2.5 (Sep  1 2024 12:00:00) SOURCE_CODE_URL:github.com/MarlinFirmware/Marlin PROTOCOL_VERSION:1.0 MACHINE_TYPE:Ender-3 EXTRUDER_COUNT:1 UUID:cede2a2f-41a2-4748-9b12-c55c62f367ff");
                self.say("Cap:EEPROM:1");
                let reports = format!("Cap:AUTOREPORT_TEMP:{}", u8::from(self.reports));
                self.say(&reports);
                self.say("Cap:BABYSTEPPING:1");
            }
            "M85" => {
                let text = format!("Inactivity timeout {} s.", self.halts);
                self.say(&text);
            }
            "G90" => self.relative = false,
            "G91" => self.relative = true,
            "G28" => {
                let named = ['X', 'Y', 'Z'].map(|a| line.contains(a));
                for i in 0..3 {
                    if named[i] || named == [false; 3] {
                        self.at[i] = [0.0, 0.0, 10.0][i];
                    }
                }
            }
            "G0" | "G1" => {
                for (i, axis) in ['X', 'Y', 'Z'].into_iter().enumerate() {
                    if let Some(way) = value(axis) {
                        self.at[i] = if self.relative { self.at[i] + way } else { way };
                    }
                }
            }
            "M114" => {
                let [x, y, z] = self.at;
                self.say(&format!("X:{x:.2} Y:{y:.2} Z:{z:.2} E:0.00 Count X:0 Y:0 Z:0"));
            }
            "M27" if self.cardless => {
                self.done.pop();
                self.say("echo:Unknown command: \"M27\"");
            }
            "M27" => {
                self.read += 512;
                let place = self.place.or(self.card.then_some((self.read, 815_234)));
                self.say(&place.map_or("Not SD printing".into(), |(at, all)| format!("SD printing byte {at}/{all}")));
            }
            "M112" => return self.halt("emergency stop"),
            _ => {}
        }
        self.say("ok");
    }
}

/// What happens to bytes on their way, always the same for the same seed.
#[derive(Clone, Debug, Default)]
pub struct Cable {
    /// Out of a thousand bytes so many are lost, and so many are broken; both ways.
    pub lost: u32,
    pub broken: u32,
    pub seed: u64,
    /// So many good bytes at least between two faults.
    pub gap: u32,
    pub good: u32,
}

impl Cable {
    fn chance(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.seed >> 33) % 1000) as u32
    }

    pub fn carry(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(bytes.len());
        for b in bytes {
            let chance = if self.good < self.gap { 1000 } else { self.chance() };
            self.good = if chance < self.lost + self.broken { 0 } else { self.good.saturating_add(1) };
            if chance < self.lost {
                continue;
            }
            out.push(if chance < self.lost + self.broken { b ^ (1 << (self.seed >> 50) % 7) } else { *b });
        }
        out
    }
}
