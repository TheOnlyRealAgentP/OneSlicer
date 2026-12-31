//! The chips between a USB cable and the board of a printer, and what they want to hear before they pass anything on: 8 bits,
//! no parity, one stop bit, at a speed.
//!
//! The orders are those of usb-serial-for-android (github.com/mik3y/usb-serial-for-android), written anew in Rust:
//! Copyright (c) 2011-2013 Google Inc., Copyright (c) 2013 Mike Wakerly; MIT License, see
//! `LICENSE-usb-serial-for-android.txt`. CDC-ACM is
//! described in the USB specification (class definitions for communication devices, PSTN 6.3).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    /// The processor of the board speaks USB itself. The interface that takes orders.
    Acm { control: u8 },
    /// WCH CH340, CH341
    Ch34x,
    /// Silicon Labs CP2102 and its relatives
    Cp210x,
    /// `with_port`: the fast ones with a letter H, and those with several ports, want the number of the port along with the speed.
    Ftdi { with_port: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Vendor,
    Class,
}

/// One order over the control pipe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub kind: Kind,
    /// to the interface, not to the whole device
    pub interface: bool,
    pub request: u8,
    pub value: u16,
    pub index: u16,
    pub data: Vec<u8>,
    /// Reads so many bytes instead; what comes does not matter.
    pub answer: u16,
}

fn out(request: u8, value: u16, index: u16) -> Order {
    Order { kind: Kind::Vendor, interface: false, request, value, index, data: Vec::new(), answer: 0 }
}

/// What is known about a USB device before it is opened.
#[derive(Clone, Debug, Default)]
pub struct Device {
    pub vendor: u16,
    pub product: u16,
    /// `bcdDevice`; FTDI writes the sort of its chip there
    pub version: u16,
    /// number, class, subclass
    pub interfaces: Vec<(u8, u8, u8)>,
}

const COMMUNICATION: u8 = 2;
const ACM: u8 = 2;

impl Chip {
    /// `None`: nothing this program can talk to.
    pub fn of(device: &Device) -> Option<Self> {
        match (device.vendor, device.product) {
            (0x1a86, 0x7523 | 0x5523 | 0x7522) => Some(Chip::Ch34x),
            (0x10c4, 0xea60 | 0xea70 | 0xea71) => Some(Chip::Cp210x),
            (0x0403, 0x6001 | 0x6010 | 0x6011 | 0x6014 | 0x6015) => {
                Some(Chip::Ftdi { with_port: matches!(device.version >> 8, 7..=9) || device.interfaces.len() > 1 })
            }
            _ => device.interfaces.iter().find(|i| (i.1, i.2) == (COMMUNICATION, ACM)).map(|i| Chip::Acm { control: i.0 }),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Chip::Acm { .. } => "USB",
            Chip::Ch34x => "CH340",
            Chip::Cp210x => "CP210x",
            Chip::Ftdi { .. } => "FTDI",
        }
    }

    /// Once, right after it was opened. "Ready" (DTR) is set: some boards say nothing without it, and it restarts others,
    /// just as on a computer.
    pub fn begin(self) -> Vec<Order> {
        match self {
            Chip::Acm { control } => vec![acm(control, 0x22, 3, Vec::new())],
            Chip::Ch34x => {
                let read = |request: u8, value: u16| Order { answer: 2, ..out(request, value, 0) };
                let mut all = vec![read(0x5f, 0), out(0xa1, 0, 0)];
                all.extend(self.speed(9_600));
                // enabled in both directions, 8 bits
                all.extend([read(0x95, 0x2518), out(0x9a, 0x2518, 0xc3), read(0x95, 0x0706), out(0xa1, 0x501f, 0xd90a)]);
                all.extend(self.speed(9_600));
                // DTR and RTS, upside down
                all.extend([out(0xa4, !0x60, 0), read(0x95, 0x0706)]);
                all
            }
            Chip::Cp210x => {
                let order = |request: u8, value: u16| Order { interface: true, ..out(request, value, 0) };
                vec![order(0x00, 1), order(0x07, 0x303), order(0x03, 0x0800)]
            }
            Chip::Ftdi { .. } => {
                // reset; DTR and RTS; no flow control; 8 bits; answers after 1 ms instead of 16
                vec![out(0, 0, 1), out(1, 0x0101, 1), out(1, 0x0202, 1), out(2, 0, 1), out(4, 8, 1), out(9, 1, 1)]
            }
        }
    }

    pub fn speed(self, speed: u32) -> Vec<Order> {
        match self {
            Chip::Acm { control } => {
                let mut data = speed.to_le_bytes().to_vec();
                // one stop bit, no parity, 8 bits
                data.extend([0, 0, 8]);
                vec![acm(control, 0x20, 0, data)]
            }
            Chip::Ch34x => {
                let (mut factor, mut divisor) = match speed {
                    921_600 => (0x10000 - 0xf300, 7),
                    307_200 => (0x10000 - 0xd900, 7),
                    _ => (1_532_620_800 / speed.max(50), 3),
                };
                while factor > 0xfff0 && divisor > 0 {
                    factor >>= 3;
                    divisor -= 1;
                }
                let factor = 0x10000 - factor.min(0xfff0);
                // bit 7: passes on at once what comes, not only when its memory is full
                vec![out(0x9a, 0x1312, (factor & 0xff00) as u16 | divisor | 0x80), out(0x9a, 0x0f2c, (factor & 0xff) as u16)]
            }
            Chip::Cp210x => vec![Order { interface: true, data: speed.to_le_bytes().to_vec(), ..out(0x1e, 0, 0) }],
            Chip::Ftdi { with_port } => {
                let (divisor, eighths) = match speed {
                    2_500_000.. => (0, 0),
                    1_750_000.. => (1, 0),
                    _ => {
                        let eighths = (48_000_000 / speed.max(184)).div_ceil(2);
                        (eighths >> 3, eighths & 7)
                    }
                };
                // the eighths are written in an order of their own
                let (high, low) =
                    [(0, 0), (0xc000, 0), (0x8000, 0), (0, 1), (0x4000, 0), (0x4000, 1), (0x8000, 1), (0xc000, 1)][eighths as usize];
                let index = if with_port { low << 8 | 1 } else { low };
                vec![out(3, divisor as u16 | high, index)]
            }
        }
    }

