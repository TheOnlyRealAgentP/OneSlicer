//! "Makers": things made from a picture, a text or a few numbers, ready to print. The same for the app and the web page: a maker says what can be
//! chosen (`form`), and makes closed parts from it. Nothing here reads files, asks a network or writes a log; pictures and texts stay in memory.
//!
//! - `picture`: JPG, PNG and WebP, also broken and huge ones; `tone`: the part that is used, brightness, contrast
//! - `sheet`: a surface with a thickness for each place, flat or bent, closed all around: lithophanes and reliefs
//! - `field`: shapes given by a number at each place, their outlines and borders; `stack`: straight pieces on each other as one closed body
//! - `litho`, `press`, `logo`, `qr`, `grid`: the makers themselves; `sample`: pictures to try them with
//! - `plate`: a drawing with very many lines as one plate, for the import of SVG files
pub mod card;
pub mod field;
pub mod flat;
pub mod form;
pub mod grid;
pub mod jigsaw;
pub mod layers;
pub mod litho;
pub mod logo;
pub mod mesh;
pub mod picture;
pub mod plate;
pub mod press;
pub mod qr;
pub mod sample;
pub mod sheet;
pub mod stack;
pub mod tone;
pub mod vase;

use solidkit::Job;

/// A sentence with gaps: "%1% is no picture".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Say {
    pub msg: &'static str,
    pub args: Vec<String>,
}
impl Say {
    pub fn new(msg: &'static str) -> Say {
        Say { msg, args: Vec::new() }
    }
    pub fn with(mut self, arg: impl ToString) -> Say {
        self.args.push(arg.to_string());
        self
    }
    /// A length in mm. It stays a number until somebody reads it, in mm or in inches (the design tool's own sign for it, cadkit: `Text::with_length`).
    pub fn with_length(self, mm: f64) -> Say {
        self.with(format!("\u{1}{mm}"))
    }
}
impl From<solidkit::Error> for Say {
    fn from(e: solidkit::Error) -> Say {
        if e.kind == solidkit::ErrorKind::Canceled { Say::new(CANCELED) } else { Say::new("This can't be made with these sizes.") }
    }
}
pub const CANCELED: &str = "Canceled";
/// Said when something needs letters and nobody has given any.
pub const NO_LETTERS: &str = "The letters are not there.";
pub type Result<T> = std::result::Result<T, Say>;

/// One closed part. Parts of one object touch and do not overlap.
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub name: String,
    pub mesh: mesh::Mesh,
    /// for things that light shines through: how bright each corner of the mesh looks then, 0 to 1
    pub glow: Option<Vec<f32>>,
    /// the color it should have, where the thing has several
    pub color: Option<[u8; 3]>,
    /// how it is drawn, when who made it knows its true edges better than its triangles tell them (a design of the design tool does:
    /// the thin triangles of a thread on a smooth wall are no edges)
    pub drawn: Option<solidkit::Picture>,
}

/// What a maker made.
#[derive(Clone, Debug, Default)]
pub struct Made {
    pub parts: Vec<Part>,
    /// it is printed solid all through, so that its weight is known
    pub solid: bool,
    /// settings of the object, as the engine names them
    pub settings: Vec<(&'static str, String)>,
    /// where the color changes when one printer head prints all of it: height and color
    pub changes: Vec<(f64, [u8; 3])>,
    /// what there is to know about it
    pub notes: Vec<Say>,
}

/// Letters as outlines; who has the font gives them.
pub trait Letters {
    /// a line of text that begins at (0, 0) with capital letters of this height, and how wide it is; nothing when the font has none of them
    fn line(&self, text: &str, height: f64) -> Option<(Vec<solidkit::make::Path2>, f64)>;
}

/// What it is printed with, as far as a maker has to know it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Printer {
    pub nozzle: f64,
}
impl Default for Printer {
    fn default() -> Self {
        Printer { nozzle: 0.4 }
    }
}

