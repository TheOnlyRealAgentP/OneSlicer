//! Filament units for the app: what a printer can have, what a choice brings with it, and what is said about the filaments
//! of a plate and the slots they were joined with. The rules are in `units.rs` and `joining.rs`.

use super::{Hub, lock, wrong};
use crate::error::Result;
use crate::joining::{self, Place, Refill, Want, Weight};
use crate::json::Look;
use crate::model::{self, Family, Filled, Slot, Status};
use crate::pick;
use crate::session::{LinkState, Session};
use crate::units::{self, Fact, Has};
use serde_json::{Value, json};
use std::sync::Arc;

/// A full spool, where the printer only says how many percent are left. That is why it is always called "about".
const SPOOL: f64 = 1000.0;

fn place(slot: &Slot) -> Place {
    Place {
        id: slot.id.clone(),
        label: slot.label.clone(),
        material: slot.material.clone(),
        color: slot.colors.first().cloned(),
        grams: slot.grams.or_else(|| slot.percent.map(|p| f64::from(p) / 100.0 * SPOOL)),
        filled: match slot.filled {
            Filled::Unknown => None,
            Filled::Empty => Some(false),
            Filled::Loaded => Some(true),
        },
        outside: slot.external,
        beside: slot.beside,
    }
}

/// A slot as [`Status::json`] writes it, or as somebody has filled it in by hand.
fn place_of(v: &Value) -> Place {
    Place {
        id: v.text("id").unwrap_or_default(),
        label: v.text("label").unwrap_or_default(),
        material: v.text("material").unwrap_or_default(),
        color: v.list("colors").first().and_then(Value::as_str).or_else(|| v.raw("color")).map(str::to_owned),
        grams: v.num("grams").or_else(|| v.num("percent").map(|p| p / 100.0 * SPOOL)),
        filled: v.flag("filled"),
        outside: v.flag("external") == Some(true),
        beside: v.flag("beside") == Some(true),
    }
}

/// The unit of the table for the choice in pictures.
fn unit_json(u: &units::Unit) -> Value {
    let word = |f: &Fact| match f {
        Fact::Material => "material",
        Fact::Color => "color",
        Fact::Brand => "brand",
        Fact::Rest => "rest",
        Fact::Humidity => "humidity",
        Fact::Drying => "drying",
    };
    json!({
        "id": u.id,
        "name": u.name,
        "maker": u.maker,
        "slots": u.slots,
        "look": match u.look { units::Look::Box => "box", units::Look::Arms => "arms", units::Look::Single => "single", units::Look::Tools => "tools" },
        "order": order(u.order),
        "tells": u.tells.iter().map(word).collect::<Vec<_>>(),
        "purge": match u.purge { units::Purge::Chute => "chute", units::Purge::Tower => "tower", units::Purge::Little => "little" },
        "refill": match u.refill { units::Refill::Here => "here", units::Refill::Screen => "screen", units::Refill::No => "no" },
        "note": u.note,
    })
}

fn order(order: units::Order) -> &'static str {
    match order {
        units::Order::Start => "start",
        units::Order::File => "file",
        units::Order::Screen => "screen",
    }
}

/// What the printer has reported, as something that can be chosen.
fn seen(status: &Status, printer: &str) -> Value {
    let with = model::has(&status.units);
    if with.is_empty() {
        return Value::Null;
    }
    let spools = status.slots.iter().filter(|s| !s.external && s.filled == Filled::Loaded).count();
    let told = !status.slots.is_empty();
    // an INDX does not say whether it has four or eight tools
    let size_open = status.units.iter().any(|u| u.slots == 0);
    let question = if told {
        units::question(printer, &with, spools)
    } else if size_open {
        format!("How many tools does your {printer} have?")
    } else {
        format!("Your {printer} has {}. Use it?", units::say(&with))
    };
    json!({"with": units::write(&with), "say": units::say(&with), "spools": spools, "size_open": size_open, "question": question})
}

/// What a choice brings with it.
fn plan(model: &str, with: &[Has]) -> Value {
    let first = with.first();
    json!({
        "with": units::write(with),
        "say": units::say(with),
        "trouble": units::trouble(model, with),
        "model": units::preset(model, with),
        "slots": units::slots(with),
        "settings": units::settings(model, with).iter().map(|(preset, key, value)| json!({"type": preset, "key": key, "value": value})).collect::<Vec<_>>(),
        "labels": units::labels(with),
        "tools": first.is_some_and(|h| h.unit.look == units::Look::Tools),
        "order": first.map(|h| order(h.unit.order)),
        "why": first.map(|h| units::why(h.unit.order, h.unit.look)),
        "purge": first.map(|h| unit_json(h.unit)["purge"].clone()),
        "refill": first.map(|h| unit_json(h.unit)["refill"].clone()),
        "notes": with.iter().map(|h| h.unit.note).filter(|n| !n.is_empty()).collect::<Vec<_>>(),
    })
}

