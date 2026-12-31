//! A picture as somebody took or drew it: JPG, PNG or WebP. Large ones are made smaller while they are read, so that a photo of 100 megapixels takes no
//! more memory than a small one; a phone's picture stands upright as its own notes say.
use crate::{Result, Say};
use std::io::Cursor;

/// No picture is worked on with more points on its longer side: more than a printer can show.
pub const MOST: usize = 2000;
/// No file is larger than this, no picture has more points, and none that has to be read as a whole.
const MOST_BYTES: usize = 150_000_000;
const MOST_POINTS: u64 = 250_000_000;
const MOST_AT_ONCE: u64 = 40_000_000;

/// Points in rows from the top, four bytes each: red, green, blue, and how solid it is.
#[derive(Clone, Default, PartialEq)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
    /// as large as it came
    pub came: (u32, u32),
}
impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture {} x {}", self.w, self.h)
    }
}

fn broken() -> Say {
    Say::new("This picture can't be read. The file is damaged or not complete.")
}
fn too_large() -> Say {
    Say::new("This picture is too large. Up to 250 megapixels can be read.")
}

/// What kind of file it is, by its first bytes; the ending of its name says nothing.
fn kind(b: &[u8]) -> &'static str {
    let at = |i: usize, s: &[u8]| b.get(i..i + s.len()) == Some(s);
    if at(0, &[0xff, 0xd8, 0xff]) { "jpg" }
    else if at(0, b"\x89PNG\r\n\x1a\n") { "png" }
    else if at(0, b"RIFF") && at(8, b"WEBP") { "webp" }
    else if at(0, b"GIF8") { "GIF" }
    else if at(0, b"BM") { "BMP" }
    else if at(4, b"ftyphei") || at(4, b"ftyphev") || at(4, b"ftypmif1") { "HEIC" }
    else if at(4, b"ftypavif") { "AVIF" }
    else if at(0, b"II*\0") || at(0, b"MM\0*") { "TIFF" }
    else if at(0, b"%PDF") { "PDF" }
    else if b.iter().take(512).collect::<Vec<_>>().windows(4).any(|w| w.iter().map(|c| c.to_ascii_lowercase()).eq(*b"<svg")) { "SVG" }
    else { "" }
}

impl Picture {
    pub fn open(bytes: &[u8]) -> Result<Picture> {
        if bytes.is_empty() { return Err(Say::new("The file is empty.")) }
        if bytes.len() > MOST_BYTES { return Err(too_large()) }
        let p = match kind(bytes) {
            "jpg" => jpg(bytes),
            "png" => png(bytes),
            "webp" => webp(bytes),
            "SVG" => return Err(Say::new("This is a drawing, not a picture. Open it in the design tool: there it can be pulled up.")),
            "" => return Err(Say::new("This is no picture that can be read here. JPG, PNG and WebP can.")),
            other => return Err(Say::new("%1% can't be read here. Save the picture as JPG or PNG first.").with(other)),
        }?;
        if p.w == 0 || p.h == 0 { Err(broken()) } else { Ok(p) }
    }

    /// Turned by quarters to the right, and mirrored first when `flip` says so.
    pub fn turned(self, quarters: u8, flip: bool) -> Picture {
        let q = quarters % 4;
        if q == 0 && !flip { return self }
        let (w, h) = if q % 2 == 0 { (self.w, self.h) } else { (self.h, self.w) };
        let mut rgba = vec![0; self.rgba.len()];
        for (y, row) in rgba.chunks_exact_mut(w * 4).enumerate() {
            for (x, to) in row.chunks_exact_mut(4).enumerate() {
                let (mut a, b) = match q { 0 => (x, y), 1 => (y, self.h - 1 - x), 2 => (self.w - 1 - x, self.h - 1 - y), _ => (self.w - 1 - y, x) };
                if flip { a = self.w - 1 - a }
                let i = (b * self.w + a) * 4;
                to.copy_from_slice(&self.rgba[i..i + 4]);
            }
        }
        let came = if q % 2 == 0 { self.came } else { (self.came.1, self.came.0) };
        Picture { w, h, rgba, came }
    }

    /// As a small PNG for the screen: at most `most` points on its longer side.
    pub fn small_png(&self, most: usize) -> Vec<u8> {
        let k = (most as f64 / self.w.max(self.h) as f64).min(1.0);
        let (w, h) = (((self.w as f64 * k).round() as usize).max(1), ((self.h as f64 * k).round() as usize).max(1));
        let mut shrink = Shrink::new(self.w, self.h, w, h);
        for row in self.rgba.chunks_exact(self.w * 4) { shrink.row(row.as_chunks::<4>().0.iter().copied()); }
        to_png(w, h, &shrink.done(self.came).rgba, png::ColorType::Rgba)
    }
}

