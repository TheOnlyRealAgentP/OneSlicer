//! The filament units there are: AMS, CFS, MMU3 and the others. One table for the app, the print station and the web page:
//! the crate `station` takes in this very file, because a page cannot take in all of this crate. So nothing here needs
//! anything else of it. The wiki page "Filament units" is made from the same table ([`markdown`]).
//!
//! Where it comes from: the source of OrcaSlicer (AMS), of Creality Print (CFS) and of Prusa's firmware 9.2, the makers'
//! pages for the numbers. No real unit was tried by us.

use std::fmt::Write;

/// Something a printer tells about its unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    Material,
    Color,
    Brand,
    /// how much is left on the spool
    Rest,
    Humidity,
    Drying,
}

/// How the printer learns which slot a filament comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// it is told when the print starts
    Start,
    /// it takes filament 1 of the file from slot 1, so the order is made before slicing
    File,
    /// it is chosen on the printer's own screen
    Screen,
}

/// Who switches on that a print goes on with another spool of the same material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refill {
    /// can be switched from here
    Here,
    /// only on the printer's own screen
    Screen,
    No,
}

/// Where the old color goes at a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purge {
    /// out of the printer, and a small tower beside the part
    Chute,
    /// all of it into a tower beside the part
    Tower,
    /// every filament has a nozzle of its own: only a little is wiped off
    Little,
}

/// What it looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// a closed box with the spools side by side
    Box,
    /// spools on open arms
    Arms,
    /// a box for one spool
    Single,
    /// several print heads
    Tools,
}

/// One sort of filament unit.
#[derive(Debug)]
pub struct Unit {
    pub id: &'static str,
    pub name: &'static str,
    pub maker: &'static str,
    /// how many slots it is sold with, the usual number first
    pub slots: &'static [u8],
    pub look: Look,
    pub order: Order,
    pub tells: &'static [Fact],
    pub refill: Refill,
    pub purge: Purge,
    /// what does not work from here, and why; empty: nothing to say
    pub note: &'static str,
}

use Fact::{Brand, Color, Drying, Humidity, Material, Rest};

const DRYING: &str = "Drying is started on the printer.";
const PRUSA: &str = "PrusaLink tells nothing about the slots and takes no choice of slots. The printer takes the order from the file: filament 1 from slot 1.";
const TOOLS: &str = "PrusaLink tells nothing about the tools and takes no choice of tools. The printer takes the order from the file: filament 1 from tool 1.";

