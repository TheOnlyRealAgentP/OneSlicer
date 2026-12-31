//! Designs as bytes: one block for the project file, and a folder that is written after every change.
//!
//! Both may come from anywhere or be cut off in the middle, so every size is checked before it is believed.

use crate::design::{Design, MOST_STEPS, Models, Raw, What};
use crate::text::Text;
use solidkit::{Job, Solid};
use std::fs;
use std::io::Write;
use std::path::Path;

const MARK: &[u8; 8] = b"ONEDSGN1";
const MOST_MODELS: usize = 200;

pub fn to_bytes(design: &Design, models: &Models) -> Vec<u8> {
    let mut out = MARK.to_vec();
    let mut block = |id: u32, data: &[u8]| {
        out.extend(id.to_le_bytes());
        out.extend((data.len() as u64).to_le_bytes());
        out.extend(data);
    };
    block(0, &serde_json::to_vec(design).unwrap_or_default());
    // only the models that are still used, in a fixed order: the same design gives the same bytes
    let mut used: Vec<u32> = design.steps.iter().filter_map(|s| if let What::Open { model, .. } = s.what { Some(model) } else { None }).collect();
    used.sort_unstable();
    used.dedup();
    for id in used {
        if let Some(m) = models.get(&id) {
            block(id, &m.solid.to_bytes());
            if let Some(r) = &m.raw {
                block(id | RAW, &raw_bytes(r));
            }
        }
    }
    block(END, &[]);
    out
}

/// Marks the block with the triangles as they came, next to the model with the same number.
const RAW: u32 = 1 << 31;
/// The last block: a file that was cut off between two blocks is noticed too.
const END: u32 = u32::MAX;

fn raw_bytes(r: &Raw) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + 12 * (r.corners.len() + r.triangles.len()));
    out.extend((r.corners.len() as u64).to_le_bytes());
    out.extend(r.corners.iter().flatten().flat_map(|x| x.to_le_bytes()));
    out.extend(r.triangles.iter().flatten().flat_map(|x| x.to_le_bytes()));
    out
}
fn raw_from(data: &[u8]) -> Option<Raw> {
    let (n, rest) = data.split_first_chunk::<8>()?;
    let (c, t) = rest.split_at_checked(usize::try_from(u64::from_le_bytes(*n)).ok()?.checked_mul(12)?)?;
    let four = |b: &[u8]| b.chunks_exact(12).map(|b| [0, 4, 8].map(|k| [b[k], b[k + 1], b[k + 2], b[k + 3]])).collect::<Vec<_>>();
    let corners: Vec<[f32; 3]> = four(c).into_iter().map(|p| p.map(f32::from_le_bytes)).collect();
    let triangles: Vec<[u32; 3]> = four(t).into_iter().map(|p| p.map(u32::from_le_bytes)).collect();
    let good = t.len() % 12 == 0 && !triangles.is_empty() && corners.iter().flatten().all(|x| x.is_finite()) && triangles.iter().flatten().all(|i| (*i as usize) < corners.len());
    good.then_some(Raw { corners, triangles })
}

fn broken() -> Text {
    Text::new("This design can't be read. The file is damaged.")
}

fn read_design(data: &[u8]) -> Result<Design, Text> {
    let mut d: Design = serde_json::from_slice(data).map_err(|_| broken())?;
    if d.steps.len() > MOST_STEPS {
        return Err(Text::new("This design has too many steps."));
    }
    // a number that is used twice would mix up the names of faces
    let mut ids: Vec<u32> = d.steps.iter().map(|s| s.id).collect();
    ids.sort_unstable();
    if ids.windows(2).any(|w| w[0] == w[1]) || ids.first() == Some(&0) || ids.last().is_some_and(|l| *l > u32::MAX / 2) {
        return Err(broken());
    }
    d.next = d.next.clamp(ids.last().map_or(1, |l| l + 1), u32::MAX / 2 + 1);
    Ok(d)
}

pub fn from_bytes(data: &[u8], job: &Job) -> Result<(Design, Models), Text> {
    let mut rest = data.strip_prefix(MARK).ok_or(Text::new("This is not a design."))?;
    let mut design = None;
    let mut models = Models::new();
    loop {
        let (id, r) = rest.split_at_checked(4).ok_or_else(broken)?;
        let (len, r) = r.split_at_checked(8).ok_or_else(broken)?;
        let id = u32::from_le_bytes(id.try_into().expect("four bytes"));
        let len = usize::try_from(u64::from_le_bytes(len.try_into().expect("eight bytes"))).map_err(|_| broken())?;
        let (block, r) = r.split_at_checked(len).ok_or_else(broken)?;
        rest = r;
        if id == END {
            break;
        }
        if id == 0 {
            design = Some(read_design(block)?);
        } else if id & RAW != 0 {
            models.get_mut(&(id ^ RAW)).ok_or_else(broken)?.raw = Some(raw_from(block).ok_or_else(broken)?.into());
        } else {
            if models.len() >= MOST_MODELS {
                return Err(broken());
            }
            models.insert(id, Solid::from_bytes(block, job).map_err(|_| broken())?.into());
        }
    }
    Ok((design.ok_or_else(broken)?, models))
}

