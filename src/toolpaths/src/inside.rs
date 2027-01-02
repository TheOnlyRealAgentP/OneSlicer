//! No tower: what is still in the nozzle after a change of filament goes to where nobody sees it.
//!
//! After every change the old color runs on for a while and then blends into the new one. This decides, layer by layer, which hidden lines
//! are printed right after which change, so that the blend is used up before a visible line begins, and says honestly what does not fit.

/// Hidden lines that are printed in one go: a piece of infill, the inside of a support.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Place {
    /// mm³
    pub volume: f64,
    /// after which changes of the layer it may be printed, one bit each
    pub may: u32,
    /// after these it could be printed too, but the color would shine through what hides it: only when nothing else is left
    pub poor: u32,
    /// how much thickness hides it, in mm: the thickest hidden is taken first
    pub hidden: f64,
}

pub const NOWHERE: u8 = u8::MAX;
/// More changes than this on one layer are not planned; the rest is left over.
pub const MOST: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// for each place the change it follows, or NOWHERE: printed as always
    pub after: Vec<u8>,
    /// mm³ of each change that found no room
    pub left: Vec<f64>,
    /// mm³ of each change that went to where it shines through
    pub shining: Vec<f64>,
}

/// `need`: mm³ that each change of the layer has to get rid of, in the order of the changes.
pub fn plan(need: &[f64], places: &[Place]) -> Plan {
    let mut out = plan_well(need, places);
    if out.left.iter().all(|l| *l <= 1e-9) || places.iter().all(|p| p.poor == 0) { return out }
    // once more with what is still free
    let free: Vec<usize> = (0..places.len()).filter(|&i| out.after[i] == NOWHERE && places[i].poor != 0).collect();
    let more = plan_well(&out.left, &free.iter().map(|&i| Place { may: places[i].poor, ..places[i] }).collect::<Vec<_>>());
    for (&i, k) in free.iter().zip(&more.after) {
        if *k != NOWHERE {
            out.after[i] = *k;
            out.shining[*k as usize] += places[i].volume;
        }
    }
    out.left = more.left;
    out
}

fn plan_well(need: &[f64], places: &[Place]) -> Plan {
    let n = need.len().min(MOST);
    let mut out = Plan { after: vec![NOWHERE; places.len()], left: need.iter().map(|v| if v.is_finite() { v.max(0.) } else { 0. }).collect(), shining: vec![0.; need.len()] };
    let good = |p: &Place| p.volume.is_finite() && p.volume > 0. && p.hidden.is_finite();
    let allowed = |p: &Place, k: usize| p.may >> k & 1 == 1;
    // Those that fit after few changes come first, for nobody else can use them; among them the best hidden, then the large ones.
    let mut order: Vec<usize> = (0..places.len()).filter(|&i| good(&places[i])).collect();
    let choices = |p: &Place| (0..n).filter(|&k| allowed(p, k)).count();
    order.sort_by(|&a, &b| {
        let (p, q) = (&places[a], &places[b]);
        choices(p).cmp(&choices(q)).then(q.hidden.total_cmp(&p.hidden)).then(q.volume.total_cmp(&p.volume)).then(a.cmp(&b))
    });
    for &i in &order {
        // to the change that is in need the most
        let k = (0..n).filter(|&k| allowed(&places[i], k) && out.left[k] > 0.).max_by(|&a, &b| out.left[a].total_cmp(&out.left[b]).then(b.cmp(&a)));
        if let Some(k) = k {
            out.after[i] = k as u8;
            out.left[k] -= places[i].volume;
        }
    }
    // Somebody may still go short while another has more than it needs, or could take a place that is free: pass places on along such chains.
    // `left` below zero is what a change has too much.
    for _ in 0..places.len().min(4096) {
        let Some(short) = (0..n).filter(|&k| out.left[k] > 1e-9).find_map(|k| chain(k, n, places, &out, &good)) else { break };
        for (i, to) in short {
            let from = out.after[i];
            if from != NOWHERE { out.left[from as usize] += places[i].volume; }
            out.after[i] = to as u8;
            out.left[to] -= places[i].volume;
        }
    }
    // what is not needed after all is printed as always
    for &i in order.iter().rev() {
        let k = out.after[i];
        if k != NOWHERE && out.left[k as usize] + places[i].volume <= 1e-9 {
            out.left[k as usize] += places[i].volume;
            out.after[i] = NOWHERE;
        }
    }
    for v in &mut out.left { *v = v.max(0.) }
    out
}