pub const UNITS: &[Unit] = &[
    Unit {
        id: "ams",
        name: "AMS",
        maker: "Bambu Lab",
        slots: &[4],
        look: Look::Box,
        order: Order::Start,
        tells: &[Material, Color, Rest, Humidity],
        refill: Refill::Here,
        purge: Purge::Chute,
        note: "How much is left is only known for spools of Bambu Lab.",
    },
    Unit {
        id: "ams_lite",
        name: "AMS lite",
        maker: "Bambu Lab",
        slots: &[4],
        look: Look::Arms,
        order: Order::Start,
        tells: &[Material, Color, Rest],
        refill: Refill::Here,
        purge: Purge::Chute,
        note: "How much is left is only known for spools of Bambu Lab.",
    },
    Unit {
        id: "ams_2_pro",
        name: "AMS 2 Pro",
        maker: "Bambu Lab",
        slots: &[4],
        look: Look::Box,
        order: Order::Start,
        tells: &[Material, Color, Rest, Humidity, Drying],
        refill: Refill::Here,
        purge: Purge::Chute,
        note: DRYING,
    },
    Unit {
        id: "ams_ht",
        name: "AMS HT",
        maker: "Bambu Lab",
        slots: &[1],
        look: Look::Single,
        order: Order::Start,
        tells: &[Material, Color, Rest, Humidity, Drying],
        refill: Refill::Here,
        purge: Purge::Chute,
        note: DRYING,
    },
    Unit {
        id: "cfs",
        name: "CFS",
        maker: "Creality",
        slots: &[4],
        look: Look::Box,
        order: Order::Start,
        tells: &[Material, Color, Brand, Rest, Humidity],
        refill: Refill::Here,
        purge: Purge::Chute,
        note: "How much is left is only known for spools of Creality.",
    },
    Unit {
        id: "cfs_2",
        name: "CFS 2",
        maker: "Creality",
        slots: &[4],
        look: Look::Box,
        order: Order::Start,
        tells: &[Material, Color, Brand, Rest, Humidity, Drying],
        refill: Refill::Here,
        purge: Purge::Chute,
        note: DRYING,
    },
    Unit {
        id: "cfs_c",
        name: "CFS-C",
        maker: "Creality",
        slots: &[4],
        look: Look::Box,
        order: Order::Start,
        tells: &[Material, Color, Brand, Rest, Humidity],
        refill: Refill::Here,
        purge: Purge::Chute,
        note: "How much is left is only known for spools of Creality.",
    },
    Unit {
        id: "cfs_lite",
        name: "CFS Lite",
        maker: "Creality",
        slots: &[4],
        look: Look::Arms,
        order: Order::Start,
        tells: &[Material, Color, Brand, Rest],
        refill: Refill::Here,
        purge: Purge::Chute,
        note: "",
    },
    Unit {
        id: "cfs_nano",
        name: "CFS Nano",
        maker: "Creality",
        slots: &[4],
        look: Look::Arms,
        order: Order::Start,
        tells: &[Material, Color, Brand],
        refill: Refill::Here,
        purge: Purge::Chute,
        note: "",
    },
    Unit {
        id: "mmu3",
        name: "MMU3",
        maker: "Prusa",
        slots: &[5],
        look: Look::Arms,
        order: Order::File,
        tells: &[],
        refill: Refill::Screen,
        purge: Purge::Tower,
        note: PRUSA,
    },
    Unit {
        id: "indx",
        name: "INDX",
        maker: "Prusa",
        slots: &[4, 8],
        look: Look::Tools,
        order: Order::File,
        tells: &[],
        refill: Refill::Screen,
        purge: Purge::Little,
        note: TOOLS,
    },
    Unit {
        id: "xl",
        name: "XL with several tools",
        maker: "Prusa",
        slots: &[5, 2],
        look: Look::Tools,
        order: Order::File,
        tells: &[],
        refill: Refill::Screen,
        purge: Purge::Little,
        note: TOOLS,
    },
    Unit {
        id: "qidi_box",
        name: "QIDI Box",
        maker: "QIDI",
        slots: &[4],
        look: Look::Box,
        order: Order::Start,
        tells: &[Material, Color, Brand],
        refill: Refill::Screen,
        purge: Purge::Chute,
        note: DRYING,
    },
    Unit {
        id: "u1",
        name: "Snapmaker U1 tools",
        maker: "Snapmaker",
        slots: &[4],
        look: Look::Tools,
        order: Order::Screen,
        tells: &[Material, Color, Brand],
        refill: Refill::Screen,
        purge: Purge::Little,
        note: "The tools can be read, but not chosen from here.",
    },
    Unit {
        id: "ace",
        name: "ACE Pro",
        maker: "Anycubic",
        slots: &[4],
        look: Look::Box,
        order: Order::Screen,
        tells: &[],
        refill: Refill::Screen,
        purge: Purge::Chute,
        note: "Anycubic does not describe a way for other programs, so the slots are chosen on the printer.",
    },
    Unit {
        id: "canvas",
        name: "Canvas",
        maker: "Elegoo",
        slots: &[4],
        look: Look::Arms,
        order: Order::Screen,
        tells: &[],
        refill: Refill::Screen,
        purge: Purge::Chute,
        note: "There is no connection to these printers yet, so the slots are chosen on the printer.",
    },
    Unit {
        id: "ifs",
        name: "IFS",
        maker: "Flashforge",
        slots: &[4],
        look: Look::Arms,
        order: Order::Screen,
        tells: &[],
        refill: Refill::Screen,
        purge: Purge::Chute,
        note: "There is no connection to these printers yet, so the slots are chosen on the printer.",
    },
    Unit {
        id: "happy_hare",
        name: "Unit with Happy Hare",
        maker: "Klipper",
        slots: &[4, 6, 8, 9, 12],
        look: Look::Arms,
        order: Order::Start,
        tells: &[Material, Color],
        refill: Refill::Screen,
        purge: Purge::Tower,
        note: "Refilling from another spool (EndlessSpool) is set up in Happy Hare.",
    },
    Unit {
        id: "afc",
        name: "Unit with AFC (Box Turtle)",
        maker: "Klipper",
        slots: &[4, 8, 12],
        look: Look::Arms,
        order: Order::File,
        tells: &[Material, Color],
        refill: Refill::Screen,
        purge: Purge::Tower,
        note: "The printer takes the order from the file or from its own map of lanes. This program does not change that map.",
    },
    Unit {
        id: "other",
        name: "Another unit",
        maker: "",
        slots: &[4, 2, 3, 5, 6, 8, 12, 16],
        look: Look::Arms,
        order: Order::File,
        tells: &[],
        refill: Refill::Screen,
        purge: Purge::Tower,
        note: "Filament 1 of the file comes from slot 1. The change of filament is done by the G-code of the printer's settings.",
    },
];

pub fn unit(id: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|u| u.id == id)
}

/// Units that share a number of places at a printer: `(&["ams", "ams_2_pro"], 4)` is four of both together.
pub type Places = (&'static [&'static str], u8);

/// What can be connected to a printer. `ways`: only one of them at a time, inside of one they can be mixed.
struct Home {
    /// as the presets call the printer (`printer_model`)
    printers: &'static [&'static str],
    ways: &'static [&'static [Places]],
    /// the unit is part of the printer
    built_in: bool,
}

const fn home(printers: &'static [&'static str], ways: &'static [&'static [Places]]) -> Home {
    Home { printers, ways, built_in: false }
}

