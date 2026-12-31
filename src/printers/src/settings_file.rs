//! Finds the settings in a print file, whatever it is packed in: print code, a sliced project, or Prusa's binary print code
//! (github.com/prusa3d/libbgcode, `doc/specifications.md`).

use crate::error::{Error, Kind, Result};
use crate::settings::{self, Found};
use crate::zip::{Source, Zip, damaged};
use flate2::read::DeflateDecoder;
use std::io::{Read, SeekFrom};

/// Pictures come first, settings at the end; Bambu Studio writes them at the beginning.
const HEAD: u64 = 1 << 20;
const TAIL: u64 = 4 << 20;
const PROJECT: u64 = 16 << 20;
const PLATE: u64 = 400 << 20;

fn nothing() -> Error {
    Error::new(Kind::NotFound).say(settings::NOTHING[0]).hint(settings::NOTHING[1])
}

pub fn read(file: &mut dyn Source) -> Result<Found> {
    let mut start = [0; 4];
    file.seek(SeekFrom::Start(0)).map_err(damaged)?;
    let long_enough = file.read_exact(&mut start).is_ok();
    match &start {
        _ if !long_enough => Err(nothing()),
        b"PK\x03\x04" => packed(file),
        b"GCDE" => binary(file),
        _ => {
            let size = file.seek(SeekFrom::End(0)).map_err(damaged)?;
            let mut part = |from: u64, most: u64| -> Result<String> {
                file.seek(SeekFrom::Start(from)).map_err(damaged)?;
                let mut out = Vec::new();
                (&mut *file).take(most).read_to_end(&mut out).map_err(damaged)?;
                Ok(String::from_utf8_lossy(&out).into_owned())
            };
            let (head, tail) = (part(0, HEAD)?, part(size.saturating_sub(TAIL), TAIL)?);
            settings::read(&head, &tail).ok_or_else(nothing)
        }
    }
}

fn packed(file: &mut dyn Source) -> Result<Found> {
    let zip = Zip::open(file)?;
    if let Some(text) = zip.read(file, "Metadata/project_settings.config", PROJECT)?
        && let Some(found) = settings::project(&String::from_utf8_lossy(&text))
    {
        return Ok(found);
    }
    if let Some(text) = zip.read(file, "Metadata/Slic3r_PE.config", PROJECT)?
        && let Some(found) = settings::prusa_project(&String::from_utf8_lossy(&text))
    {
        return Ok(found);
    }
    for plate in 1..=36 {
        if let Some(code) = zip.read(file, &format!("Metadata/plate_{plate}.gcode"), PLATE)? {
            let text = |part: &[u8]| String::from_utf8_lossy(part).into_owned();
            let head = text(&code[..code.len().min(HEAD as usize)]);
            let tail = text(&code[code.len().saturating_sub(TAIL as usize)..]);
            return settings::read(&head, &tail).ok_or_else(nothing);
        }
    }
    Err(nothing())
}