/// What a maker is given.
pub struct Ask<'a> {
    pub values: &'a form::Values,
    pub picture: Option<&'a picture::Picture>,
    /// the part of the picture that is used: left, top, right, bottom in shares of it
    pub crop: [f64; 4],
    pub letters: Option<&'a dyn Letters>,
    pub printer: Printer,
    pub job: &'a Job,
}
/// One of the makers.
pub struct Maker {
    pub id: &'static str,
    pub name: &'static str,
    pub line: &'static str,
    /// more words it is found by
    pub words: &'static [&'static str],
    pub fields: &'static [form::Field],
    /// it begins with a picture; this is one to try it with
    pub sample: Option<fn() -> picture::Picture>,
    pub make: fn(&Ask) -> Result<Made>,
}
pub static ALL: [Maker; 10] = [
    Maker { id: "lithophane", name: "Lithophane", line: "A photo that appears when light shines through it", words: &["photo", "picture", "image", "lamp", "light", "frame", "gift"], fields: &litho::LITHO, sample: Some(sample::landscape), make: litho::lithophane },
    Maker { id: "relief", name: "Relief", line: "A picture you can feel: bright places stand out", words: &["photo", "picture", "image", "coin", "medal", "3d"], fields: &litho::RELIEF, sample: Some(sample::landscape), make: litho::relief },
    Maker { id: "logo", name: "Key tag or sign", line: "From a logo: each of its colors is a part of its own", words: &["logo", "picture", "image", "colors", "keychain", "key ring", "sign", "badge", "tag"], fields: &logo::LOGO, sample: Some(sample::badge), make: logo::logo },
    Maker { id: "stamp", name: "Stamp", line: "A drawing to print with ink or to press into clay", words: &["picture", "drawing", "ink", "clay", "wax", "seal", "logo"], fields: &press::STAMP, sample: Some(sample::cat), make: press::stamp },
    Maker { id: "cutter", name: "Cookie cutter", line: "The outline of a picture with a thin edge", words: &["picture", "drawing", "cookie", "biscuit", "dough", "clay", "baking", "christmas"], fields: &press::CUTTER, sample: Some(sample::cat), make: press::cutter },
    Maker { id: "qr", name: "QR code", line: "Wi-Fi, a web address or a contact to scan", words: &["wifi", "wi-fi", "network", "password", "link", "url", "vcard", "scan", "barcode", "tag", "key"], fields: &qr::QR, sample: None, make: qr::code },
    Maker { id: "gridfinity", name: "Bins and base plates", line: "Boxes on a grid for drawers. They work with Gridfinity", words: &["gridfinity", "bin", "box", "drawer", "organizer", "storage", "screws", "workshop", "grid", "magnets", "stack"], fields: &grid::FIELDS, sample: None, make: grid::grid },
    Maker { id: "vase", name: "Vase from a curve", line: "Draw the outline with a finger: a vase, pot or pen holder", words: &["vase", "pot", "planter", "curve", "draw", "flower", "pen holder", "decor", "spiral"], fields: &vase::VASE, sample: None, make: vase::vase },
    Maker { id: "jigsaw", name: "Jigsaw from a photo", line: "A puzzle with your picture on it, printed already put together", words: &["puzzle", "jigsaw", "photo", "picture", "image", "game", "gift", "kids"], fields: &jigsaw::JIGSAW, sample: Some(sample::landscape), make: jigsaw::jigsaw },
    Maker { id: "layers", name: "Picture in colored layers", line: "A picture in your filaments: print the test strip first", words: &["photo", "picture", "image", "color", "layers", "painting", "filament"], fields: &layers::LAYERS, sample: Some(sample::landscape), make: layers::layers },
];
pub fn maker(id: &str) -> Option<&'static Maker> {
    ALL.iter().find(|m| m.id == id)
}

/// Stops when somebody asked for something else meanwhile.
pub(crate) fn go_on(job: &Job) -> Result<()> {
    if job.is_canceled() { Err(Say::new(CANCELED)) } else { Ok(()) }
}