const HOMES: &[Home] = &[
    home(&["Bambu Lab A1 mini"], &[&[(&["ams_lite"], 1)]]),
    home(&["Bambu Lab A1"], &[&[(&["ams_lite"], 1)], &[(&["ams", "ams_2_pro", "ams_ht"], 4)]]),
    home(&["Bambu Lab A2L"], &[&[(&["ams_lite"], 1), (&["ams", "ams_2_pro", "ams_ht"], 4)]]),
    home(
        &["Bambu Lab P1P", "Bambu Lab P1S", "Bambu Lab X1", "Bambu Lab X1 Carbon", "Bambu Lab X1E"],
        &[&[(&["ams", "ams_2_pro", "ams_ht"], 4)]],
    ),
    home(&["Bambu Lab P2S"], &[&[(&["ams_2_pro", "ams"], 4), (&["ams_ht"], 4)]]),
    home(
        &["Bambu Lab H2S", "Bambu Lab H2D", "Bambu Lab H2D Pro", "Bambu Lab H2C", "Bambu Lab X2D"],
        &[&[(&["ams_2_pro", "ams"], 4), (&["ams_ht"], 8)]],
    ),
    home(&["Creality K2 Plus", "Creality K2 Pro", "Creality K2", "Creality K2 SE"], &[&[(&["cfs", "cfs_2"], 4)]]),
    home(&["Creality Hi"], &[&[(&["cfs"], 4)]]),
    home(&["Creality K1", "Creality K1C", "Creality K1 Max", "Creality K1 SE"], &[&[(&["cfs_c"], 1)]]),
    home(&["Creality SPARKX i7"], &[&[(&["cfs_lite"], 1)]]),
    home(&["Creality Ender-3 V3", "Creality Ender-3 V3 Plus", "Creality Ender-3 V4"], &[&[(&["cfs_nano"], 1)]]),
    home(&["Prusa MK3.5", "Prusa MK4", "Prusa MK4S", "Prusa MK4S HF"], &[&[(&["mmu3"], 1)]]),
    home(&["Prusa CORE One", "Prusa CORE One HF"], &[&[(&["indx"], 1)], &[(&["mmu3"], 1)]]),
    home(&["Prusa XL"], &[&[(&["xl"], 1)]]),
    home(&["Qidi Q2", "Qidi Q2C", "Qidi X-Plus 4", "Qidi X-Plus 5", "Qidi X-Max 4", "Qidi X-Smart 5"], &[&[(&["qidi_box"], 4)]]),
    Home { printers: &["Snapmaker U1"], ways: &[&[(&["u1"], 1)]], built_in: true },
    home(
        &[
            "Anycubic Kobra 3",
            "Anycubic Kobra 3 V2",
            "Anycubic Kobra 3 Max",
            "Anycubic Kobra 3 Max V2",
            "Anycubic Kobra S1",
            "Anycubic Kobra S1 Max",
        ],
        &[&[(&["ace"], 2)]],
    ),
    home(&["Elegoo Centauri 2", "Elegoo Centauri Carbon 2"], &[&[(&["canvas"], 1)]]),
    Home { printers: &["Flashforge AD5X"], ways: &[&[(&["ifs"], 1)]], built_in: true },
];

/// For printers that are not in the list: self-built ones and those of smaller makers.
const ANY: Home = home(&[], &[&[(&["happy_hare"], 1)], &[(&["afc"], 1)], &[(&["other"], 1)]]);

/// A printer whose presets are others once it has the unit: plain model, unit, slots, model with the unit.
const PRESETS: &[(&str, &str, u8, &str)] = &[
    ("Creality K1", "cfs_c", 4, "Creality K1_CFS-C"),
    ("Creality K1C", "cfs_c", 4, "Creality K1C_CFS-C"),
    ("Creality K1 Max", "cfs_c", 4, "Creality K1 Max_CFS-C"),
    ("Creality K1 SE", "cfs_c", 4, "Creality K1 SE_CFS-C"),
    ("Prusa MK4", "mmu3", 5, "Prusa MK4 MMU3"),
    ("Prusa MK4S", "mmu3", 5, "Prusa MK4S MMU3"),
    ("Prusa MK4S HF", "mmu3", 5, "Prusa MK4S MMU3 HF"),
    ("Prusa CORE One", "mmu3", 5, "Prusa CORE One MMU3"),
    ("Prusa CORE One", "indx", 4, "Prusa CORE One INDX 4T"),
    ("Prusa CORE One", "indx", 8, "Prusa CORE One INDX 8T"),
    ("Prusa CORE One HF", "indx", 4, "Prusa CORE One INDX 4T"),
    ("Prusa CORE One HF", "indx", 8, "Prusa CORE One INDX 8T"),
    ("Prusa XL", "xl", 5, "Prusa XL 5T"),
    ("Prusa XL", "xl", 2, "Prusa XL 5T"),
];

/// Units of printers whose presets say nothing about them, so they cannot be chosen: `(printer, unit)`.
fn without_preset(printer: &str, unit: &str) -> bool {
    // OrcaSlicer has no preset for these, and with the G-code of the plain printer a change of filament is a pause
    matches!(
        (printer, unit),
        ("Prusa MK3.5" | "Prusa CORE One HF", "mmu3") | ("Creality Ender-3 V3" | "Creality Ender-3 V3 Plus", "cfs_nano")
    )
}

