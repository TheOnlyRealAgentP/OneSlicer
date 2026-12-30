//! Color math: sRGB, OKLCH and the contrast formula of the web accessibility guidelines (WCAG 2).

/// An sRGB color, 8 bits a channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// Lightness 0..1, chroma 0..~0.37, hue in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lch {
    pub l: f64,
    pub c: f64,
    pub h: f64,
}

pub const fn lch(l: f64, c: f64, h: f64) -> Lch {
    Lch { l, c, h }
}

impl Rgb {
    pub fn argb(self) -> u32 {
        0xff00_0000 | (self.0 as u32) << 16 | (self.1 as u32) << 8 | self.2 as u32
    }
    pub fn from_argb(v: u32) -> Rgb {
        Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }
    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }
    pub fn parse(s: &str) -> Option<Rgb> {
        let s = s.strip_prefix('#').unwrap_or(s);
        if s.len() != 6 || !s.is_ascii() {
            return None;
        }
        u32::from_str_radix(s, 16).ok().map(Rgb::from_argb)
    }
    pub fn linear(self) -> [f64; 3] {
        [to_linear(self.0), to_linear(self.1), to_linear(self.2)]
    }
    /// relative luminance
    pub fn luminance(self) -> f64 {
        let [r, g, b] = self.linear();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
    /// `over` laid on this color with the given strength (0..1), mixed the way a screen mixes it
    pub fn mix(self, over: Rgb, strength: f64) -> Rgb {
        let m = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * strength).round().clamp(0., 255.) as u8;
        Rgb(m(self.0, over.0), m(self.1, over.1), m(self.2, over.2))
    }
    pub fn lch(self) -> Lch {
        let [r, g, b] = self.linear();
        let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
        let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
        let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
        let (ll, a, bb) = (
            0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
        );
        Lch { l: ll, c: a.hypot(bb), h: bb.atan2(a).to_degrees().rem_euclid(360.) }
    }
}

fn to_linear(v: u8) -> f64 {
    let v = v as f64 / 255.;
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

pub fn to_srgb(v: f64) -> u8 {
    let v = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.max(0.).powf(1. / 2.4) - 0.055 };
    (v * 255.).round().clamp(0., 255.) as u8
}

impl Lch {
    fn linear(self) -> [f64; 3] {
        let (a, b) = (self.c * self.h.to_radians().cos(), self.c * self.h.to_radians().sin());
        let l = (self.l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
        let m = (self.l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
        let s = (self.l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
        [
            4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
            -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
            -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
        ]
    }
    fn fits(self) -> bool {
        self.linear().iter().all(|v| (-0.0005..=1.0005).contains(v))
    }
    /// The screen color. A color no screen can show keeps lightness and hue and gives up chroma.
    pub fn rgb(self) -> Rgb {
        let mut x = Lch { l: self.l.clamp(0., 1.), ..self };
        if !x.fits() {
            let (mut lo, mut hi) = (0., x.c);
            for _ in 0..24 {
                x.c = (lo + hi) / 2.;
                if x.fits() { lo = x.c } else { hi = x.c }
            }
            x.c = lo;
        }
        let [r, g, b] = x.linear();
        Rgb(to_srgb(r), to_srgb(g), to_srgb(b))
    }
    pub fn with_l(self, l: f64) -> Lch {
        Lch { l, ..self }
    }
}

/// Contrast ratio 1..21.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (a.luminance(), b.luminance());
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

pub fn worst_contrast(c: Rgb, on: &[Rgb]) -> f64 {
    on.iter().map(|b| contrast(c, *b)).fold(f64::INFINITY, f64::min)
}

/// Moves the lightness of `c` as little as needed until it reaches `ratio` on every background.
/// `up`: toward white (dark schemes), else toward black. White or black is the end of the way.
pub fn readable(c: Lch, on: &[Rgb], ratio: f64, up: bool) -> Rgb {
    let mut l = c.l;
    loop {
        let r = c.with_l(l).rgb();
        if worst_contrast(r, on) >= ratio {
            return r;
        }
        l += if up { 0.004 } else { -0.004 };
        if !(0. ..=1.).contains(&l) {
            return if up { Rgb(255, 255, 255) } else { Rgb(0, 0, 0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_contrasts() {
        assert!((contrast(Rgb(0, 0, 0), Rgb(255, 255, 255)) - 21.).abs() < 1e-9);
        assert!((contrast(Rgb(0x76, 0x76, 0x76), Rgb(255, 255, 255)) - 4.54).abs() < 0.01);
        assert_eq!(contrast(Rgb(9, 9, 9), Rgb(9, 9, 9)), 1.);
    }

    #[test]
    fn every_color_survives_the_round_trip() {
        for r in (0..=255u32).step_by(15) {
            for g in (0..=255u32).step_by(15) {
                for b in (0..=255u32).step_by(15) {
                    let c = Rgb(r as u8, g as u8, b as u8);
                    let d = c.lch().rgb();
                    let off = (c.0 as i32 - d.0 as i32).abs().max((c.1 as i32 - d.1 as i32).abs()).max((c.2 as i32 - d.2 as i32).abs());
                    assert!(off <= 1, "{} became {}", c.hex(), d.hex());
                }
            }
        }
    }

    #[test]
    fn impossible_colors_keep_their_lightness() {
        for h in (0..360).step_by(7) {
            for l in [0.2, 0.5, 0.8] {
                assert!((lch(l, 0.4, h as f64).rgb().lch().l - l).abs() < 0.01);
            }
        }
    }

    #[test]
    fn parses_only_real_hex() {
        assert_eq!(Rgb::parse("#FFD60A"), Some(Rgb(255, 214, 10)));
        assert_eq!(Rgb::parse("ffd60a"), Some(Rgb(255, 214, 10)));
        for bad in ["", "#", "#FFF", "#GGGGGG", "#FFD60A0", "ä€123"] {
            assert_eq!(Rgb::parse(bad), None, "{bad}");
        }
    }
}
