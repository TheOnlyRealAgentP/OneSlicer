//! A key tag or a sign from a picture with few colors, such as a logo: each color becomes a part of its own. They stand side by side for printers with
//! several materials, or one on the other, so that one filament after the other is put in at certain heights.
use crate::{Ask, Made, Part, Result, Say, field::{Field, block, disk, turned_over}, form::{Field as Choose, Kind, plain}, go_on, picture::Picture, press::{SOFT, body, laid, missing, net, no_way, places, trimmed}, stack::Piece, tone::Tone};
use solidkit::{Vec2, vec2};

pub const MOST_COLORS: usize = 6;
pub static LOGO: [Choose; 14] = [
    Choose::new("Picture", "count", "Colors", Kind::Count(1, MOST_COLORS as u32), "4").note("At most this many, not counting the background"),
    Choose::new("Picture", "back", "Background", Kind::Choice(&[("plate", "Becomes the plate"), ("gone", "Is cut away")]), "plate"),
    Choose { begin: "0.3", ..SOFT },
    Choose::new("Shape", "form", "Shape", Kind::Choice(&[("key", "Key ring"), ("sign", "Sign"), ("hang", "To hang up")]), "key"),
    Choose::new("Shape", "plate", "Plate", Kind::Choice(&[("block", "Rectangle"), ("around", "Around the picture")]), "block"),
    Choose::new("Shape", "width", "Width", Kind::Size(10.0, 300.0), "50").note("The height follows from the picture"),
    Choose::new("Shape", "edge", "Border around the picture", Kind::Size(0.0, 20.0), "2"),
    Choose::new("Shape", "ring", "Hole", Kind::Size(2.0, 12.0), "5").when(&[("form", &["key", "hang"])]),
    Choose::new("Shape", "base", "Thickness of the plate", Kind::Size(0.8, 10.0), "2"),
    Choose::new("Colors", "colors", "Colors by", Kind::Choice(&[("parts", "Several materials"), ("change", "Changing at heights")]), "change"),
    Choose::new("Colors", "look", "Colors are", Kind::Choice(&[("raised", "Raised"), ("level", "Level with the plate")]), "raised").when(&[("colors", &["parts"])]),
    Choose::new("Colors", "up", "Height of a color", Kind::Size(0.4, 4.0), "0.6"),
    Choose::new("Colors", "ground", "Color of the plate", Kind::Color, "#FFFFFF").when(&[("back", &["gone"])]),
    Choose::new("Printing", "fine", "Layer height set with it", Kind::Switch, "off").note("Thin layers, for this object only").more(),
];

/// How far apart two colors are to the eye, squared, roughly. (No roots of the third order: they come out differently on different machines.)
fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d: [f32; 3] = std::array::from_fn(|i| a[i] - b[i]);
    2.0 * d[0] * d[0] + 4.0 * d[1] * d[1] + 3.0 * d[2] * d[2]
}
/// Nearer colors are one.
const ONE: f32 = 9.0 * 26.0 * 26.0;

/// The colors of a picture, and which of them each point has.
pub struct Palette {
    pub colors: Vec<[u8; 3]>,
    /// the first one is the background, which may also be nothing at all
    pub back: bool,
    pub of: Vec<u8>,
}