/// The printer without its unit: `Prusa MK4S MMU3` is the MK4S.
pub fn plain(model: &str) -> &str {
    if model == "Prusa MK4 MMU3 HF" {
        return "Prusa MK4";
    }
    PRESETS.iter().find(|p| p.3 == model).map_or(model, |p| p.0)
}

/// True when these presets are for the printer that calls itself `told`: "Creality K1C_CFS-C" is a "K1C". An INDX printer calls
/// itself "CORE One INDX", and print files for it are not for a plain CORE One.
pub fn is_model(preset: &str, told: &str) -> bool {
    let short = |m: &str| {
        let m = [" 4T", " 5T", " 8T", " HF"].iter().find_map(|end| m.strip_suffix(end)).unwrap_or(m);
        format!(" {}", m.split("_CFS").next().unwrap_or(m).trim().to_lowercase())
    };
    let told = format!(" {}", told.trim().to_lowercase());
    // these printers only say who made them
    if told == " qidi" {
        return preset.starts_with("Qidi ");
    }
    short(preset).ends_with(&told) || !preset.contains(" INDX") && short(plain(preset)).ends_with(&told)
}

/// The model whose presets belong to this printer with these units; the printer itself when nothing changes.
pub fn preset(model: &str, with: &[Has]) -> &'static str {
    let plain = plain(model);
    let named = |m: &str| HOMES.iter().flat_map(|h| h.printers).find(|p| **p == m).copied().unwrap_or("");
    let [one] = with else { return named(plain) };
    // chosen again without a change: the same model stays, also "Prusa MK4 MMU3 HF"
    if model == "Prusa MK4 MMU3 HF" && one.unit.id == "mmu3" {
        return "Prusa MK4 MMU3 HF";
    }
    PRESETS.iter().find(|p| p.0 == plain && p.1 == one.unit.id && p.2 == one.slots).map_or(named(plain), |p| p.3)
}

/// Units of one sort at a printer: how many, and with how many slots each.
#[derive(Clone, Copy, Debug)]
pub struct Has {
    pub unit: &'static Unit,
    pub count: u8,
    pub slots: u8,
}

impl PartialEq for Has {
    fn eq(&self, other: &Self) -> bool {
        (self.unit.id, self.count, self.slots) == (other.unit.id, other.count, other.slots)
    }
}

/// What a printer we do not know needs in its settings for a unit with one nozzle: `(preset, key, value)`. The presets of
/// known printers have it already, each as its maker wants it.
pub fn settings(model: &str, with: &[Has]) -> &'static [(&'static str, &'static str, &'static str)] {
    if known(model) || with.is_empty() {
        return &[];
    }
    &[("printer", "single_extruder_multi_material", "1"), ("printer", "purge_in_prime_tower", "1"), ("print", "enable_prime_tower", "1")]
}

/// The slots of all units together.
pub fn slots(with: &[Has]) -> usize {
    with.iter().map(|h| usize::from(h.count) * usize::from(h.slots)).sum()
}

/// `ams_2_pro*2+ams_ht*1`, `indx:8*1`; `none` for nothing. This is what is kept.
pub fn write(with: &[Has]) -> String {
    if with.is_empty() {
        return "none".into();
    }
    let one = |h: &Has| {
        let size = if h.slots == h.unit.slots[0] { String::new() } else { format!(":{}", h.slots) };
        format!("{}{size}*{}", h.unit.id, h.count)
    };
    with.iter().map(one).collect::<Vec<_>>().join("+")
}

/// Reads what [`write`] wrote; `None` for anything else, also for units nobody can have.
pub fn read(text: &str) -> Option<Vec<Has>> {
    if text == "none" {
        return Some(Vec::new());
    }
    let mut out: Vec<Has> = Vec::new();
    for one in text.split('+') {
        let (name, count) = one.split_once('*')?;
        let (id, size) = name.split_once(':').map_or((name, None), |(i, s)| (i, Some(s)));
        let unit = unit(id)?;
        let size = match size {
            None => unit.slots[0],
            Some(s) => s.parse().ok().filter(|s| unit.slots.contains(s))?,
        };
        let count = count.parse::<u8>().ok().filter(|c| (1..=8).contains(c))?;
        if out.iter().any(|h| h.unit.id == id) {
            return None;
        }
        out.push(Has { unit, count, slots: size });
    }
    (!out.is_empty()).then_some(out)
}

/// What a printer can have, for the choice in pictures.
#[derive(Debug)]
pub struct Offer {
    pub unit: &'static Unit,
    /// the most of this sort, counting those it shares its places with
    pub most: u8,
    /// the unit belongs to the printer, nothing is chosen
    pub built_in: bool,
}

fn home_of(model: &str) -> &'static Home {
    let plain = plain(model);
    HOMES.iter().find(|h| h.printers.contains(&plain)).unwrap_or(&ANY)
}

/// True for printers we know, whose units are known too.
pub fn known(model: &str) -> bool {
    !home_of(model).printers.is_empty()
}

pub fn offers(model: &str) -> Vec<Offer> {
    let home = home_of(model);
    let mut out: Vec<Offer> = Vec::new();
    for (ids, most) in home.ways.iter().copied().flatten() {
        for unit in ids.iter().filter(|id| !without_preset(plain(model), id)).filter_map(|id| unit(id)) {
            out.push(Offer { unit, most: *most, built_in: home.built_in });
        }
    }
    out
}