/// Writes a file so that at any moment either the old or the new one is there, never half of one.
fn put(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let part = path.with_extension("part");
    let mut f = fs::File::create(&part)?;
    f.write_all(data)?;
    f.sync_all()?;
    fs::rename(&part, path)
}

/// Keeps the open design in a folder. Models are large and never change, so each is written once.
pub fn keep(dir: &Path, design: &Design, models: &Models) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let mut wanted = vec![std::ffi::OsString::from("design.json")];
    for (id, m) in models {
        let name = format!("{id}-{:016x}.solid", m.print);
        wanted.push(name.clone().into());
        if !dir.join(&name).exists() {
            put(&dir.join(&name), &m.solid.to_bytes())?;
        }
        if let Some(r) = &m.raw {
            let name = format!("{id}-{:016x}.came", m.print);
            wanted.push(name.clone().into());
            if !dir.join(&name).exists() {
                put(&dir.join(&name), &raw_bytes(r))?;
            }
        }
    }
    put(&dir.join("design.json"), &serde_json::to_vec(design)?)?;
    for old in fs::read_dir(dir)?.flatten() {
        if !wanted.contains(&old.file_name()) {
            let _ = fs::remove_file(old.path());
        }
    }
    Ok(())
}

/// The design that was open last, if there is one. A model that can't be read is left out; its step then says so.
pub fn kept(dir: &Path, job: &Job) -> Option<(Design, Models)> {
    let design = read_design(&fs::read(dir.join("design.json")).ok()?).ok()?;
    let mut models = Models::new();
    for f in fs::read_dir(dir).ok()?.flatten().take(MOST_MODELS) {
        let name = f.file_name().into_string().unwrap_or_default();
        let Some(id) = name.strip_suffix(".solid").and_then(|n| n.split('-').next()?.parse::<u32>().ok()) else { continue };
        if let Some(m) = fs::read(f.path()).ok().and_then(|b| Solid::from_bytes(&b, job).ok()) {
            let mut m: crate::design::Model = m.into();
            m.raw = fs::read(f.path().with_extension("came")).ok().and_then(|b| raw_from(&b)).map(Into::into);
            models.insert(id, m);
        }
    }
    Some((design, models))
}

pub fn forget(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

const SHELF: &[u8; 8] = b"ONESHELF";

fn shelf_items(shelf: &[u8]) -> Vec<(u32, &[u8])> {
    let mut out = Vec::new();
    let Some(mut rest) = shelf.strip_prefix(SHELF) else { return out };
    while let Some((id, r)) = rest.split_first_chunk::<4>()
        && let Some((len, r)) = r.split_first_chunk::<8>()
        && let Some((data, r)) = usize::try_from(u64::from_le_bytes(*len)).ok().and_then(|l| r.split_at_checked(l))
    {
        out.push((u32::from_le_bytes(*id), data));
        rest = r;
    }
    out
}

/// A number that changes with one design on the shelf, 0 when it is not there.
pub fn shelf_print(shelf: &[u8], id: u32) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let Some((_, data)) = shelf_items(shelf).into_iter().find(|i| i.0 == id) else { return 0 };
    let mut h = DefaultHasher::new();
    data.hash(&mut h);
    h.finish().max(1)
}

/// All designs of a project in one block: puts one there under its number, instead of an older one with this number.
/// 0 takes the next free number. Designs that are not in `used` (when given) are taken away.
pub fn shelve(shelf: &[u8], id: u32, design: &[u8], used: Option<&[u32]>) -> (Vec<u8>, u32) {
    let old = shelf_items(shelf);
    let id = if id > 0 { id } else { old.iter().map(|o| o.0).max().unwrap_or(0) + 1 };
    let mut out = SHELF.to_vec();
    let mut put = |id: u32, data: &[u8]| {
        out.extend(id.to_le_bytes());
        out.extend((data.len() as u64).to_le_bytes());
        out.extend(data);
    };
    for (n, data) in old.iter().filter(|o| o.0 != id && used.is_none_or(|u| u.contains(&o.0))) {
        put(*n, data);
    }
    put(id, design);
    (out, id)
}
/// The designs of two projects in one block. Those of the second get other numbers: each its own plus the number that comes back.
pub fn join(shelf: &[u8], more: &[u8]) -> (Vec<u8>, u32) {
    let old = shelf_items(shelf);
    let by = old.iter().map(|o| o.0).max().unwrap_or(0);
    let mut out = SHELF.to_vec();
    let new = shelf_items(more).into_iter().filter_map(|(id, data)| Some((id.checked_add(by)?, data)));
    for (id, data) in old.iter().copied().chain(new) {
        out.extend(id.to_le_bytes());
        out.extend((data.len() as u64).to_le_bytes());
        out.extend(data);
    }
    (out, by)
}
pub fn from_shelf(shelf: &[u8], id: u32) -> Option<&[u8]> {
    shelf_items(shelf).into_iter().find(|i| i.0 == id).map(|i| i.1)
}
