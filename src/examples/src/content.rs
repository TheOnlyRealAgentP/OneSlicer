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
    /// a process setting is set, to none of these
    NoneOf(&'static str, &'static [&'static str]),
    /// a print file left the program after this step began
    Saved,
    /// the plate has a color change or a pause at a height
    Changed,
    /// a part on the plate has layers of varying height
    Varied,
    /// the plate holds at least this many parts
    Parts(u64),
    /// the design tool is open
    Designing,
    /// at least this many parts, and none reaches over the edge
    OnPlate(u64),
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
            step!("preview", Done::Read, "Look at the result", "The preview shows each layer, and tells the time and the grams of plastic."),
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
            step!("layers", Done::Read, "Lines on nothing", "Drag the layer ruler down to where the board begins, at about 25 mm: its first lines are laid over air."),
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
            step!("tool:layflat", Done::LowerThan(16.0), "Lay it on its side", "In Prepare, choose Lay flat. If it asks for a face, take a large side face. Then the lines run along the hook."),
            step!("strength", Done::AtLeast("wall_loops", 4.0), "Give it four walls", "Choose Strong, or set four walls. Walls carry most of the load, more than infill does."),
            step!("slice", Done::SlicedAgain, "Slice again", "Compare the time and the grams with the first result."),
            step!("preview", Done::Read, "Faster to print and harder to break", "The direction on the plate decides where a part is weak. It costs nothing to choose it well."),
        ],
        learned: "Lay a part so that the load runs along its layers, and add walls before infill.",
        next: "colors",
    },
    Example {
        id: "colors",
        name: "Two colors",
        line: "A name sign: change the color at a height",
        minutes: 5,
        touches: &[],
        setup: &[],
        model: include_bytes!("../../../resources/objects/name_sign/model.stl"),
        steps: &[
            step!("slice", Done::Sliced, "Slice the sign", "The flat back of the sign is printed first, the letters on top of it."),
            step!("layers", Done::Changed, "Change the color where the letters begin", "Drag the top handle of the layer ruler down until only the letters are left. Press and hold it, then choose Add pause or Change filament."),
            step!("", Done::Read, "The printer stops there", "The plate is sliced again with it. One filament is enough: swap it when the printer asks."),
            step!("preview", Done::Read, "Two colors with any printer", "With a filament changer you can also give whole parts their own color, or paint them."),
        ],
        learned: "A change at a height colors everything above it, on every printer.",
        next: "curves",
    },
    Example {
        id: "curves",
        name: "Smooth curves",
        line: "A dome: thinner layers where it is flat",
        minutes: 4,
        touches: &[],
        setup: &[],
        model: include_bytes!("../models/dome.stl"),
        steps: &[
            step!("slice", Done::Sliced, "Slice the dome", "Look at the top: thick layers make steps where the surface is nearly flat."),
            step!("tool:heights", Done::Varied, "Vary the layer height", "In Prepare, select the dome, open Variable layer height and choose Adaptive."),
            step!("slice", Done::SlicedAgain, "Slice again", "Thin layers on top, thick ones on the sides. Compare the time."),
        ],
        learned: "Variable layer height spends time only where it shows.",
        next: "vase",
    },
    Example {
        id: "vase",
        name: "Vase",
        line: "One wall that spirals up without a seam",
        minutes: 4,
        touches: &["spiral_mode", "wall_loops", "top_shell_layers", "sparse_infill_density", "enable_support", "detect_thin_wall", "enforce_support_layers", "overhang_reverse", "timelapse_type", "enable_wrapping_detection"],
        setup: &[("spiral_mode", "0")],
        model: include_bytes!("../models/vase.stl"),
        steps: &[
            step!("slice", Done::Sliced, "Slice it as a solid", "Note the time and the grams of this solid shape."),
            step!("mode", Done::Is("spiral_mode", "1"), "Turn on spiral vase", "Choose Pro at the top, search for spiral and switch Spiral vase on. Accept what it changes."),
            step!("slice", Done::SlicedAgain, "Slice again", "One wall and a bottom, drawn in one line from bottom to top."),
            step!("preview", Done::Read, "A vessel in a fraction of the time", "Vases and pots print this way. For water, use a material and a wall width that seal."),
        ],
        learned: "Spiral vase turns a solid shape into a thin vessel without a seam.",
        next: "large",
    },
    Example {
        id: "large",
        name: "Too large to print",
        line: "A long rail: cut it in two and lay the halves down",
        minutes: 5,
        touches: &[],
        setup: &[],
        model: include_bytes!("../models/rail.stl"),
        steps: &[
            step!("", Done::Read, "It does not fit", "Standing, the rail is taller than most printers can go. It can be printed in two halves."),
            step!("tool:cut", Done::Parts(2), "Cut it in the middle", "In Prepare, choose Cut and keep both halves. Connectors are pins that line the halves up."),
            step!("tool:orient", Done::LowerThan(30.0), "Lay the halves down", "Press Auto orient. Flat on the plate they print quickly and stand firm."),
            step!("", Done::OnPlate(2), "Put both on the plate", "The note says they reach over the edge: press Move it onto the plate. It arranges this plate only."),
            step!("slice", Done::Sliced, "Slice them", "Glue or push the halves together after printing."),
        ],
        learned: "Cut what is too large, with pins or a dovetail to line the halves up.",
        next: "fit",
    },
    Example {
        id: "fit",
        name: "Does it fit",
        line: "Pins in holes with different gaps",
        minutes: 3,
        touches: &[],
        setup: &[],
        model: include_bytes!("../../../resources/objects/clearance_test/model.stl"),
        steps: &[
            step!("slice", Done::Sliced, "Slice the test", "Each pin has its own gap to its hole. Print the test as it is: do not arrange it."),
            step!("preview", Done::Read, "Try the pins", "After printing, push out each pin. The smallest gap that moves freely is your printer's clearance."),
            step!("export", Done::Saved, "Save the print file", "Keep the number you find: use it for parts that must fit into each other."),
        ],
        learned: "Parts that fit need a gap. Yours is the one this test shows.",
        next: "first_layer",
    },
    Example {
        id: "first_layer",
        name: "First layer and plate",
        line: "A thin post: a brim holds it down",
        minutes: 4,
        touches: &["brim_type"],
        setup: &[("brim_type", "auto_brim")],
        model: include_bytes!("../models/post.stl"),
        steps: &[
            step!("material", Done::Read, "Choose your filament first", "Its preset brings the temperatures. To find a brand, open the material list and type the name."),
            step!("hold", Done::NoneOf("brim_type", &["auto_brim", "no_brim"]), "Hold it with a brim", "Under Hold on the plate choose Always, or pick a brim type in the settings."),
            step!("slice", Done::Sliced, "Slice it", "The brim is a flat rim that comes off after printing."),
            step!("", Done::Read, "Plate and temperature", "Choose the plate that is in your printer: each has its own temperature. Wipe it clean before printing."),
        ],
        learned: "A clean plate, the right temperature and, for thin parts, a brim.",
        next: "change",
    },
    Example {
        id: "change",
        name: "Change a model",
        line: "A shelf bracket, open in the design tool",
        minutes: 6,
        touches: &[],
        setup: &[],
        model: include_bytes!("../../../resources/objects/shelf_bracket/model.stl"),
        steps: &[
            step!("change:shelf_bracket", Done::Designing, "Open its design", "Open Examples and useful objects, in Models or in the menu, and press Change it on Shelf bracket."),
            step!("", Done::Read, "Its steps and sizes", "Change a size and the whole part follows. The lessons of the design tool go further: the cap at the top."),
        ],
        learned: "Every object on the shelf is a design you can change.",
        next: "first_print",
    },
];