/// The units that can be connected together with this one.
pub fn goes_with(model: &str, id: &str) -> Vec<&'static str> {
    let way = home_of(model).ways.iter().find(|w| w.iter().any(|p| p.0.contains(&id)));
    way.into_iter().copied().flatten().flat_map(|p| p.0).copied().filter(|other| *other != id).collect()
}

/// What the presets and the printer itself already say: `Prusa MK4S MMU3` has one MMU3, an AD5X its IFS.
pub fn built_in(model: &str) -> Option<Vec<Has>> {
    let of = |id: &str, slots: u8| unit(id).map(|unit| vec![Has { unit, count: 1, slots }]);
    if model == "Prusa MK4 MMU3 HF" {
        return of("mmu3", 5);
    }
    if let Some(p) = PRESETS.iter().find(|p| p.3 == model) {
        return of(p.1, p.2);
    }
    let home = home_of(model);
    let id = home.built_in.then(|| home.ways[0][0].0[0])?;
    of(id, unit(id)?.slots[0])
}

/// Why these units cannot be together at this printer; `None` when they can.
pub fn trouble(model: &str, with: &[Has]) -> Option<String> {
    let home = home_of(model);
    if with.is_empty() {
        return None;
    }
    let printer = short(plain(model));
    let places = || home.ways.iter().copied().flatten();
    for h in with {
        if !places().any(|p| p.0.contains(&h.unit.id)) || without_preset(plain(model), h.unit.id) {
            return Some(format!("{} does not fit the {printer}.", h.unit.name));
        }
    }
    let way = home.ways.iter().find(|w| with.iter().all(|h| w.iter().any(|p| p.0.contains(&h.unit.id))));
    let Some(way) = way else {
        let names: Vec<_> = with.iter().map(|h| h.unit.name).collect();
        return Some(format!("{} cannot be used together on the {printer}.", names.join(" and ")));
    };
    for (ids, most) in *way {
        let here: u32 = with.iter().filter(|h| ids.contains(&h.unit.id)).map(|h| u32::from(h.count)).sum();
        if here > u32::from(*most) {
            let names: Vec<_> = ids.iter().filter_map(|id| unit(id)).map(|u| u.name).collect();
            return Some(match names.as_slice() {
                [one] if *most == 1 => format!("The {printer} takes one {one}."),
                [one] => format!("The {printer} takes up to {most} {one}."),
                _ => format!("The {printer} takes up to {most} units of {} together.", names.join(", ")),
            });
        }
    }
    None
}

/// `Creality K2 Plus` is the "K2 Plus" in a sentence.
pub fn short(model: &str) -> &str {
    ["Bambu Lab ", "Creality ", "Prusa ", "Anycubic ", "Elegoo ", "Flashforge "].iter().find_map(|m| model.strip_prefix(m)).unwrap_or(model)
}

/// "1 CFS", "2 AMS and 1 AMS HT"
pub fn say(with: &[Has]) -> String {
    let one = |h: &Has| match (h.unit.look, h.count) {
        (Look::Tools, _) => format!("{} tools", h.slots),
        // "a unit with Happy Hare"
        (_, 1) if h.unit.name.starts_with("Unit ") => format!("a u{}", &h.unit.name[1..]),
        (_, 1) if h.unit.id == "other" => "a filament unit".into(),
        (_, n) => format!("{n} {}", h.unit.name),
    };
    let mut list: Vec<_> = with.iter().map(one).collect();
    match list.pop() {
        None => "no filament unit".into(),
        Some(last) if list.is_empty() => last,
        Some(last) => format!("{} and {last}", list.join(", ")),
    }
}

/// The question for a printer that has told what it has: "Your K2 Plus has 1 CFS with 4 spools. Use them?"
pub fn question(printer: &str, with: &[Has], spools: usize) -> String {
    let what = say(with);
    let hang = match spools {
        0 => format!("Your {printer} has {what}, with no spool in it."),
        1 => format!("Your {printer} has {what} with 1 spool."),
        n => format!("Your {printer} has {what} with {n} spools."),
    };
    match spools {
        0 => hang,
        1 => format!("{hang} Use it?"),
        _ => format!("{hang} Use them?"),
    }
}

/// In one line, why the slots are chosen here or there.
pub fn why(order: Order, look: Look) -> &'static str {
    match (order, look) {
        (Order::Start, _) => "The printer is told the slots when the print starts.",
        (Order::File, Look::Tools) => "Your printer takes the order from the file: filament 1 is printed with tool 1.",
        (Order::File, _) => "Your printer takes the order from the file: filament 1 comes from slot 1.",
        (Order::Screen, _) => "The slots are chosen on the printer's screen.",
    }
}

/// How a slot or tool is called when only the number is known.
pub fn slot_name(with: &[Has], number: usize) -> String {
    match with {
        [Has { unit: Unit { look: Look::Tools, .. }, .. }] => format!("Tool {}", number + 1),
        _ => format!("Slot {}", number + 1),
    }
}

