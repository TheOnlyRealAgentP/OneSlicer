//! What can go wrong, as a code to turn into a text, and where.

use crate::geom::Vec3;
use std::fmt;

/// Position of a face in `Solid::faces`.
pub type FaceId = u32;
/// Position of an edge in `Solid::edges`.
pub type EdgeId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    /// The caller canceled the job.
    Canceled,
    /// The time limit of the job is over.
    TimeUp,
    /// More triangles or memory than the job allows, or a number out of range.
    TooLarge,
    /// The input makes no sense: not a number, negative sizes, an index out of range, an open outline.
    BadInput,
    /// The change does not fit into the part. `Place::number` says what would fit, if that is known.
    DoesNotFit,
    /// This engine cannot do that (yet).
    NotPossible,
    /// A mistake in this crate. The input is unharmed.
    Internal,
}

/// Where it went wrong. Everything can be empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub faces: Vec<FaceId>,
    pub edges: Vec<EdgeId>,
    pub point: Option<Vec3>,
    pub number: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    pub kind: ErrorKind,
    pub place: Place,
    /// For the log and for developers, in English. Not for the user.
    pub detail: String,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(kind: ErrorKind, detail: impl Into<String>) -> Error {
        Error { kind, place: Place::default(), detail: detail.into() }
    }
    pub fn bad(detail: impl Into<String>) -> Error {
        Error::new(ErrorKind::BadInput, detail)
    }
    pub fn internal(detail: impl Into<String>) -> Error {
        Error::new(ErrorKind::Internal, detail)
    }
    pub fn at_faces(mut self, faces: impl IntoIterator<Item = FaceId>) -> Error {
        self.place.faces.extend(faces);
        self
    }
    pub fn at(mut self, point: Vec3) -> Error {
        self.place.point = Some(point);
        self
    }
    pub fn number(mut self, n: f64) -> Error {
        self.place.number = Some(n);
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.detail)?;
        if let Some(p) = self.place.point {
            write!(f, " at ({}, {}, {})", p.x, p.y, p.z)?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}
