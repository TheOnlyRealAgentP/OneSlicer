//! What a finished print file says about itself: for which printer, how long, how much of which filament. Read out of the file,
//! so that it is also known for files of others.

use crate::error::Result;
use crate::json::{self, Look};
use crate::zip::{Source, Zip};
use serde_json::{Value, json};
use std::io::{Read, SeekFrom};

/// The parts are named at the beginning, behind the small pictures.
const HEAD: u64 = 2 << 20;
/// Settings, times and weights stand at the end.
const TAIL: u64 = 1 << 20;

/// One filament of the project, used on this plate or not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filament {
    pub preset: String,
    pub brand: String,
    pub material: String,
    pub color: String,
    /// 0 when this plate does not use it.
    pub grams: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The printer it was sliced for, such as `Creality K2 Plus`.
    pub model: String,
    pub nozzle: String,
    pub seconds: Option<u64>,
    pub layers: Option<u32>,
    /// How many things are printed; 0 when the file does not say.
    pub parts: usize,
    pub filaments: Vec<Filament>,
    /// A sliced project (`.gcode.3mf`), not bare print code.
    pub project: bool,
}

impl Facts {
    pub fn json(&self) -> Value {
        let filament = |f: &Filament| {
            let grams = (f.grams * 100.0).round() / 100.0;
            json!({"preset": f.preset, "brand": f.brand, "material": f.material, "color": f.color, "grams": grams, "used": f.grams > 0.0})
        };
        json!({
            "model": self.model, "nozzle": self.nozzle, "seconds": self.seconds, "layers": self.layers, "parts": self.parts, "project": self.project,
            "filaments": self.filaments.iter().map(filament).collect::<Vec<_>>(),
        })
    }
}

/// `plate` for project files with several.
pub fn read(file: &mut dyn Source, plate: Option<u32>) -> Result<Facts> {
    let mut start = [0; 4];
    file.seek(SeekFrom::Start(0)).ok();
    let project = file.read_exact(&mut start).is_ok() && start == *b"PK\x03\x04";
    if project {
        return from_project(file, plate);
    }
    let size = file.seek(SeekFrom::End(0)).map_err(crate::zip::damaged)?;
    let mut part = |from: u64, length: u64| -> Result<String> {
        file.seek(SeekFrom::Start(from)).map_err(crate::zip::damaged)?;
        let mut out = Vec::new();
        (&mut *file).take(length).read_to_end(&mut out).map_err(crate::zip::damaged)?;
        Ok(String::from_utf8_lossy(&out).into_owned())
    };
    let (head, tail) = (part(0, HEAD)?, part(size.saturating_sub(TAIL), TAIL)?);
    Ok(from_code(&head, &tail))
}

fn from_code(head: &str, tail: &str) -> Facts {
    let value = |name: &str| {
        let start = format!("; {name} = ");
        [tail, head]
            .iter()
            .find_map(|text| text.lines().rev().find_map(|l| l.strip_prefix(&start)))
            .map(str::trim)
            .unwrap_or_default()
            .to_owned()
    };
    let texts = |name: &str| list(&value(name), ';');
    let (types, colors) = (texts("filament_type"), texts("filament_colour"));
    let (presets, brands) = (texts("filament_settings_id"), texts("filament_vendor"));
    let grams: Vec<f64> = list(&value("filament used [g]"), ',').iter().filter_map(|g| g.parse().ok()).filter(|g| *g >= 0.0).collect();
    // "; filament: 1,3": the weights stand in the order of these
    let used: Vec<usize> = head
        .lines()
        .find_map(|l| l.strip_prefix("; filament: "))
        .map(|l| l.split([',', ';']).filter_map(|n| n.trim().parse::<usize>().ok()?.checked_sub(1)).collect())
        .unwrap_or_default();
    let weight = |i: usize| match (used.iter().position(|u| *u == i), grams.len() == used.len()) {
        (Some(place), true) => grams[place],
        _ if grams.len() == types.len() => grams[i],
        _ => 0.0,
    };
    let at = |list: &[String], i: usize| list.get(i).cloned().unwrap_or_default();
    let filaments = (0..types.len().min(256)).map(|i| Filament {
        preset: at(&presets, i),
        brand: at(&brands, i),
        material: at(&types, i),
        color: json::color(&at(&colors, i)).unwrap_or_default(),
        grams: weight(i),
    });
    let names = head.lines().filter_map(|l| l.strip_prefix("EXCLUDE_OBJECT_DEFINE NAME=")).count();
    let layers = [value("total layers count")]
        .into_iter()
        .chain(head.lines().find_map(|l| l.strip_prefix("; total layer number:")).map(str::to_owned));
    Facts {
        model: json::clean(&value("printer_model")),
        nozzle: list(&value("nozzle_diameter"), ',').first().cloned().unwrap_or_default(),
        seconds: seconds(&value("estimated printing time (normal mode)")),
        layers: layers.filter_map(|l| l.trim().parse().ok()).next(),
        parts: names,
        filaments: filaments.collect(),
        project: false,
    }
}

/// `"A";"B; c"` or `1,2`.
fn list(text: &str, between: char) -> Vec<String> {
    let (mut out, mut now, mut quoted, mut letters) = (Vec::new(), String::new(), false, text.chars());
    if text.is_empty() {
        return out;
    }
    while let Some(c) = letters.next() {
        match c {
            '"' => quoted = !quoted,
            '\\' if quoted => now.extend(letters.next()),
            c if c == between && !quoted => out.push(json::clean(&std::mem::take(&mut now))),
            c => now.push(c),
        }
    }
    out.push(json::clean(&now));
    out
}

