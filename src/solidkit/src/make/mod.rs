//! Making solids: basic shapes, and shapes from an outline.

mod extrude;
mod hole;
pub(crate) mod region;
mod revolve;
pub(crate) mod shapes;

pub use extrude::{Extrude, extrude};
pub use hole::{Hole, hole};
pub use region::{FillRule, Path2, Region, Segment, SegmentKind};
pub use revolve::revolve;
pub use shapes::{ball, cone, cuboid, cylinder, ring, tube, wedge};

/// How finely curved surfaces are cut into triangles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detail {
    /// Largest distance between a triangle and the exact surface, in millimeters.
    pub height: f64,
    /// Largest turn from one triangle to the next, in degrees.
    pub angle: f64,
}

impl Detail {
    pub const FINE: Detail = Detail { height: 0.005, angle: 10.0 };
    pub const NORMAL: Detail = Detail { height: 0.01, angle: 12.0 };
    pub const DRAG: Detail = Detail { height: 0.05, angle: 20.0 };

    pub(crate) fn check(&self) -> crate::Result<()> {
        if self.height > 0.0 && self.height.is_finite() && self.angle > 0.0 && self.angle.is_finite() {
            Ok(())
        } else {
            Err(crate::Error::bad(format!("{self:?}")))
        }
    }
    /// Corners on a full circle.
    pub(crate) fn around(&self, radius: f64) -> usize {
        crate::curve::arc_steps(radius, std::f64::consts::TAU, self.height, self.angle).clamp(8, 4096).next_multiple_of(4)
    }
}

#[cfg(test)]
mod tests;