/// The names of the slots by hand, in their order, as the printers call them: `A1` to `D4` with a Bambu Lab, `1A` to `4D`
/// with a CFS or a QIDI Box, `Gate 0` with Happy Hare, else numbers. `HT-A` is an AMS HT.
pub fn labels(with: &[Has]) -> Vec<String> {
    let letter = |i: u8| char::from(b'A' + i % 26);
    let mut out = Vec::new();
    let (mut boxes, mut singles) = (0u8, 0u8);
    for h in with {
        for _ in 0..h.count {
            match h.unit.maker {
                "Bambu Lab" if h.slots == 1 => {
                    out.push(format!("HT-{}", letter(singles)));
                    singles += 1;
                }
                "Bambu Lab" => {
                    out.extend((1..=h.slots).map(|s| format!("{}{s}", letter(boxes))));
                    boxes += 1;
                }
                "Creality" | "QIDI" => {
                    boxes += 1;
                    out.extend((0..h.slots).map(|s| format!("{boxes}{}", letter(s))));
                }
                _ if h.unit.id == "happy_hare" => out.extend((0..h.slots).map(|s| format!("Gate {s}"))),
                _ => out.extend((0..h.slots).map(|s| (out.len() + usize::from(s) + 1).to_string()).collect::<Vec<_>>()),
            }
        }
    }
    out
}

