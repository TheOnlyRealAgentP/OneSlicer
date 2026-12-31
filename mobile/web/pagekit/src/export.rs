//! The models as STL files and the toolpaths as OBJ (the app's Export menu). Several files come as one ZIP file.

/// A ZIP file that only stores: every system can open it.
pub fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut z, mut out) = (Zip::default(), Vec::new());
    for (name, data) in files {
        out.extend(z.head(name, data));
        out.extend(data);
    }
    out.extend(z.end());
    out
}
/// The same piece by piece, for much: what stands before each file, and what stands at the end.
#[derive(Default)]
pub struct Zip {
    list: Vec<u8>,
    at: u32,
    n: u16,
}
impl Zip {
    pub fn head(&mut self, name: &str, data: &[u8]) -> Vec<u8> {
        let size = data.len() as u32;
        // version 2.0, names in UTF-8, stored, 1 January 1980
        let head: Vec<u8> = [&20u16.to_le_bytes()[..], &0x800u16.to_le_bytes(), &[0; 2], &[0; 2], &0x21u16.to_le_bytes(), &crc(data).to_le_bytes(), &size.to_le_bytes(), &size.to_le_bytes(), &(name.len() as u16).to_le_bytes(), &[0; 2]].concat();
        self.list.extend([&b"PK\x01\x02"[..], &20u16.to_le_bytes(), &head, &[0; 6], &[0; 4], &self.at.to_le_bytes(), name.as_bytes()].concat());
        let out = [&b"PK\x03\x04"[..], &head, name.as_bytes()].concat();
        self.at += out.len() as u32 + size;
        self.n += 1;
        out
    }
    pub fn end(self) -> Vec<u8> {
        let size = self.list.len() as u32;
        [&self.list[..], b"PK\x05\x06", &[0; 4], &self.n.to_le_bytes(), &self.n.to_le_bytes(), &size.to_le_bytes(), &self.at.to_le_bytes(), &[0; 2]].concat()
    }
}
fn crc(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |c, &b| (0..8).fold(c ^ u32::from(b), |c, _| (c >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(c & 1))))
}
/// A name for each file: the part's, made different when two are called the same.
pub fn names(parts: &[String], end: &str) -> Vec<String> {
    let mut l: Vec<String> = vec![];
    for p in parts {
        let base: String = p.rsplit_once('.').filter(|x| x.1.len() <= 5).map_or(p.as_str(), |x| x.0).chars().map(|c| if c.is_alphanumeric() || " .-_()+,&".contains(c) { c } else { '_' }).collect();
        let base = if base.trim().is_empty() { "part".to_string() } else { base };
        let mut name = format!("{base}.{end}");
        let mut k = 1;
        while l.contains(&name) { k += 1; name = format!("{base} {k}.{end}"); }
        l.push(name);
    }
    l
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::{extra::run::*, page::*};
    use serde_json::json;

    fn title() -> String {
        with(|a| a.s.parts().first().and_then(|p| p["name"].as_str()).map(|n| super::names(&[n.into()], "x")[0].trim_end_matches(".x").to_string()).unwrap_or_else(|| "model".into()))
    }
    /// What the engine writes to one path; `format`: "stl" or "drc".
    async fn written(selection_only: bool, format: &str) -> Result<Vec<u8>, String> {
        let path = format!("/out/part.{format}");
        call("export.stl", json!({"path": path, "selection_only": selection_only, "format": format})).await?;
        read(&path).await
    }
    /// "drc" and "drcs" are the same as Draco files. "stl": the chosen part, or all, in one file; "all": all in one file; "stls": one file for each; "obj": the toolpaths.
    pub fn act(what: &str) {
        let (what, format) = match what { "drc" => ("stl", "drc"), "drcs" => ("stls", "drc"), w => (w, "stl") };
        match what {
            "stl" | "all" => { let only = what == "stl" && with(|a| (0..a.s.parts().len()).any(|i| a.s.chosen(i))); job("Writing the file", async move { save(&written(only, format).await?, &format!("{}.{format}", title())) }) }
            "stls" => job("Writing the files", async move {
                let (chosen, parts, before) = with(|a| {
                    let l = a.s.parts();
                    let mut c: Vec<usize> = (0..l.len()).filter(|&i| a.s.chosen(i)).collect();
                    if c.len() < 2 { c = (0..l.len()).collect(); }
                    let names: Vec<String> = c.iter().map(|&i| l[i]["name"].as_str().unwrap_or("part").to_string()).collect();
                    (c, names, a.s.project["selection"].clone())
                });
                let mut files = vec![];
                for (i, name) in chosen.into_iter().zip(super::names(&parts, format)) {
                    call("selection.set", json!({"items": [{"obj": i, "inst": -1, "vol": -1}]})).await?;
                    files.push((name, written(true, format).await?));
                }
                call("selection.set", json!({"items": before})).await?;
                refresh().await?;
                save(&super::zip(&files), &format!("{} {}.zip", title(), format.to_uppercase()))
            }),
            "obj" => job("Writing the toolpaths", async {
                call("preview.export_obj", json!({"path": "/out/toolpaths.obj"})).await?;
                let mut files = vec![("toolpaths.obj".to_string(), read("/out/toolpaths.obj").await?)];
                if let Ok(m) = read("/out/toolpaths.mtl").await { files.push(("toolpaths.mtl".into(), m)); }
                save(&super::zip(&files), &format!("{} toolpaths.zip", title()))
            }),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_zip_file_others_can_read() {
        assert_eq!(crc(b"123456789"), 0xcbf4_3926);
        assert_eq!(names(&["a.stl".into(), "a".into(), "b/c".into()], "stl"), ["a.stl", "a 2.stl", "b_c.stl"]);
        let z = zip(&[("a.txt".into(), b"hello".to_vec()), ("b.txt".into(), vec![])]);
        let path = std::env::temp_dir().join(format!("oneslicer-zip-{}.zip", std::process::id()));
        std::fs::write(&path, &z).unwrap();
        let r = std::process::Command::new("unzip").arg("-t").arg(&path).output();
        std::fs::remove_file(&path).unwrap();
        if let Ok(r) = r { assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stdout)); }
    }
}
