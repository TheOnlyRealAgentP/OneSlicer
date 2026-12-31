//! Reads ZIP files: their list of contents, and what is in them. For what the person opens, so nothing in it is taken for sound.
fn number(d: &[u8], at: usize, n: usize) -> Option<usize> {
    Some(d.get(at..at + n)?.iter().rev().fold(0, |v, &b| v << 8 | b as usize))
}

/// Where it lies in the ZIP: how it is packed, its size, and its bytes.
pub fn find<'a>(d: &'a [u8], name: &str) -> Option<(usize, usize, &'a [u8])> {
    let mut found = None;
    walk(d, |n, method, size, data| { let here = n == name.as_bytes(); if here { found = data.map(|data| (method, size, data)); } !here });
    found
}
/// Every file of a ZIP, unpacked. Nothing for what is no ZIP, is broken, or holds more than `most` bytes.
pub fn all(d: &[u8], most: usize) -> Option<Vec<(String, Vec<u8>)>> {
    let (mut out, mut left, mut sound) = (vec![], most, true);
    let whole = walk(d, |n, method, size, data| {
        if n.ends_with(b"/") { return true }
        let data = data.and_then(|data| match method { 0 if data.len() <= left => Some(data.to_vec()), 8 if size <= left => miniz_oxide::inflate::decompress_to_vec_with_limit(data, left).ok(), _ => None });
        let Some(data) = data else { sound = false; return false };
        left -= data.len();
        out.push((String::from_utf8_lossy(n).replace('\\', "/"), data));
        true
    });
    (whole.is_some() && sound).then_some(out)
}
/// Goes through the list of contents until `each` says no: (name, how it is packed, size, bytes if they are there). Nothing for a broken list.
fn walk<'a>(d: &'a [u8], mut each: impl FnMut(&'a [u8], usize, usize, Option<&'a [u8]>) -> bool) -> Option<()> {
    // the list of contents is found from the end; a remark of up to 64 KB may follow it
    let end = (d.len().saturating_sub(22 + 65536)..=d.len().checked_sub(22)?).rev().find(|&i| d[i..].starts_with(b"PK\x05\x06"))?;
    let mut at = number(d, end + 16, 4)?;
    for _ in 0..number(d, end + 10, 2)? {
        if !d.get(at..)?.starts_with(b"PK\x01\x02") { return None }
        let (method, packed, size) = (number(d, at + 10, 2)?, number(d, at + 20, 4)?, number(d, at + 24, 4)?);
        let (n, extra, remark, local) = (number(d, at + 28, 2)?, number(d, at + 30, 2)?, number(d, at + 32, 2)?, number(d, at + 42, 4)?);
        let bytes = || { let from = local + 30 + number(d, local + 26, 2)? + number(d, local + 28, 2)?; d.get(from..from.checked_add(packed)?) };
        if !each(d.get(at + 46..at + 46 + n)?, method, size, bytes()) { return Some(()) }
        at += 46 + n + extra + remark;
    }
    Some(())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A ZIP file: every second one packed, the others as they are.
    pub fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
        let (mut out, mut list) = (Vec::new(), Vec::new());
        for (i, (name, data)) in files.iter().enumerate() {
            let body = if i % 2 == 0 { miniz_oxide::deflate::compress_to_vec(data, 6) } else { data.clone() };
            let at = out.len() as u32;
            let head: Vec<u8> = [&20u16.to_le_bytes()[..], &[0; 2], &(if i % 2 == 0 { 8u16 } else { 0 }).to_le_bytes(), &[0; 8], &(body.len() as u32).to_le_bytes(), &(data.len() as u32).to_le_bytes(), &(name.len() as u16).to_le_bytes(), &[0; 2]].concat();
            out.extend([&b"PK\x03\x04"[..], &head, name.as_bytes(), &body].concat());
            list.extend([&b"PK\x01\x02"[..], &20u16.to_le_bytes(), &head, &[0; 10], &at.to_le_bytes(), name.as_bytes()].concat());
        }
        let (at, n, size) = (out.len() as u32, files.len() as u16, list.len() as u32);
        [&out[..], &list, b"PK\x05\x06", &[0; 4], &n.to_le_bytes(), &n.to_le_bytes(), &size.to_le_bytes(), &at.to_le_bytes(), &[0; 2]].concat()
    }
    #[test]
    fn read_back() {
        let l = [("a/b.json".to_string(), b"{}".to_vec()), ("\u{fc}.txt".into(), vec![9; 5000]), ("leer".into(), vec![])];
        let z = zip(&l);
        assert_eq!(all(&z, 6000).unwrap(), l);
        assert_eq!((all(&z, 4000), all(b"PK", 9), all(&z[..z.len() - 30], 6000)), (None, None, None));
        assert_eq!((find(&z, "leer").map(|f| f.1), find(&z, "b")), (Some(0), None));
    }
}