/// `1d 2h 3m 4s`
fn seconds(text: &str) -> Option<u64> {
    let mut out = 0u64;
    for word in text.split_whitespace() {
        let (number, unit) = word.split_at(word.len().checked_sub(1).filter(|at| word.is_char_boundary(*at))?);
        let each = match unit {
            "d" => 86_400,
            "h" => 3600,
            "m" => 60,
            "s" => 1,
            _ => return None,
        };
        out = out.checked_add(number.parse::<u64>().ok()?.checked_mul(each)?)?;
    }
    (out > 0).then_some(out)
}

fn from_project(file: &mut dyn Source, plate: Option<u32>) -> Result<Facts> {
    let zip = Zip::open(file)?;
    let settings = zip.read(file, "Metadata/project_settings.config", 32 << 20)?.unwrap_or_default();
    let settings = json::parse(&settings).unwrap_or(Value::Null);
    let info = zip.read(file, "Metadata/slice_info.config", 4 << 20)?.unwrap_or_default();
    let plates = crate::parts::plates(&String::from_utf8_lossy(&info));
    let one = match plate {
        Some(wanted) => plates.iter().find(|p| p.index == Some(wanted)),
        None => None,
    }
    .or(plates.first());
    let text = |key: &str, i: usize| settings.text(&format!("{key}.{i}")).unwrap_or_default();
    let mut filaments: Vec<Filament> = (0..settings.list("filament_type").len().min(256))
        .map(|i| Filament {
            preset: text("filament_settings_id", i),
            brand: text("filament_vendor", i),
            material: text("filament_type", i),
            color: settings.raw(&format!("filament_colour.{i}")).and_then(json::color).unwrap_or_default(),
            grams: 0.0,
        })
        .collect();
    for (number, grams) in one.iter().flat_map(|p| &p.filaments) {
        if let Some(filament) = number.checked_sub(1).and_then(|i| filaments.get_mut(i)) {
            filament.grams = *grams;
        }
    }
    Ok(Facts {
        model: settings.text("printer_model").unwrap_or_default(),
        nozzle: text("nozzle_diameter", 0),
        seconds: one.and_then(|p| p.seconds),
        layers: one.and_then(|p| p.index).and_then(|n| zip.head(file, &format!("Metadata/plate_{n}.gcode"), 64 << 10).ok()?).and_then(
            |code| String::from_utf8_lossy(&code).lines().find_map(|l| l.strip_prefix("; total layer number:"))?.trim().parse().ok(),
        ),
        parts: one.map_or(0, |p| p.objects.len()),
        filaments,
        project: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn print_code_of_two_filaments() {
        let code = "; HEADER_BLOCK_START\n; filament: 1,3\n; total layer number: 7\n; HEADER_BLOCK_END\nEXCLUDE_OBJECT_DEFINE NAME=A CENTER=1,1\nEXCLUDE_OBJECT_DEFINE NAME=B\nG28\n\
            ; CONFIG_BLOCK_START\n; filament_colour = #26A69A;#FF0000;#0000FFFF\n; filament_settings_id = \"Generic PLA @K2; new\";\"B\";\"Say \\\"C\\\"\"\n; filament_type = PLA;PETG;ABS\n; filament_vendor = Generic;Generic;Inland\n; nozzle_diameter = 0.4,0.4\n; printer_model = Creality K2 Plus\n\
            ; filament used [g] = 6.32, 1.5\n; total filament used [g] = 7.82\n; total layers count = 100\n; estimated printing time (normal mode) = 1d 2h 16m 9s\n";
        let facts = read(&mut Cursor::new(code), None).unwrap();
        assert_eq!(
            (facts.model.as_str(), facts.nozzle.as_str(), facts.seconds, facts.layers, facts.parts),
            ("Creality K2 Plus", "0.4", Some(94_569), Some(100), 2)
        );
        let short: Vec<_> =
            facts.filaments.iter().map(|f| (f.preset.as_str(), f.brand.as_str(), f.material.as_str(), f.color.as_str(), f.grams)).collect();
        assert_eq!(
            short,
            [
                ("Generic PLA @K2; new", "Generic", "PLA", "#26A69A", 6.32),
                ("B", "Generic", "PETG", "#FF0000", 0.0),
                ("Say \"C\"", "Inland", "ABS", "#0000FF", 1.5)
            ]
        );
        assert_eq!(facts.json()["filaments"][1]["used"], false);
        // nearly nothing in it
        let facts = read(&mut Cursor::new("G28\n"), None).unwrap();
        assert_eq!((facts.filaments.len(), facts.seconds, facts.parts), (0, None, 0));
        assert_eq!(
            (seconds("9s"), seconds(""), seconds("ä"), seconds("5x"), seconds("99999999999999999999d")),
            (Some(9), None, None, None, None)
        );
    }

    #[test]
    fn a_project() {
        let bytes = crate::parts::test_plates(&[&[(1, "A")], &[(2, "B"), (3, "B")]], true);
        let facts = read(&mut Cursor::new(&bytes), Some(2)).unwrap();
        assert_eq!((facts.parts, facts.layers, facts.project), (2, Some(100), true));
        assert_eq!(read(&mut Cursor::new(&bytes), None).unwrap().parts, 1);
        assert!(read(&mut Cursor::new(b"PK\x03\x04 broken"), None).is_err());
    }
}