/// A chain of moves (place, to which change) that helps `k` and leaves nobody worse off than it needs: the first change takes a place from the
/// second, which takes one from the third, and so on until one has enough or takes a free place.
fn chain(k: usize, n: usize, places: &[Place], now: &Plan, good: &impl Fn(&Place) -> bool) -> Option<Vec<(usize, usize)>> {
    let mut from: Vec<Option<(usize, usize)>> = vec![None; n]; // reached by giving this place to that change
    let mut seen = vec![false; n];
    seen[k] = true;
    let mut open = std::collections::VecDeque::from([k]);
    let walk = |mut at: usize, last: (usize, usize), from: &[Option<(usize, usize)>]| {
        let mut moves = vec![last];
        while let Some((i, to)) = from[at] { moves.push((i, to)); at = to; }
        moves
    };
    while let Some(at) = open.pop_front() {
        for (i, p) in places.iter().enumerate() {
            if !good(p) || p.may >> at & 1 == 0 || now.after[i] == at as u8 { continue }
            let owner = now.after[i];
            if owner == NOWHERE { return Some(walk(at, (i, at), &from)) }
            let owner = owner as usize;
            // it can spare the place
            if now.left[owner] + p.volume <= 1e-9 { return Some(walk(at, (i, at), &from)) }
            // It would go short, but only pass it on if what comes back is not less: a chain of equal pieces. Smaller ones are left alone.
            if !seen[owner] && at == k {
                seen[owner] = true;
                from[owner] = Some((i, at));
                open.push_back(owner);
            }
        }
    }
    None
}

/// The density infill has to have on a layer so that everything fits: `area` in mm², `height` in mm, densities from 0 to 1. None: not even full.
pub fn density_for(need: f64, area: f64, height: f64, now: f64) -> Option<f64> {
    if !(need > 0.) { return Some(now) }
    let whole = area * height;
    if !(whole > 0.) || !whole.is_finite() { return None }
    // solid infill is no infill any more: up to 95 %
    let d = (need / whole).max(now);
    (d <= 0.95).then_some(d)
}

/// What has to be purged when these filaments follow each other in the best order: `table[from * n + to]` in mm³. The layer begins with the one
/// that is loaded already. Which one that is is not known yet, so this is for the worst of them: with two colors every other layer has the
/// expensive change.
pub fn least(table: &[f64], n: usize, filaments: &[usize]) -> f64 {
    let mut l: Vec<usize> = filaments.iter().copied().filter(|f| *f < n).collect();
    l.sort_unstable();
    l.dedup();
    let cost = |a: usize, b: usize| table.get(l[a] * n + l[b]).copied().filter(|v| v.is_finite()).unwrap_or(0.).max(0.);
    if l.len() < 2 { return 0. }
    if l.len() > 12 {
        // so many colors on one layer: always on to the cheapest next one
        let (mut left, mut now, mut sum) = ((1..l.len()).collect::<Vec<_>>(), 0, 0.);
        while let Some((i, _)) = left.iter().enumerate().min_by(|a, b| cost(now, *a.1).total_cmp(&cost(now, *b.1))) { let k = left.swap_remove(i); sum += cost(now, k); now = k; }
        return sum;
    }
    (0..l.len()).map(|first| from_first(first, l.len(), &cost)).fold(0., f64::max)
}
fn from_first(first: usize, n: usize, cost: &impl Fn(usize, usize) -> f64) -> f64 {
    // best[set][last]
    let mut best = vec![[f64::MAX; 12]; 1 << n];
    best[1 << first][first] = 0.;
    for set in 1usize..1 << n {
        for last in 0..n {
            let v = best[set][last];
            if v == f64::MAX { continue }
            for next in 0..n { if set >> next & 1 == 0 { let b = &mut best[set | 1 << next][next]; *b = b.min(v + cost(last, next)) } }
        }
    }
    best[(1 << n) - 1].iter().copied().fold(f64::MAX, f64::min)
}