    /// What came in, without what the chip itself adds: FTDI puts two bytes about its state before each packet.
    pub fn plain(self, bytes: &[u8], packet: usize) -> Vec<u8> {
        match self {
            Chip::Ftdi { .. } => bytes.chunks(packet.max(3)).flat_map(|p| p.get(2..).unwrap_or_default()).copied().collect(),
            _ => bytes.to_vec(),
        }
    }
}

fn acm(control: u8, request: u8, value: u16, data: Vec<u8>) -> Order {
    Order { kind: Kind::Class, interface: true, request, value, index: control.into(), data, answer: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(vendor: u16, product: u16, version: u16, interfaces: &[(u8, u8, u8)]) -> Device {
        Device { vendor, product, version, interfaces: interfaces.to_vec() }
    }

    #[test]
    fn which_chip() {
        let one = [(0, 255, 1)];
        assert_eq!(Chip::of(&device(0x1a86, 0x7523, 0x264, &one)), Some(Chip::Ch34x));
        assert_eq!(Chip::of(&device(0x10c4, 0xea60, 0x100, &one)), Some(Chip::Cp210x));
        assert_eq!(Chip::of(&device(0x0403, 0x6001, 0x600, &one)), Some(Chip::Ftdi { with_port: false }));
        assert_eq!(Chip::of(&device(0x0403, 0x6014, 0x900, &one)), Some(Chip::Ftdi { with_port: true }));
        // a board with its own USB, and a memory stick beside it
        assert_eq!(Chip::of(&device(0x1d50, 0x6029, 0x100, &[(0, 8, 6), (1, 2, 2), (2, 10, 0)])), Some(Chip::Acm { control: 1 }));
        assert_eq!(Chip::of(&device(0x046d, 0xc52b, 0x100, &[(0, 3, 1)])), None, "a mouse");
    }

    /// The numbers the open library logs for these speeds, worked out by its formulas.
    #[test]
    fn speeds() {
        let words = |chip: Chip, speed: u32| chip.speed(speed).iter().map(|o| (o.value, o.index)).collect::<Vec<_>>();
        assert_eq!(words(Chip::Ch34x, 115_200), [(0x1312, 0xcc83), (0x0f2c, 0x08)]);
        assert_eq!(words(Chip::Ch34x, 250_000), [(0x1312, 0xe883), (0x0f2c, 0x0e)]);
        assert_eq!(words(Chip::Ch34x, 9_600), [(0x1312, 0xb282), (0x0f2c, 0x0c)]);
        assert_eq!(words(Chip::Ch34x, 921_600), [(0x1312, 0xf387), (0x0f2c, 0)]);
        let ftdi = Chip::Ftdi { with_port: false };
        assert_eq!(words(ftdi, 115_200), [(0x001a, 0)]);
        assert_eq!(words(ftdi, 250_000), [(0x000c, 0)]);
        assert_eq!(words(ftdi, 57_600), [(0xc034, 0)]);
        assert_eq!(words(ftdi, 38_400), [(0xc04e, 0)]);
        assert_eq!(words(ftdi, 1_000_000), [(0x0003, 0)]);
        assert_eq!(words(ftdi, 9_600), [(0x4138, 0)]);
        assert_eq!(words(Chip::Ch34x, 1_000_000), [(0x1312, 0xfa83), (0x0f2c, 0x04)]);
        assert_eq!(words(ftdi, 3_000_000), [(0, 0)]);
        assert_eq!(words(Chip::Ftdi { with_port: true }, 115_200), [(0x001a, 1)]);
        assert_eq!(Chip::Cp210x.speed(250_000)[0].data, [0x90, 0xd0, 0x03, 0x00]);
        assert_eq!(
            Chip::Acm { control: 1 }.speed(115_200)[0],
            Order { kind: Kind::Class, interface: true, request: 0x20, value: 0, index: 1, data: vec![0, 0xc2, 1, 0, 0, 0, 8], answer: 0 }
        );
    }

    #[test]
    fn only_what_the_board_said() {
        let chip = Chip::Ftdi { with_port: false };
        let mut two = vec![1, 0x60];
        two.extend([b'a'; 62]);
        two.extend([1, 0x60, b'o', b'k']);
        assert_eq!(chip.plain(&two, 64), [vec![b'a'; 62], b"ok".to_vec()].concat());
        assert!(chip.plain(&[1, 0x60], 64).is_empty() && chip.plain(&[1], 64).is_empty());
        assert_eq!(Chip::Ch34x.plain(b"ok\n", 32), b"ok\n");
    }

    proptest::proptest! {
        #[test]
        fn any_speed_is_handled(speed in 0u32.., with_port in proptest::bool::ANY) {
            for chip in [Chip::Ch34x, Chip::Cp210x, Chip::Ftdi { with_port }, Chip::Acm { control: 0 }] { assert!(!chip.speed(speed).is_empty()); }
        }
    }
}