/// Finds at most `most` colors besides the background in the part of the picture that is used.
pub fn palette(p: &Picture, crop: [f64; 4], most: usize) -> Palette {
    let (x0, x1) = ((crop[0] * p.w as f64) as usize, ((crop[2] * p.w as f64).ceil() as usize).clamp(1, p.w));
    let (y0, y1) = ((crop[1] * p.h as f64) as usize, ((crop[3] * p.h as f64).ceil() as usize).clamp(1, p.h));
    let (x0, y0) = (x0.min(x1 - 1), y0.min(y1 - 1));
    let at = |x: usize, y: usize| { let c = &p.rgba[(y * p.w + x) * 4..][..4]; ([f32::from(c[0]), f32::from(c[1]), f32::from(c[2])], c[3] >= 128) };
    let flat = |x: usize, y: usize| {
        let (c, a) = at(x, y);
        [(x + 1, y), (x, y + 1), (x.wrapping_sub(1), y), (x, y.wrapping_sub(1))].iter().all(|&(i, j)| i < x0 || j < y0 || i >= x1 || j >= y1 || { let (d, b) = at(i, j); a == b && apart(c, d) < 400.0 })
    };
    // counted in boxes of colors that are nearly the same. The points at the edges of things are mixtures and count only when there is nothing else
    let bin = |c: [f32; 3]| (c[0] as usize >> 3) << 10 | (c[1] as usize >> 3) << 5 | c[2] as usize >> 3;
    let tally = |edges: bool, border: bool| {
        let mut n = vec![(0.0f64, [0.0f64; 3]); 1 << 15];
        let (mut clear, mut all) = (0usize, 0usize);
        for y in y0..y1 { for x in x0..x1 {
            if border && x != x0 && y != y0 && x + 1 != x1 && y + 1 != y1 { continue }
            all += 1;
            let (c, a) = at(x, y);
            if !a { clear += 1; continue }
            if edges || flat(x, y) { let b = &mut n[bin(c)]; b.0 += 1.0; for i in 0..3 { b.1[i] += f64::from(c[i]) } }
        } }
        let l: Vec<(f64, [f32; 3])> = n.into_iter().filter(|b| b.0 > 0.0).map(|b| (b.0, b.1.map(|v| (v / b.0) as f32))).collect();
        (l, clear, all)
    };
    let (mut bins, clear, all) = tally(false, false);
    if bins.iter().map(|b| b.0).sum::<f64>() < 0.2 * (all - clear) as f64 { bins = tally(true, false).0 }
    let heavy = |l: &[(f64, [f32; 3])]| l.iter().copied().reduce(|a, b| if b.0 > a.0 { b } else { a });
    // the background: nothing at all, or one color along most of the border
    let through = clear as f64 > 0.02 * all as f64;
    let (rim, _, around) = tally(true, true);
    let ground = if through { None } else { heavy(&rim).map(|h| h.1).filter(|h| rim.iter().filter(|b| apart(b.1, *h) < ONE).map(|b| b.0).sum::<f64>() > 0.6 * around as f64) };
    let back = through || ground.is_some();
    let mut centers: Vec<[f32; 3]> = ground.into_iter().collect();
    let most = most + usize::from(ground.is_some());
    if centers.is_empty() && let Some(h) = heavy(&bins) { centers.push(h.1) }
    let nearest = |centers: &[[f32; 3]], c: [f32; 3]| centers.iter().enumerate().map(|(i, k)| (apart(*k, c), i)).fold((f32::MAX, 0), |a, b| if b.0 < a.0 { b } else { a });
    let total: f64 = bins.iter().map(|b| b.0).sum();
    while centers.len() < most {
        let far = bins.iter().map(|b| (b.0 * f64::from(nearest(&centers, b.1).0), b)).fold(None::<(f64, &(f64, [f32; 3]))>, |a, b| if a.is_none_or(|a| b.0 > a.0) { Some(b) } else { a });
        let Some((_, b)) = far.filter(|f| f.0 > 0.0) else { break };
        // something that is only a few points or a shade of what is there is no color of the picture
        let share: f64 = bins.iter().filter(|o| apart(o.1, b.1) < ONE / 2.0).map(|o| o.0).sum();
        if nearest(&centers, b.1).0 < ONE || share < 0.002 * total { break }
        centers.push(b.1);
    }
    for _ in 0..12 {
        let mut sum = vec![(0.0f64, [0.0f64; 3]); centers.len()];
        for b in &bins { let s = &mut sum[nearest(&centers, b.1).1]; s.0 += b.0; for i in 0..3 { s.1[i] += b.0 * f64::from(b.1[i]) } }
        for (c, s) in centers.iter_mut().zip(&sum) { if s.0 > 0.0 { *c = s.1.map(|v| (v / s.0) as f32) } }
    }
    let skip = usize::from(through);
    let of = p.rgba.as_chunks::<4>().0.iter().map(|c| if through && c[3] < 128 { 0 } else { (nearest(&centers, [f32::from(c[0]), f32::from(c[1]), f32::from(c[2])]).1 + skip) as u8 }).collect();
    let mut colors: Vec<[u8; 3]> = centers.iter().map(|c| c.map(|v| v.round().clamp(0.0, 255.0) as u8)).collect();
    if through { colors.insert(0, [255; 3]) }
    Palette { colors, back, of }
}