pub(crate) fn to_png(w: usize, h: usize, data: &[u8], color: png::ColorType) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w as u32, h as u32);
    e.set_color(color);
    e.set_compression(png::Compression::Fast);
    // writing into memory does not fail
    if let Ok(mut w) = e.write_header() { let _ = w.write_image_data(data); }
    out
}

/// Takes rows of a large picture and keeps their average in fewer points, never more than one row of the large one at a time.
struct Shrink {
    from: (usize, usize),
    to: (usize, usize),
    /// which column of the small one each column belongs to
    column: Vec<u32>,
    count: Vec<u32>,
    sum: Vec<[u32; 4]>,
    lines: u32,
    y: usize,
    out: Vec<u8>,
}
impl Shrink {
    fn new(w: usize, h: usize, to_w: usize, to_h: usize) -> Shrink {
        let column: Vec<u32> = (0..w).map(|x| (x * to_w / w) as u32).collect();
        let mut count = vec![0; to_w];
        for c in &column { count[*c as usize] += 1 }
        Shrink { from: (w, h), to: (to_w, to_h), column, count, sum: vec![[0; 4]; to_w], lines: 0, y: 0, out: Vec::with_capacity(to_w * to_h * 4) }
    }
    /// to what size a picture is brought
    fn fit(w: usize, h: usize) -> Shrink {
        let k = (MOST as f64 / w.max(h) as f64).min(1.0);
        Shrink::new(w, h, ((w as f64 * k).round() as usize).clamp(1, MOST), ((h as f64 * k).round() as usize).clamp(1, MOST))
    }
    fn row(&mut self, points: impl Iterator<Item = [u8; 4]>) {
        if self.y >= self.from.1 { return }
        for (p, c) in points.zip(&self.column) {
            let s = &mut self.sum[*c as usize];
            // what is not there has no color either
            let a = u32::from(p[3]);
            for i in 0..3 { s[i] += u32::from(p[i]) * a / 255 }
            s[3] += a;
        }
        self.lines += 1;
        let next = (self.y + 1) * self.to.1 / self.from.1;
        if self.y + 1 == self.from.1 || next > self.y * self.to.1 / self.from.1 { self.write() }
        self.y += 1;
    }
    fn write(&mut self) {
        for (s, n) in self.sum.iter_mut().zip(&self.count) {
            let a = s[3];
            for c in &s[..3] { self.out.push(if a == 0 { 255 } else { (c * 255 / a).min(255) as u8 }) }
            self.out.push((a / (n * self.lines).max(1)) as u8);
            *s = [0; 4];
        }
        self.lines = 0;
    }
    /// A file that ends too early gives white for what is missing.
    fn done(mut self, came: (u32, u32)) -> Picture {
        if self.lines > 0 { self.write() }
        self.out.resize(self.to.0 * self.to.1 * 4, 255);
        Picture { w: self.to.0, h: self.to.1, rgba: self.out, came }
    }
}

fn allowed(w: u32, h: u32, at_once: bool) -> Result<()> {
    if w == 0 || h == 0 { return Err(broken()) }
    let n = u64::from(w) * u64::from(h);
    if n > MOST_POINTS { return Err(too_large()) }
    if at_once && n > MOST_AT_ONCE { return Err(Say::new("This kind of file can only be read up to 40 megapixels. Save the picture smaller.")) }
    Ok(())
}

fn jpg(bytes: &[u8]) -> Result<Picture> {
    use jpeg_decoder::{CodingProcess, Decoder, PixelFormat};
    let mut d = Decoder::new(Cursor::new(bytes));
    d.read_info().map_err(|_| broken())?;
    let i = d.info().ok_or_else(broken)?;
    let came = (u32::from(i.width), u32::from(i.height));
    // one that is sent in passes has to be held as a whole
    allowed(came.0, came.1, i.coding_process == CodingProcess::DctProgressive)?;
    let k = (MOST as f64 / f64::from(came.0.max(came.1))).min(1.0);
    d.set_max_decoding_buffer_size(600_000_000);
    let (w, h) = d.scale((f64::from(came.0) * k).ceil() as u16, (f64::from(came.1) * k).ceil() as u16).map_err(|_| broken())?;
    let data = d.decode().map_err(|_| broken())?;
    let (w, h) = (usize::from(w), usize::from(h));
    let mut s = Shrink::fit(w, h);
    let step = i.pixel_format.pixel_bytes();
    if data.len() < w * h * step { return Err(broken()) }
    for row in data.chunks_exact(w * step) {
        match i.pixel_format {
            PixelFormat::L8 => s.row(row.iter().map(|v| [*v, *v, *v, 255])),
            PixelFormat::L16 => s.row(row.chunks_exact(2).map(|v| [v[1], v[1], v[1], 255])),
            PixelFormat::RGB24 => s.row(row.chunks_exact(3).map(|v| [v[0], v[1], v[2], 255])),
            PixelFormat::CMYK32 => s.row(row.chunks_exact(4).map(|v| { let k = 255 - u32::from(v[3]); let c = |x: u8| ((255 - u32::from(x)) * k / 255) as u8; [c(v[0]), c(v[1]), c(v[2]), 255] })),
        }
    }
    let p = s.done(came);
    Ok(upright(p, d.exif_data().map_or(1, orientation)))
}

