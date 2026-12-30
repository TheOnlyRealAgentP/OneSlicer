//! The examples themselves: what each shows, its model, its steps. All texts and shapes are our own.

/// When a step is done. Every one is read from what the program shows, never from a tap on "Next" unless it only explains.
pub enum Done {
    /// only explains: goes on with "Next"
    Read,
    /// the plate has a result that is up to date
    Sliced,
    /// and it was made after this step began
    SlicedAgain,
    /// the part on the plate stands no taller than this, in mm
    LowerThan(f64),
    /// a process setting is at least this
    AtLeast(&'static str, f64),
    /// a process setting has this value
    Is(&'static str, &'static str),
    /// a print file left the program after this step began
    Saved,
}

pub struct Step {
    /// the control that is marked, empty for none
    pub target: &'static str,
    pub title: &'static str,
    pub text: &'static str,
    pub done: Done,
}

pub struct Example {
    pub id: &'static str,
    pub name: &'static str,
    pub line: &'static str,
    /// about how long it takes to go through
    pub minutes: u32,
    /// the process settings the example changes or asks to change: they are put back when it is left
    pub touches: &'static [&'static str],
    /// values it starts with, so that there is something to do
    pub setup: &'static [(&'static str, &'static str)],
    /// binary STL, made by the `objects` example of cadkit
    pub model: &'static [u8],
    pub steps: &'static [Step],
    pub learned: &'static str,
    pub next: &'static str,
}

macro_rules! step {
    ($target:expr, $done:expr, $title:expr, $text:expr) => {
        Step { target: $target, done: $done, title: $title, text: $text }
    };
}

pub const EXAMPLES: &[Example] = &[
    Example {
        id: "first_print",
        name: "First print",
        line: "A key tag, from the plate to the print file",
        minutes: 3,
        touches: &[],
        setup: &[],
        model: include_bytes!("../models/first_print.stl"),
        steps: &[
            step!("", Done::Read, "Your part is on the plate", "Drag to look around it. Two fingers move and zoom the view."),
            step!("slice", Done::Sliced, "Slice it", "Slicing turns the shape into the lines the printer lays down."),
            step!("preview", Done::Read, "Look at the result", "The preview shows each layer. The time and the grams of plastic are beside it."),
            step!("export", Done::Saved, "Save the print file", "Save it, or send it to your printer. Nothing starts by itself."),
        ],
        learned: "You know the way of every print: place, slice, check, save or send.",
        next: "supports",
    },
    Example {
        id: "supports",
        name: "Supports",
        line: "A wall shelf with a board that hangs in the air",
        minutes: 4,
        touches: &["enable_support", "support_type"],
        setup: &[("enable_support", "0")],
        model: include_bytes!("../models/supports.stl"),
        steps: &[
            step!("slice", Done::Sliced, "Slice it as it is", "The board has nothing under it. Look at what the slicer makes of that."),
            step!("preview", Done::Read, "Lines on nothing", "Move down to the layer where the board begins: its first lines would hang."),
            step!("supports", Done::Is("enable_support", "1"), "Turn supports on", "Supports are thin helpers printed under what hangs."),
            step!("slice", Done::SlicedAgain, "Slice again", "The preview now shows the supports in their own color."),
            step!("preview", Done::Read, "Break them off after the print", "Tree supports touch the part in few places. Normal supports hold wide flat undersides better."),
        ],
        learned: "Flat parts that hang need supports. Turning a part can often save them.",
        next: "strength",
    },
    Example {
        id: "strength",
        name: "Strong or fast",
        line: "A wall hook: direction on the plate and walls",
        minutes: 5,
        touches: &["wall_loops", "sparse_infill_density"],
        setup: &[("wall_loops", "2")],
        model: include_bytes!("../models/strength.stl"),
        steps: &[
            step!("slice", Done::Sliced, "Slice it standing", "Note the time and the grams. The layers lie across the hook, where it would break."),
            step!("tool:layflat", Done::LowerThan(16.0), "Lay it on its side", "Choose Lay flat. If it asks for a face, take a large side face. Then the lines run along the hook."),
            step!("strength", Done::AtLeast("wall_loops", 4.0), "Give it four walls", "Choose Strong, or set four walls. Walls carry most of the load, more than infill does."),
            step!("slice", Done::SlicedAgain, "Slice again", "Compare the time and the grams with the first result."),
            step!("preview", Done::Read, "Faster to print and harder to break", "The direction on the plate decides where a part is weak. It costs nothing to choose it well."),
        ],
        learned: "Lay a part so that the load runs along its layers, and add walls before infill.",
        next: "first_print",
    },
];