/// Which filament comes from which slot, checked. `chosen` missing: it is proposed.
fn check(args: &Value, places: &[Place], refill: Refill) -> Value {
    let mut wants = Vec::new();
    for f in args.list("filaments") {
        wants.push(Want {
            material: f.text("material").unwrap_or_default(),
            color: f.text("color").unwrap_or_default(),
            grams: f.num("grams").unwrap_or(0.0),
            used: f.flag("used") != Some(false),
        });
    }
    let chosen: Vec<Option<usize>> = if args.at("chosen").is_array() {
        args.list("chosen").iter().map(|c| c.as_str().and_then(|id| places.iter().position(|p| p.id == id))).collect()
    } else {
        let wanted: Vec<_> = wants.iter().map(|w| pick::Wanted { material: &w.material, color: &w.color, used: w.used }).collect();
        let offers: Vec<_> = places
            .iter()
            .map(|p| pick::Offer {
                material: &p.material,
                color: p.color.as_deref(),
                loaded: p.filled == Some(true),
                external: p.outside && !p.beside,
            })
            .collect();
        pick::pick(&wanted, &offers)
    };
    let words = joining::check(&wants, places, &chosen, refill);
    json!({
        "chosen": chosen.iter().map(|c| c.map(|j| &places[j].id)).collect::<Vec<_>>(),
        "words": words.iter().map(|l| l.iter().map(|w| json!({"weight": w.weight.name(), "text": w.text})).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "heaviest": joining::heaviest(&words).map(Weight::name),
    })
}

impl Hub {
    /// The connected printer these presets are for: `current` when it is one, else the first. Printers with Klipper do not say
    /// which one they are; then the one that is chosen counts.
    fn for_presets(&self, model: &str, current: &str) -> Option<Arc<Session>> {
        let online: Vec<_> = lock(&self.0.printers).values().filter(|s| s.snapshot().link == LinkState::Online).cloned().collect();
        let own = |s: &&Arc<Session>| s.target.id == current;
        let same = |s: &&Arc<Session>| {
            let told = s.snapshot().info.model;
            !told.is_empty() && units::is_model(model, &told)
        };
        let quiet = |s: &&Arc<Session>| s.target.family == Family::Moonraker && !units::known(model);
        let found =
            online.iter().filter(same).find(own).or_else(|| online.iter().find(same)).or_else(|| online.iter().filter(quiet).find(own));
        found.cloned()
    }

    pub(super) fn units(&self, command: &str, args: &Value) -> Result<Value> {
        let status = || -> Result<Status> { Ok(self.0.printer(args)?.snapshot().status) };
        let model = args.raw("model").unwrap_or_default();
        match command {
            // what this printer can have, what its preset says it has, and what it has said itself
            "printers.units" => {
                let here = self.for_presets(model, args.raw("current").unwrap_or_default());
                // called as its presets are: a printer with Klipper only says that it is one
                let name = units::short(units::plain(model));
                let seen = here.as_ref().map_or(Value::Null, |s| seen(&s.snapshot().status, name));
                let offers: Vec<Value> = units::offers(model)
                    .iter()
                    .map(|o| {
                        let mut one = unit_json(o.unit);
                        one["most"] = json!(o.most);
                        one["built_in"] = json!(o.built_in);
                        one["goes_with"] = json!(units::goes_with(model, o.unit.id));
                        one
                    })
                    .collect();
                Ok(
                    json!({"printer": name, "id": here.as_ref().map(|s| &s.target.id), "offers": offers, "has": units::built_in(model).map(|h| units::write(&h)), "seen": seen, "known": units::known(model)}),
                )
            }
            "printers.unit_plan" => {
                let with = units::read(args.raw("with").unwrap_or("none")).ok_or_else(|| wrong("no such unit"))?;
                Ok(plan(model, &with))
            }
            "printers.unit_check" => {
                // without a printer: the slots as somebody has filled them in
                if args.at("places").is_array() {
                    let places: Vec<_> = args.list("places").iter().take(64).map(place_of).collect();
                    return Ok(check(args, &places, Refill::Unknown));
                }
                let status = status()?;
                let mut places: Vec<_> = status.slots.iter().map(place).collect();
                // spools somebody has weighed are known better than by the printer
                for p in &mut places {
                    if let Some(grams) = args.at("rest").num(&p.id) {
                        p.grams = Some(grams);
                    }
                }
                let refill = match status.refill {
                    Some(true) => Refill::On,
                    Some(false) => Refill::Off,
                    None => Refill::Unknown,
                };
                Ok(check(args, &places, refill))
            }
            "printers.unit_changed" => {
                let status = status()?;
                let before: Vec<_> = args.list("before").iter().take(64).map(place_of).collect();
                let now: Vec<_> = status.slots.iter().filter(|s| before.iter().any(|b| b.outside) || !s.external).map(place).collect();
                Ok(json!(joining::changed(&before, &now)))
            }
            _ => Err(wrong("no such command")),
        }
    }
}
