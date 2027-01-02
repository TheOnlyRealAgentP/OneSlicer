//! Feeding filament by hand: load a slot, unload what is loaded, read the tag of a spool again. The rules are the same for every printer; the
//! families only know the words.
//!
//! **What must stay true:** nothing is fed while the printer works. What goes into the nozzle is known, because the printer heats by it. Two
//! filaments never meet: a printer that does not change by itself has to be empty first.

use crate::error::{Error, Kind, Result};
use crate::hands::free;
use crate::model::{Action, Filled, Slot, Status};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Load,
    Unload,
    /// The unit moves the spool a little to read its tag.
    Reread,
}

impl What {
    /// What an order means, and the slot it names.
    pub fn of(action: &Action) -> (Self, &str) {
        match action {
            Action::Load { slot } => (Self::Load, slot),
            Action::Reread { slot } => (Self::Reread, slot),
            _ => (Self::Unload, ""),
        }
    }
}

fn no(text: impl Into<Cow<'static, str>>, hint: &'static str) -> Error {
    Error::new(Kind::Refused).say(text).hint(hint)
}

/// The slot that is meant, if it can be done now. `changes`: the printer takes the old filament out by itself before it loads another one.
pub fn ready<'a>(status: &'a Status, what: What, slot: &str, changes: bool) -> Result<&'a Slot> {
    free(status.state).map_err(|_| Error::new(Kind::Busy).say("While the printer works no filament is moved.").hint("Wait until it is done."))?;
    let active = status.slots.iter().find(|s| s.active);
    if what == What::Unload {
        return active.ok_or_else(|| no("Nothing is loaded.", ""));
    }
    let slot = status.slots.iter().find(|s| s.id == slot).ok_or_else(|| Error::new(Kind::Argument).detail("no such slot"))?;
    if slot.external {
        return Err(no("The spool holder is loaded at the printer.", "Its filament has to be pushed in by hand."));
    }
    if slot.filled == Filled::Empty {
        return Err(no("There is no filament in this slot.", ""));
    }
    match active {
        Some(now) if what == What::Load && now.id == slot.id => return Err(no("It is loaded already.", "")),
        Some(now) if what == What::Reread || !changes => return Err(no(format!("First unload {}.", now.label), "")),
        _ => {}
    }
    if what == What::Load && slot.material.is_empty() {
        return Err(no("The printer doesn't know what hangs in this slot, so it doesn't know how hot to get.", "Say it first: touch the slot."));
    }
    Ok(slot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::State;

    fn status(active: Option<usize>) -> Status {
        let slot = |id: &str, material: &str, filled: Filled, external: bool| Slot {
            id: id.into(),
            label: id.to_uppercase(),
            material: material.into(),
            filled,
            external,
            ..Slot::default()
        };
        let mut slots = vec![
            slot("a", "PLA", Filled::Loaded, false),
            slot("b", "PETG", Filled::Loaded, false),
            slot("c", "", Filled::Loaded, false),
            slot("d", "", Filled::Empty, false),
            slot("x", "PLA", Filled::Loaded, true),
        ];
        if let Some(i) = active {
            slots[i].active = true;
        }
        Status { state: State::Idle, slots, ..Status::default() }
    }

    #[test]
    fn what_can_be_fed() {
        let of = |s: &Status, what: What, slot: &str, changes: bool| ready(s, what, slot, changes).map(|s| s.id.clone()).map_err(|e| e.text);
        let cold = status(None);
        assert_eq!(of(&cold, What::Load, "a", false).unwrap(), "a");
        assert_eq!(of(&cold, What::Reread, "c", false).unwrap(), "c", "that is how it gets to know it");
        for (what, slot, says) in [
            (What::Load, "c", "how hot to get"),
            (What::Load, "d", "no filament in this slot"),
            (What::Reread, "d", "no filament in this slot"),
            (What::Load, "x", "spool holder"),
            (What::Unload, "", "Nothing is loaded."),
        ] {
            assert!(of(&cold, what, slot, true).unwrap_err().contains(says), "{what:?} {slot}");
        }
        assert!(ready(&cold, What::Load, "z", true).is_err());
        let loaded = status(Some(0));
        assert_eq!(of(&loaded, What::Unload, "b", false).unwrap(), "a", "what is loaded, whatever was said");
        assert_eq!(of(&loaded, What::Load, "a", true).unwrap_err(), "It is loaded already.");
        assert_eq!(of(&loaded, What::Load, "b", false).unwrap_err(), "First unload A.");
        assert_eq!(of(&loaded, What::Load, "b", true).unwrap(), "b");
        assert_eq!(of(&loaded, What::Reread, "b", true).unwrap_err(), "First unload A.");
        // also the one at the back keeps the nozzle
        assert_eq!(of(&status(Some(4)), What::Unload, "", false).unwrap(), "x");
    }

    #[test]
    fn never_while_it_works() {
        for state in [State::Printing, State::Paused, State::Preparing, State::Busy, State::Unknown, State::Offline, State::Attention] {
            let s = Status { state, ..status(Some(0)) };
            for what in [What::Load, What::Unload, What::Reread] {
                assert_eq!(ready(&s, what, "b", true).unwrap_err().kind, Kind::Busy, "{state:?}");
            }
        }
    }
}