/// How much of each color is at each place of the net; each place belongs to the one with the most. Outside of the picture is background.
struct Shares {
    net: Field,
    of: Vec<Field>,
}
impl Shares {
    /// Where these colors are, against all others.
    fn shape(&self, these: impl Fn(usize) -> bool) -> Field {
        let most = |want: bool| -> Vec<f32> {
            let mut v = vec![0.0f32; self.net.v.len()];
            for (k, f) in self.of.iter().enumerate() { if these(k) == want { for (v, x) in v.iter_mut().zip(&f.v) { *v = v.max(*x) } } }
            v
        };
        let (a, b) = (most(true), most(false));
        self.net.with(a.iter().zip(&b).map(|(a, b)| a - b).collect())
    }
    /// Specks of one color become what is around them.
    fn tidied(mut self, least: f64) -> Shares {
        for k in 0..self.of.len() {
            let f = self.shape(|i| i == k);
            let clean = f.clone().without_specks(least);
            // (only what vanished, holes are specks of the others)
            for (i, (a, b)) in f.v.iter().zip(&clean.v).enumerate() {
                if *a > 0.0 && *b <= 0.0 {
                    let other = (0..self.of.len()).filter(|o| *o != k).max_by(|a, b| self.of[*a].v[i].total_cmp(&self.of[*b].v[i])).unwrap_or(k);
                    let (x, y) = (self.of[k].v[i], self.of[other].v[i]);
                    self.of[k].v[i] = y;
                    self.of[other].v[i] = x;
                }
            }
        }
        self
    }
}