/// The table for people, as the wiki shows it.
pub fn markdown() -> String {
    let mut out = String::from(
        "| Unit | Slots | Printers | The printer tells us | Which slot is used | Refill from the same material |\n|---|---|---|---|---|---|\n",
    );
    for u in UNITS {
        let sizes: Vec<_> = {
            let mut s = u.slots.to_vec();
            s.sort_unstable();
            s.iter().map(u8::to_string).collect()
        };
        let mut homes = Vec::new();
        for h in HOMES {
            for (ids, most) in h.ways.iter().copied().flatten().filter(|p| p.0.contains(&u.id)) {
                let who: Vec<_> = h.printers.iter().filter(|p| !without_preset(p, u.id)).map(|p| short(p)).collect();
                let more = match (most, ids.len()) {
                    (1, _) => String::new(),
                    (n, 1) => format!(" (up to {n})"),
                    (n, _) => format!(" (up to {n}, mixed)"),
                };
                homes.push(format!("{}{more}", who.join(", ")));
            }
        }
        if homes.is_empty() {
            homes.push(if u.id == "other" { "any other printer".into() } else { "printers with Klipper".into() });
        }
        let word = |f: &Fact| match f {
            Fact::Material => "material",
            Fact::Color => "color",
            Fact::Brand => "brand",
            Fact::Rest => "how much is left",
            Fact::Humidity => "humidity",
            Fact::Drying => "drying",
        };
        let tells = if u.tells.is_empty() { "nothing".into() } else { u.tells.iter().map(word).collect::<Vec<_>>().join(", ") };
        let order = match u.order {
            Order::Start => "chosen here before printing",
            Order::File => "the order of the filaments in the file",
            Order::Screen => "chosen on the printer",
        };
        let refill = match u.refill {
            Refill::Here => "switched here or on the printer",
            Refill::Screen => "set on the printer",
            Refill::No => "no",
        };
        let _ = writeln!(out, "| {} | {} | {} | {tells} | {order} | {refill} |", u.name, sizes.join(" or "), homes.join("; "));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(text: &str) -> Vec<Has> {
        read(text).unwrap_or_else(|| panic!("{text}"))
    }

    #[test]
    fn the_table_is_whole() {
        for (i, u) in UNITS.iter().enumerate() {
            assert!(UNITS[..i].iter().all(|o| o.id != u.id && o.name != u.name), "{} twice", u.id);
            assert!(!u.slots.is_empty() && u.slots.iter().all(|s| (1..=16).contains(s)), "{}", u.id);
            assert!(u.note.is_empty() || u.note.ends_with('.'), "{}", u.id);
            assert!(u.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'));
            let homes = HOMES.iter().chain([&ANY]).flat_map(|h| h.ways.iter().copied().flatten());
            assert!(homes.flat_map(|p| p.0).any(|id| *id == u.id), "{} is at no printer", u.id);
        }
        let mut seen = Vec::new();
        for h in HOMES {
            for p in h.printers {
                assert!(!seen.contains(p), "{p} twice");
                seen.push(p);
            }
            for (ids, most) in h.ways.iter().copied().flatten() {
                assert!(*most > 0 && ids.iter().all(|id| unit(id).is_some()));
            }
        }
        for (plain, id, size, with) in PRESETS {
            assert!(seen.contains(plain) && unit(id).is_some_and(|u| u.slots.contains(size)) && !seen.contains(with), "{with}");
            assert!(offers(plain).iter().any(|o| o.unit.id == *id), "{plain} is not offered {id}");
        }
    }

    #[test]
    fn what_a_printer_can_have() {
        let names = |model: &str| offers(model).iter().map(|o| format!("{} {}", o.unit.name, o.most)).collect::<Vec<_>>();
        assert_eq!(names("Bambu Lab A1"), ["AMS lite 1", "AMS 4", "AMS 2 Pro 4", "AMS HT 4"]);
        assert_eq!(names("Bambu Lab A1 mini"), ["AMS lite 1"]);
        assert_eq!(names("Creality K2 Plus"), ["CFS 4", "CFS 2 4"]);
        assert_eq!(names("Creality K1C"), ["CFS-C 1"]);
        assert_eq!(names("Creality K1C_CFS-C"), ["CFS-C 1"], "also when it already has one");
        assert_eq!(names("Prusa CORE One"), ["INDX 1", "MMU3 1"]);
        assert_eq!(names("Prusa CORE One INDX 8T"), ["INDX 1", "MMU3 1"]);
        assert!(names("Prusa MK3.5").is_empty() && names("Creality Ender-3 V3").is_empty(), "no preset, so it is not offered");
        assert_eq!(
            (
                settings("Voron 2.4 350", &has("afc*1")).len(),
                settings("Voron 2.4 350", &[]).len(),
                settings("Creality Hi", &has("cfs*1")).len()
            ),
            (3, 0, 0)
        );
        assert_eq!(names("Voron 2.4 350"), ["Unit with Happy Hare 1", "Unit with AFC (Box Turtle) 1", "Another unit 1"]);
        assert_eq!(names(""), names("Voron 2.4 350"));
        assert_eq!(goes_with("Bambu Lab A1", "ams"), ["ams_2_pro", "ams_ht"]);
        assert_eq!(
            (
                goes_with("Bambu Lab A1", "ams_lite").len(),
                goes_with("Bambu Lab A2L", "ams_lite").len(),
                goes_with("Creality K1", "x").len()
            ),
            (0, 3, 0)
        );
        assert!(known("Prusa XL 5T") && !known("Voron 2.4 350") && !known(""));
        assert!(offers("Snapmaker U1")[0].built_in && !offers("Bambu Lab A1")[0].built_in);
    }

    #[test]
    fn kept_as_text() {
        for text in ["none", "cfs*1", "ams_2_pro*2+ams_ht*1", "indx:8*1", "xl:2*1", "other:3*1"] {
            assert_eq!(write(&has(text)), text);
        }
        assert_eq!(write(&has("indx:4*1")), "indx*1", "the usual size is not written");
        for wrong in [
            "",
            "+",
            "cfs",
            "cfs*",
            "cfs*0",
            "cfs*9",
            "cfs*-1",
            "cfs:3*1",
            "cfs:*1",
            "xyz*1",
            "cfs*1+",
            "cfs*1+cfs*1",
            "none+cfs*1",
            "cfs*1 ",
        ] {
            assert!(read(wrong).is_none(), "{wrong:?}");
        }
        assert_eq!((slots(&has("ams_2_pro*2+ams_ht*3")), slots(&[])), (11, 0));
    }

    #[test]
    fn the_right_preset() {
        let with = |model: &str, text: &str| preset(model, &has(text));
        assert_eq!(with("Creality K1C", "cfs_c*1"), "Creality K1C_CFS-C");
        assert_eq!(with("Creality K1C_CFS-C", "none"), "Creality K1C");
        assert_eq!(with("Prusa CORE One", "indx:8*1"), "Prusa CORE One INDX 8T");
        assert_eq!(with("Prusa CORE One INDX 8T", "indx*1"), "Prusa CORE One INDX 4T");
        assert_eq!(with("Prusa CORE One INDX 8T", "mmu3*1"), "Prusa CORE One MMU3");
        assert_eq!(with("Prusa MK4S HF", "mmu3*1"), "Prusa MK4S MMU3 HF");
        assert_eq!(with("Prusa MK4 MMU3 HF", "mmu3*1"), "Prusa MK4 MMU3 HF");
        assert_eq!(with("Prusa MK4 MMU3 HF", "none"), "Prusa MK4");
        assert_eq!(with("Prusa XL", "xl:2*1"), "Prusa XL 5T");
        assert_eq!(with("Bambu Lab A1", "ams_lite*1"), "Bambu Lab A1", "the same presets with and without");
        assert_eq!(with("Bambu Lab H2D", "ams_2_pro*2+ams_ht*1"), "Bambu Lab H2D");
        assert_eq!(with("Voron 2.4 350", "happy_hare*1"), "", "not one of ours: nothing is switched");
        for (_, _, _, model) in PRESETS {
            let own = built_in(model).unwrap();
            assert_eq!(preset(model, &own), *model, "chosen again, nothing changes");
        }
        assert_eq!(write(&built_in("Prusa XL 5T").unwrap()), "xl*1");
        assert_eq!(write(&built_in("Flashforge AD5X").unwrap()), "ifs*1");
        assert!(built_in("Creality K2 Plus").is_none() && built_in("Prusa MK4S").is_none());
    }

    #[test]
    fn which_printer_the_presets_are_for() {
        for (preset, told) in [
            ("Creality K2 Plus", "K2 Plus"),
            ("Creality K1C_CFS-C", "K1C"),
            ("Bambu Lab A1", "a1"),
            ("Snapmaker U1", "Snapmaker U1"),
            ("Prusa MK4S MMU3", "MK4S"),
            ("Prusa MK4S MMU3 HF", "MK4S"),
            ("Prusa CORE One HF", "CORE One"),
            ("Prusa CORE One INDX 8T", "CORE One INDX"),
            ("Prusa XL 5T", "XL"),
            ("Qidi Q2", "QIDI"),
            ("Prusa CORE One MMU3", "CORE One"),
        ] {
            assert!(is_model(preset, told), "{preset} {told}");
        }
        for (preset, told) in [
            ("Creality K2 Plus", "K2"),
            ("Creality K2", "K2 Plus"),
            ("Bambu Lab A1 mini", "A1"),
            ("Prusa CORE One INDX 8T", "CORE One"),
            ("Prusa CORE One", "CORE One INDX"),
            ("Prusa MK4", "MK4S"),
            ("Bambu Lab P1S", "1S"),
        ] {
            assert!(!is_model(preset, told), "{preset} {told}");
        }
    }

    #[test]
    fn what_does_not_go_together() {
        let say = |model: &str, text: &str| trouble(model, &has(text)).unwrap_or_default();
        for (model, text) in [
            ("Bambu Lab A1", "none"),
            ("Bambu Lab A1", "ams_lite*1"),
            ("Bambu Lab A1", "ams*1+ams_ht*3"),
            ("Bambu Lab A2L", "ams_lite*1+ams*4"),
            ("Bambu Lab H2D", "ams*1+ams_2_pro*3+ams_ht*8"),
            ("Creality K2 Plus", "cfs*2+cfs_2*2"),
            ("Prusa CORE One INDX 4T", "indx:8*1"),
            ("Ratrig", "afc*1"),
        ] {
            assert_eq!(say(model, text), "", "{model} {text}");
        }
        assert_eq!(say("Bambu Lab A1", "ams_lite*1+ams*1"), "AMS lite and AMS cannot be used together on the A1.");
        assert_eq!(say("Bambu Lab A1", "ams*3+ams_ht*2"), "The A1 takes up to 4 units of AMS, AMS 2 Pro, AMS HT together.");
        assert_eq!(say("Bambu Lab P2S", "ams_ht*5"), "The P2S takes up to 4 AMS HT.");
        assert_eq!(say("Creality K1", "cfs_c*2"), "The K1 takes one CFS-C.");
        assert_eq!(say("Creality K1", "cfs*1"), "CFS does not fit the K1.");
        assert_eq!(say("Creality K2 Plus", "ams*1"), "AMS does not fit the K2 Plus.");
    }

    #[test]
    fn in_words() {
        assert_eq!(question("K2 Plus", &has("cfs*1"), 4), "Your K2 Plus has 1 CFS with 4 spools. Use them?");
        assert_eq!(question("A1", &has("ams_lite*1"), 1), "Your A1 has 1 AMS lite with 1 spool. Use it?");
        assert_eq!(question("K2 Plus", &has("cfs*2"), 0), "Your K2 Plus has 2 CFS, with no spool in it.");
        assert_eq!(say(&has("ams*1+ams_2_pro*2+ams_ht*1")), "1 AMS, 2 AMS 2 Pro and 1 AMS HT");
        assert_eq!(
            (say(&has("indx:8*1")), say(&has("afc*1")), say(&has("other*1"))),
            ("8 tools".into(), "a unit with AFC (Box Turtle)".into(), "a filament unit".into())
        );
        assert_eq!((slot_name(&has("indx*1"), 0), slot_name(&has("mmu3*1"), 4)), ("Tool 1".into(), "Slot 5".into()));
        assert_eq!(labels(&has("ams*2+ams_ht*2")).join(" "), "A1 A2 A3 A4 B1 B2 B3 B4 HT-A HT-B");
        assert_eq!(labels(&has("cfs*1+cfs_2*1")).join(" "), "1A 1B 1C 1D 2A 2B 2C 2D");
        assert_eq!(labels(&has("mmu3*1")).join(" "), "1 2 3 4 5");
        assert_eq!(labels(&has("qidi_box*2")).join(" "), "1A 1B 1C 1D 2A 2B 2C 2D");
        assert_eq!(labels(&has("happy_hare*1")), ["Gate 0", "Gate 1", "Gate 2", "Gate 3"]);
        assert_eq!(labels(&has("ace*2")).join(" "), "1 2 3 4 5 6 7 8");
        for text in ["ams*4+ams_ht*8", "cfs*4", "indx:8*1", "happy_hare:12*1"] {
            assert_eq!(labels(&has(text)).len(), slots(&has(text)), "{text}");
        }
    }

    #[test]
    fn for_the_wiki() {
        let table = markdown();
        assert_eq!(table.lines().count(), UNITS.len() + 2);
        assert!(table.lines().all(|l| l.matches('|').count() == 7), "{table}");
        assert!(table.contains("| CFS | 4 | K2 Plus, K2 Pro, K2, K2 SE (up to 4, mixed); Hi (up to 4) | material, color, brand, how much is left, humidity | chosen here before printing |"), "{table}");
        assert!(
            table.contains(
                "| INDX | 4 or 8 | CORE One, CORE One HF | nothing | the order of the filaments in the file | set on the printer |"
            ),
            "{table}"
        );
    }
}
