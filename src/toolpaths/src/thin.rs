//! Thin tips of tree supports, as the supports of resin printers have them: a cone from the part down to the branch.

/// The radius of a branch `below` mm under the part. `tip` holds where it touches, `branch` from `length` on; from there it grows by `growth` per mm.
pub fn radius(below: f64, branch: f64, tip: f64, length: f64, growth: f64) -> f64 {
    let tip = tip.min(branch).max(0.);
    if !(below > 0.) { return tip }
    if below < length { return tip + (branch - tip) * below / length }
    branch + (below - length.max(0.)) * growth.max(0.)
}

#[cfg(test)]
mod tests {
    use super::radius;

    #[test]
    fn a_cone_and_then_the_branch() {
        let r = |z| radius(z, 2.5, 0.4, 3., 0.05);
        assert_eq!([r(-1.), r(0.), r(3.), r(23.)], [0.4, 0.4, 2.5, 3.5]);
        assert!((r(1.5) - 1.45).abs() < 1e-9);
        // never thinner further down, never a jump
        for i in 0..400 { let (a, b) = (r(i as f64 * 0.1), r((i + 1) as f64 * 0.1)); assert!(b >= a && b - a < 0.08) }
    }

    #[test]
    fn odd_numbers() {
        assert_eq!(radius(1., 0.5, 2., 3., 0.), 0.5);
        assert_eq!(radius(f64::NAN, 2., 0.4, 3., 0.), 0.4);
        assert_eq!(radius(1., 2., 0.4, 0., 0.1), 2.1);
    }
}