pub fn logo(a: &Ask) -> Result<Made> {
    let v = a.values;
    let p = a.picture.ok_or_else(missing)?;
    let mut tone = Tone::default();
    tone.cut(a.crop);
    let (form, edge, ring) = (v.text("form"), v.number("edge"), v.number("ring"));
    let colors = palette(p, tone.crop, v.number("count") as usize);
    go_on(a.job)?;
    if colors.back {
        let there: Vec<f32> = colors.of.iter().map(|o| f32::from(u8::from(*o > 0))).collect();
        tone = trimmed(&tone, p, |t, w, h| t.sampled(p, &there, w, h));
    }
    let (net, size) = net(&tone, p, v.number("width"), edge + ring + 8.0, a.printer.nozzle)?;
    let (w, h) = places(&net, size);
    let gone = v.text("back") == "gone" && colors.back;
    let mut of = Vec::new();
    for k in 0..colors.colors.len() {
        let mine: Vec<f32> = colors.of.iter().map(|o| f32::from(u8::from(usize::from(*o) == k))).collect();
        let g = tone.sampled(p, &mine, w, h);
        let outside = f32::from(u8::from(k == 0 && colors.back));
        // the mixtures along edges look like a color of their own, but they are thinner than what is softened here
        let points = size.x / ((tone.crop[2] - tone.crop[0]) * p.w as f64);
        of.push(laid(&net, w, h, outside, |i, j| g.at(i, j)).softened(v.number("soft").max(1.6 * points).max(net.step)));
        go_on(a.job)?;
    }
    let shares = Shares { net: net.clone(), of }.tidied((2.0 * a.printer.nozzle).powi(2));
    go_on(a.job)?;
    let first = usize::from(colors.back);
    // the largest color comes first: small things lie on it
    let mut order: Vec<(usize, f64)> = (first..colors.colors.len()).map(|k| (k, shares.shape(|i| i == k).area())).filter(|k| k.1 > 0.0).collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    if order.is_empty() { return Err(Say::new("There is only one color in this picture. Choose another part of it.")) }
    let picture = shares.shape(|i| i >= first);
    let half = vec2(size.x / 2.0 + edge, size.y / 2.0 + edge);
    let around = v.text("plate") == "around" && colors.back;
    // (what lies on the plate never reaches its rim exactly)
    let mut plate = if around { picture.clone().filled().depth().grown(edge.max(0.2)).filled() } else { Field::new(net.at, net.step, net.w, net.h, block(vec2(0.0, 0.0), vec2(half.x.max(size.x / 2.0 + 0.2), half.y.max(size.y / 2.0 + 0.2)), edge.clamp(0.0, 4.0))) };
    if form != "sign" {
        let (l, r) = plate.around().ok_or_else(no_way)?;
        let xs = if form == "key" { vec![top_middle(&plate)] } else { vec![l.x + (r.x - l.x) * 0.16, r.x - (r.x - l.x) * 0.16] };
        let holes: Vec<Vec2> = xs.iter().map(|x| vec2(*x, top(&plate, *x) + ring / 2.0 - 0.3)).collect();
        for c in &holes { plate = plate.or_shape(disk(*c, ring / 2.0 + 2.6)) }
        for c in &holes { plate = plate.without_shape(disk(*c, ring / 2.0)) }
    }
    go_on(a.job)?;
    let (base, up) = (v.number("base"), v.number("up"));
    let heights = v.text("colors") == "change";
    let level = !heights && v.text("look") == "level";
    let up = if level { up.min(base - 0.4).max(0.2) } else { up };
    let ground = if gone || !colors.back { v.color("ground") } else if colors.colors[0] == [255; 3] { [255; 3] } else { colors.colors[0] };
    let mut made = Made::default();
    let mesh = body(0.0, |by| {
        let whole = plate.rings(by);
        if level { vec![Piece { rings: whole.clone(), top: base - up, ..Default::default() }, Piece { rings: [whole, turned_over(&picture.rings(by))].concat(), top: base, ..Default::default() }] } else { vec![Piece { rings: whole, top: base, ..Default::default() }] }
    })?;
    made.parts.push(Part { name: "Plate".into(), mesh, color: Some(ground), glow: None, drawn: None });
    let from = if level { base - up } else { base };
    for (n, (k, _)) in order.iter().enumerate() {
        go_on(a.job)?;
        let (f, z) = if heights { (shares.shape(|i| order[n..].iter().any(|o| o.0 == i)), from + n as f64 * up) } else { (shares.shape(|i| i == *k), from) };
        let mesh = body(z, |by| vec![Piece { rings: f.rings(by), top: z + up, ..Default::default() }])?;
        let color = colors.colors[*k];
        made.parts.push(Part { name: format!("Color {}", n + 1), mesh, color: Some(color), glow: None, drawn: None });
        if heights { made.changes.push((z, color)) }
    }
    made.solid = base + up * order.len() as f64 <= 4.0;
    if v.on("fine") { made.settings.push(("layer_height", plain(a.printer.nozzle * 0.3, 2))) }
    if !colors.back { made.notes.push(Say::new("The picture has no background of one color, so all of it is printed.")) }
    made.notes.push(if order.len() == 1 { Say::new("One color was found, and the plate.") } else { Say::new("%1% colors were found, and the plate.").with(order.len()) });
    Ok(made)
}
/// The upper end of the shape at this place from left to right, or where it is nearest to it.
fn top(f: &Field, x: f64) -> f64 {
    let c = ((x - f.at.x) / f.step).round().clamp(0.0, (f.w - 1) as f64) as i64;
    (0..f.w as i64).flat_map(|d| [c - d, c + d]).filter(|i| (0..f.w as i64).contains(i)).find_map(|i| (0..f.h).rev().find(|j| f.v[j * f.w + i as usize] > 0.0)).map_or(0.0, |j| f.at.y + j as f64 * f.step)
}
/// The middle of what is highest.
fn top_middle(f: &Field) -> f64 {
    let Some(j) = (0..f.h).rev().find(|j| f.v[j * f.w..(j + 1) * f.w].iter().any(|v| *v > 0.0)) else { return 0.0 };
    let l: Vec<usize> = (0..f.w).filter(|i| f.v[j * f.w + i] > 0.0).collect();
    f.at.x + (l[0] + l[l.len() - 1]) as f64 / 2.0 * f.step
}