fn binary(file: &mut dyn Source) -> Result<Found> {
    file.seek(SeekFrom::Start(0)).map_err(damaged)?;
    let mut start = Vec::new();
    file.take(2 * PROJECT).read_to_end(&mut start).map_err(damaged)?;
    let inflate = |data: &[u8]| {
        let mut out = Vec::new();
        DeflateDecoder::new(data).take(PROJECT).read_to_end(&mut out).ok().map(|_| out)
    };
    settings::binary(&start, inflate)
        .map_err(|()| Error::new(Kind::Unsupported).say(settings::PACKED[0]).hint(settings::PACKED[1]))?
        .ok_or_else(nothing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{CURA, CURA_MATERIAL, CURA_SWITCHES, MATERIAL, PART_OF, SAME, UNLESS_ZERO, project, read as read_text};
    use flate2::{Compression, write::DeflateEncoder, write::ZlibEncoder};
    use std::io::{Cursor, Write};

    fn block(kind: u16, packing: u16, about: &[u8], text: &[u8]) -> Vec<u8> {
        let packed = match packing {
            0 => text.to_vec(),
            1 => {
                let mut e = DeflateEncoder::new(Vec::new(), Compression::default());
                e.write_all(text).unwrap();
                e.finish().unwrap()
            }
            _ => {
                let mut e = ZlibEncoder::new(Vec::new(), Compression::default());
                e.write_all(text).unwrap();
                e.finish().unwrap()
            }
        };
        let mut out = [kind.to_le_bytes(), packing.min(1).to_le_bytes()].concat();
        out.extend((text.len() as u32).to_le_bytes());
        if packing > 0 {
            out.extend((packed.len() as u32).to_le_bytes());
        }
        out.extend(about);
        out.extend(packed);
        out.extend([1, 2, 3, 4]);
        out
    }

    #[test]
    fn binary_print_code() {
        for packing in [0, 1, 2] {
            let mut file = b"GCDE\x01\0\0\0\x01\0".to_vec();
            file.extend(block(0, 0, &[0, 0], b"Producer=PrusaSlicer 2.9.2\n"));
            file.extend(block(3, 0, &[0, 0], b"printer_model=MK4\n"));
            file.extend(block(5, 0, &[0, 0, 16, 0, 16, 0], &[7; 300]));
            file.extend(block(2, packing, &[0, 0], b"layer_height=0.15\nperimeters=3\nprinter_settings_id=MK4\n"));
            file.extend(block(1, 1, &[2, 0], b"G1 X1"));
            let f = read(&mut Cursor::new(file)).unwrap();
            assert_eq!(
                (f.program.as_str(), f.printer.as_str(), f.print["layer_height"].as_str(), f.print["wall_loops"].as_str()),
                ("PrusaSlicer 2.9.2", "MK4", "0.15", "3"),
                "{packing}"
            );
        }
    }

    #[test]
    fn projects_and_other_things() {
        let settings = serde_json::to_vec(
            &(0..60)
                .map(|i| (format!("k{i}"), "1".to_owned()))
                .chain([("wall_loops".to_owned(), "5".to_owned())])
                .collect::<std::collections::BTreeMap<_, _>>(),
        )
        .unwrap();
        let text = String::from_utf8(settings).unwrap();
        let zip = crate::zip::write(&[("Metadata/project_settings.config", text.as_bytes())]);
        assert_eq!(read(&mut Cursor::new(zip)).unwrap().print["wall_loops"], "5");
        let code = b"; CONFIG_BLOCK_START\n; wall_loops = 6\n; CONFIG_BLOCK_END\n";
        let zip = crate::zip::write(&[("Metadata/plate_2.gcode", code)]);
        assert_eq!(read(&mut Cursor::new(zip)).unwrap().print["wall_loops"], "6");
        for nothing in [&b""[..], b"G1", b"G1 X1 Y1\n", b"GCDE\x01\0\0\0\x01\0", b"PK\x03\x04"] {
            assert!(read(&mut Cursor::new(nothing.to_vec())).is_err());
        }
    }

    /// A name that the engine does not know would be dropped without a word.
    #[test]
    fn every_name_is_one_of_ours() {
        let source = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../libslic3r/PrintConfig.cpp")).unwrap();
        let special = [
            "initial_layer_speed",
            "initial_layer_infill_speed",
            "sparse_infill_pattern",
            "top_surface_pattern",
            "bottom_surface_pattern",
            "seam_position",
            "infill_wall_overlap",
            "wall_sequence",
            "print_sequence",
            "ironing_type",
            "only_one_wall_top",
            "xy_contour_compensation",
            "xy_hole_compensation",
            "support_bottom_z_distance",
            "support_object_xy_distance",
            "enable_support",
            "support_type",
            "support_style",
            "sparse_infill_density",
            "ironing_flow",
            "fuzzy_skin",
            "is_infill_first",
            "support_on_build_plate_only",
            "support_threshold_angle",
            "brim_type",
            "filament_flow_ratio",
            "top_surface_speed",
            "internal_solid_infill_speed",
        ];
        let all = SAME
            .iter()
            .chain(UNLESS_ZERO)
            .chain(CURA)
            .chain(CURA_SWITCHES)
            .map(|p| p.1)
            .chain(PART_OF.iter().map(|p| p.2))
            .chain(MATERIAL.iter().chain(CURA_MATERIAL).flat_map(|p| p.1.iter().copied()))
            .chain(special);
        let missing: Vec<_> = all.filter(|k| !source.contains(&format!("(\"{k}\""))).collect();
        assert!(missing.is_empty(), "{missing:?}");
        // and theirs are really theirs
        for word in [
            "rectilinear",
            "monotonic",
            "monotonicline",
            "alignedrectilinear",
            "tri-hexagon",
            "3dhoneycomb",
            "archimedeanchords",
            "octagramspiral",
            "adaptivecubic",
            "supportcubic",
            "quartercubic",
            "zigzag",
        ] {
            assert!(source.contains(&format!("\"{word}\"")), "{word}");
        }
    }

    proptest::proptest! {
        #[test]
        fn any_text_is_handled(head in "\\PC{0,60}", lines in proptest::collection::vec("(; prusaslicer_config = begin|; prusaslicer_config = end|; CONFIG_BLOCK_START|; CONFIG_BLOCK_END|;SETTING_3 [\\\\\"{}a-z]{0,20}|; [a-z_]{0,12} = \\PC{0,12})", 0..20)) {
            let tail = lines.join("\n");
            let _ = read_text(&head, &tail);
            let _ = project(&tail);
        }

        #[test]
        fn any_bytes_are_handled(bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..200), sort in 0..3) {
            let start: &[u8] = [&b""[..], b"GCDE\x01\0\0\0\x01\0", b"PK\x03\x04"][sort as usize];
            let _ = read(&mut Cursor::new([start, &bytes].concat()));
        }
    }
}