/// How much of a color shines through walls: 0 not at all, about 5 is where one begins to see it beside a clean wall (the distance of two colors in
/// Lab). Guess: in light plastic a tenth of the light is left after about 4 mm, in dark after less than half a millimeter; it goes in and comes out
/// again, so it passes the wall twice.
pub fn shines_through(inside: [u8; 3], wall: [u8; 3], thickness: f64) -> f64 {
    let (a, b) = (lab(inside), lab(wall));
    let apart = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    let clear = 0.4 + 3.6 * (b[0] / 100.).clamp(0., 1.).powi(2);
    apart * (-2. * std::f64::consts::LN_10 * thickness.max(0.) / clear).exp()
}

fn lab(c: [u8; 3]) -> [f64; 3] {
    let l = c.map(|v| { let v = v as f64 / 255.; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } });
    let xyz = [(0.4124 * l[0] + 0.3576 * l[1] + 0.1805 * l[2]) / 0.95047, 0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2], (0.0193 * l[0] + 0.1192 * l[1] + 0.9505 * l[2]) / 1.08883];
    let f = xyz.map(|t| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16. / 116. });
    [116. * f[1] - 16., 500. * (f[0] - f[1]), 200. * (f[1] - f[2])]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(volume: f64, may: u32) -> Place { Place { volume, may, poor: 0, hidden: 1. } }
    fn used(p: &Plan, places: &[Place], k: usize) -> f64 { places.iter().zip(&p.after).filter(|x| *x.1 == k as u8).map(|x| x.0.volume).sum() }

    /// what no plan may ever do
    fn check(need: &[f64], places: &[Place]) -> Plan {
        let p = plan(need, places);
        assert_eq!((p.after.len(), p.left.len()), (places.len(), need.len()));
        for (i, k) in p.after.iter().enumerate() { if *k != NOWHERE { assert!((places[i].may | places[i].poor) >> *k & 1 == 1, "a place after a change where it must not be") } }
        for (k, n) in need.iter().enumerate() { assert!((p.left[k] - (n - used(&p, places, k)).max(0.)).abs() < 1e-6, "change {k}: {} left, {} used of {n}", p.left[k], used(&p, places, k)) }
        p
    }

    #[test]
    fn everything_fits() {
        let p = check(&[50., 30.], &[at(20., 3), at(40., 1), at(30., 2), at(10., 3)]);
        assert_eq!(p.left, [0., 0.]);
        // nothing to get rid of: everything is printed as always
        assert!(check(&[0., 0.], &[at(20., 3)]).after.iter().all(|k| *k == NOWHERE));
        // no more is taken than needed
        assert_eq!(check(&[10.], &[at(20., 1), at(20., 1), at(20., 1)]).after.iter().filter(|k| **k != NOWHERE).count(), 1);
    }

    #[test]
    fn what_does_not_fit_is_said() {
        let p = check(&[100., 40.], &[at(30., 1), at(25., 2)]);
        assert_eq!(p.left, [70., 15.]);
        assert_eq!(check(&[100.], &[]).left, [100.]);
        assert_eq!(check(&[5.; 40], &[at(5., u32::MAX); 40]).left.iter().filter(|l| **l > 0.).count(), 8);
    }

    #[test]
    fn the_best_hidden_first() {
        let l = [Place { hidden: 0.4, ..at(10., 1) }, Place { hidden: 1.3, ..at(10., 1) }, Place { hidden: 0.9, ..at(10., 1) }];
        assert_eq!(check(&[15.], &l).after, [NOWHERE, 0, 0]);
    }

    #[test]
    fn where_it_shines_through_only_in_need() {
        // black to white and white to black; the infill of the white part is poor for both
        let (black, white) = (at(30., 3), Place { may: 0, poor: 3, ..at(30., 0) });
        let p = check(&[30., 20.], &[white, black, black]);
        assert_eq!((&p.after[..], &p.shining[..]), (&[NOWHERE, 0, 1][..], &[0., 0.][..]));
        let p = check(&[30., 20.], &[white, black]);
        assert_eq!((p.left, p.shining), (vec![0., 0.], vec![0., 30.]));
    }

    #[test]
    fn a_place_moves_on_when_another_needs_it() {
        // the first change could take either, the second only the first one
        let p = check(&[30., 30.], &[at(30., 3), at(30., 1)]);
        assert_eq!(p.left, [0., 0.]);
        let p = check(&[30., 30., 30.], &[at(30., 0b011), at(30., 0b110), at(30., 0b001)]);
        assert_eq!(p.left, [0., 0., 0.]);
    }

    #[test]
    fn odd_numbers() {
        let p = check(&[10., 5.], &[at(f64::NAN, 3), at(-4., 3), at(0., 3), Place { hidden: f64::NAN, ..at(8., 3) }, at(20., 1)]);
        assert_eq!((p.left[0], p.left[1]), (0., 5.));
        assert_eq!(plan(&[f64::NAN, -3.], &[at(5., 3)]).left, [0., 0.]);
    }

    /// Small pieces, as the infill is cut into: nearly as good as the best there is, which for pieces that can be cut anywhere is a flow.
    #[test]
    fn close_to_the_best() {
        let mut seed = 3u64;
        let mut dice = |n: u64| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) % n };
        for _ in 0..300 {
            let n = 1 + dice(4) as usize;
            let need: Vec<f64> = (0..n).map(|_| dice(200) as f64).collect();
            let places: Vec<Place> = (0..dice(40)).map(|_| Place { volume: 2. + dice(12) as f64, may: 1 + dice((1 << n) - 1) as u32, poor: 0, hidden: 0.4 * (1 + dice(3)) as f64 }).collect();
            let p = check(&need, &places);
            // the most that any plan can place: over all sets of changes, what is needed outside of the set and what fits into it (max flow, min cut)
            let best = (0..1u32 << n).map(|s| (0..n).filter(|k| s >> k & 1 == 0).map(|k| need[k]).sum::<f64>() + places.iter().filter(|p| p.may & s != 0).map(|p| p.volume).sum::<f64>()).fold(f64::MAX, f64::min);
            let done: f64 = need.iter().zip(&p.left).map(|(n, l)| n - l).sum();
            assert!(done <= best + 1e-6 && done >= best - 14. * n as f64, "{done} of {best} for {need:?}");
        }
    }

    #[test]
    fn a_large_layer_is_quick() {
        let places: Vec<Place> = (0..20_000).map(|i| Place { volume: 0.5 + (i % 7) as f64, may: 1 + (i % 15) as u32, poor: 0, hidden: (i % 5) as f64 }).collect();
        let t = std::time::Instant::now();
        let p = check(&[30_000., 9_000., 20_000., 60_000.], &places);
        assert!(p.left.iter().sum::<f64>() < 60_000. && t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
    }

    #[test]
    fn denser_only_as_far_as_it_goes() {
        assert_eq!(density_for(0., 400., 0.2, 0.15), Some(0.15));
        assert_eq!(density_for(40., 400., 0.2, 0.15), Some(0.5));
        assert_eq!(density_for(4., 400., 0.2, 0.15), Some(0.15));
        assert_eq!((density_for(100., 400., 0.2, 0.15), density_for(1., 0., 0.2, 0.15), density_for(1., f64::NAN, 0.2, 0.15)), (None, None, None));
    }

    #[test]
    fn the_cheapest_order() {
        let t = [0., 100., 300., 500., 0., 200., 50., 400., 0.];
        assert_eq!((least(&t, 3, &[0, 1]), least(&t, 3, &[0, 1, 2]), least(&t, 3, &[1]), least(&t, 3, &[])), (500., 300., 0., 0.));   // beginning with 0: 100 + 200; with 1: 200 + 50; with 2: 50 + 100
        assert_eq!(least(&t, 3, &[0, 0, 1, 7]), 500.);
        let many: Vec<usize> = (0..20).collect();
        assert_eq!(least(&[10.; 400], 20, &many), 190.);
        assert_eq!(least(&[], 5, &[1, 2]), 0.);
    }

    #[test]
    fn dark_shines_through_light_walls_only() {
        let (black, white, red) = ([0, 0, 0], [255, 255, 255], [200, 20, 20]);
        let s = shines_through;
        assert!(s(black, white, 0.84) > 20. && s(black, white, 0.84) > s(black, white, 1.7) && s(white, black, 0.84) < 1.);
        assert!(s(red, white, 0.45) > s(red, white, 0.9) && s(white, white, 0.) < 1e-6 && s(black, white, -1.) == s(black, white, 0.));
    }
}