fn png(bytes: &[u8]) -> Result<Picture> {
    let mut d = png::Decoder::new_with_limits(Cursor::new(bytes), png::Limits { bytes: 400_000_000 });
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = d.read_info().map_err(|_| broken())?;
    let i = r.info();
    let (w, h, woven) = (i.width, i.height, i.interlaced);
    allowed(w, h, woven)?;
    let turn = i.exif_metadata.as_ref().map_or(1, |e| orientation(e));
    let (color, _) = r.output_color_type();
    let n = color.samples();
    let point = |v: &[u8]| match n { 1 => [v[0], v[0], v[0], 255], 2 => [v[0], v[0], v[0], v[1]], 3 => [v[0], v[1], v[2], 255], _ => [v[0], v[1], v[2], v[3]] };
    let mut s = Shrink::fit(w as usize, h as usize);
    if woven {
        let mut all = vec![0; r.output_buffer_size().ok_or_else(too_large)?];
        r.next_frame(&mut all).map_err(|_| broken())?;
        for row in all.chunks_exact(w as usize * n) { s.row(row.chunks_exact(n).map(point)) }
    } else {
        let mut lines = 0;
        // what came of a file that breaks off is used when it is most of it
        while let Ok(Some(row)) = r.next_row() { s.row(row.data().chunks_exact(n).map(point)); lines += 1 }
        if lines * 10 < h as usize * 9 { return Err(broken()) }
    }
    Ok(upright(s.done((w, h)), turn))
}

fn webp(bytes: &[u8]) -> Result<Picture> {
    let mut d = image_webp::WebPDecoder::new(Cursor::new(bytes)).map_err(|_| broken())?;
    let (w, h) = d.dimensions();
    allowed(w, h, true)?;
    d.set_memory_limit(400_000_000);
    let turn = d.exif_metadata().ok().flatten().map_or(1, |e| orientation(&e));
    let n = if d.has_alpha() { 4 } else { 3 };
    let mut all = vec![0; d.output_buffer_size().ok_or_else(too_large)?];
    d.read_image(&mut all).map_err(|_| broken())?;
    let mut s = Shrink::fit(w as usize, h as usize);
    for row in all.chunks_exact(w as usize * n) { s.row(row.chunks_exact(n).map(|v| [v[0], v[1], v[2], if n == 4 { v[3] } else { 255 }])) }
    Ok(upright(s.done((w, h)), turn))
}

/// How the camera was held, from its notes in the file: 1 to 8, 1 for upright and whenever nothing sensible is there.
fn orientation(exif: &[u8]) -> u8 {
    let e = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
    let big = match e.get(..4) { Some(b"MM\0*") => true, Some(b"II*\0") => false, _ => return 1 };
    let two = |i: usize| e.get(i..i.checked_add(2)?).map(|b| if big { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) });
    let four = |i: usize| Some(if big { u32::from(two(i)?) << 16 | u32::from(two(i + 2)?) } else { u32::from(two(i + 2)?) << 16 | u32::from(two(i)?) });
    let read = || -> Option<u8> {
        let first = four(4)? as usize;
        (0..usize::from(two(first)?)).map(|k| first + 2 + k * 12).find(|i| two(*i) == Some(0x0112)).and_then(|i| u8::try_from(two(i + 8)?).ok())
    };
    read().filter(|o| (1..=8).contains(o)).unwrap_or(1)
}
fn upright(p: Picture, o: u8) -> Picture {
    match o {
        2 => p.turned(0, true),
        3 => p.turned(2, false),
        4 => p.turned(2, true),
        5 => p.turned(3, true),
        6 => p.turned(1, false),
        7 => p.turned(1, true),
        8 => p.turned(3, false),
        _ => p,
    }
}
