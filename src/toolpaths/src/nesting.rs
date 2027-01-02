//! How deeply the expressions of a G-code template are nested ("{if layer_z > (2 * (3))}"), or those of a condition ("compatible printers"). The
//! engine's reader (PlaceholderParser) calls itself for every level, so a project or a preset with a hundred thousand brackets in one of them ends the
//! whole program. Nobody writes more than a handful.

/// More levels than this are not read.
pub const MOST: usize = 100;

/// The deepest place of the text: brackets that are open, signs in a row ("---1", "!!x", "not not x"), and conditions within each other.
/// `whole`: all of it is an expression; otherwise only what stands in braces or square brackets.
pub fn deepest(text: &str, whole: bool) -> usize {
    let b = text.as_bytes();
    let (mut most, mut open, mut signs, mut ifs) = (0usize, 0usize, 0usize, 0usize);
    let mut i = 0;
    let least = usize::from(whole);
    let mut braces = least;
    while i < b.len() {
        let c = b[i];
        match c {
            b'{' | b'[' => {
                braces += 1; signs = 0;
                let word: String = text[i + 1..].trim_start().chars().take(6).collect();
                if word.starts_with("if") && !word[2..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') { ifs += 1 }
                if word.starts_with("endif") { ifs = ifs.saturating_sub(1) }
            }
            b'}' | b']' => { braces = braces.saturating_sub(1).max(least); signs = 0; if braces == 0 { open = 0 } }
            _ if braces == 0 => {}
            b'(' => { open += 1 + signs; signs = 0 }
            b')' => { open = open.saturating_sub(1); signs = 0 }
            b'-' | b'!' | b'+' => signs += 1,
            b' ' | b'\t' | b'\r' | b'\n' => {}
            b'n' if text[i..].starts_with("not") && !text[i + 3..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') && (i == 0 || !b[i - 1].is_ascii_alphanumeric() && b[i - 1] != b'_') => { signs += 1; i += 2 }
            _ => signs = 0,
        }
        most = most.max(braces + open + signs + ifs);
        i += 1;
    }
    most
}

/// The same for models of other programs, whose reader (Assimp) calls itself for every level as well: parts within parts in FBX and glTF. Real ones
/// have some dozens, a skeleton perhaps a hundred.
pub const MOST_PARTS: usize = 256;

/// The deepest place of an FBX or glTF file; other files: 0. What can't be understood counts as 0, Assimp says what is wrong with it.
pub fn deepest_model(data: &[u8]) -> usize {
    if data.starts_with(b"Kaydara FBX Binary") { return fbx_records(data) }
    if data.starts_with(b"glTF") {
        let n = data.get(12..16).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
        return gltf(data.get(20..(20usize).saturating_add(n).min(data.len())).unwrap_or(&[]));
    }
    let head = &data[..data.len().min(4096)];
    let has = |w: &[u8]| head.windows(w.len()).any(|x| x == w);
    if data.trim_ascii_start().starts_with(b"{") { return gltf(data) }
    if has(b"FBX") || has(b"FBXHeaderExtension") { return braces(data) }
    0
}

/// FBX as text: blocks in braces
fn braces(data: &[u8]) -> usize {
    let (mut most, mut open, mut quoted) = (0usize, 0usize, false);
    for c in data { match c { b'"' => quoted = !quoted, b'{' if !quoted => { open += 1; most = most.max(open) } b'}' if !quoted => open = open.saturating_sub(1), _ => {} } }
    most
}

/// FBX in binary: a record says where it ends, and may hold others before that
fn fbx_records(d: &[u8]) -> usize {
    let n4 = |i: usize| d.get(i..i + 4).map(|b| u64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])));
    let n8 = |i: usize| d.get(i..i + 8).map(|b| u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]));
    let wide = n4(23).is_some_and(|v| v >= 7500);
    let number = |i: usize| if wide { n8(i) } else { n4(i) };
    let step = if wide { 8 } else { 4 };
    let (mut at, mut ends, mut most) = (27usize, vec![d.len()], 0usize);
    // at most one record for each byte of its head: it ends
    while let Some(&end) = ends.last() {
        let Some((stop, _, list)) = number(at).zip(number(at + step)).zip(number(at + 2 * step)).map(|((a, b), c)| (a, b, c)) else { break };
        let (stop, list) = (usize::try_from(stop).unwrap_or(usize::MAX), usize::try_from(list).unwrap_or(usize::MAX));
        let name = d.get(at + 3 * step).copied().unwrap_or(0) as usize;
        let inner = (at + 3 * step + 1 + name).saturating_add(list);
        if stop == 0 || stop <= at || stop > end || inner > stop { ends.pop(); at = end; if at >= d.len() { break } continue }
        if inner < stop { ends.push(stop); most = most.max(ends.len() - 1); at = inner } else { at = stop }
        if most > 1_000_000 { break }
    }
    most
}

/// glTF: brackets within each other, and the chain of parts ("nodes" that name their "children"). Going in a circle is endless.
fn gltf(d: &[u8]) -> usize {
    let (mut most, mut i) = (0usize, 0usize);
    // what is open: for an object its key that is being read, for a list the number of its entry
    enum Open { Object(Vec<u8>), List(usize) }
    let mut open: Vec<Open> = vec![];
    let mut children: Vec<Vec<u32>> = vec![];
    let mut key_next = false;
    while i < d.len() {
        match d[i] {
            b'"' => {
                let from = i + 1; i = from;
                while i < d.len() && d[i] != b'"' { if d[i] == b'\\' { i += 1 } i += 1 }
                if let (true, Some(Open::Object(k))) = (key_next, open.last_mut()) { *k = d[from..i.min(d.len())].iter().copied().take(64).collect(); key_next = false }
            }
            b'{' => { open.push(Open::Object(vec![])); key_next = true }
            b'[' => open.push(Open::List(0)),
            b'}' | b']' => { open.pop(); key_next = false }
            b',' => match open.last_mut() { Some(Open::Object(_)) => key_next = true, Some(Open::List(n)) => *n += 1, None => {} },
            // {"nodes": [ .., {"children": [5, 6]} ]}
            b'0'..=b'9' => {
                let from = i; while i + 1 < d.len() && d[i + 1].is_ascii_digit() { i += 1 }
                if let [Open::Object(a), Open::List(n), Open::Object(b), Open::List(_)] = &open[..] && a == b"nodes" && b == b"children" {
                    if children.len() <= *n { children.resize(*n + 1, vec![]) }
                    if let Some(v) = std::str::from_utf8(&d[from..=i]).ok().and_then(|t| t.parse().ok()) { children[*n].push(v) }
                }
            }
            _ => {}
        }
        most = most.max(open.len());
        i += 1;
    }
    most.max(chain(&children))
}
fn chain(children: &[Vec<u32>]) -> usize {
    // 0: not seen, 1: on the way, else its depth + 2
    let mut depth = vec![0usize; children.len()];
    let mut most = 0;
    for start in 0..children.len() {
        let mut way = vec![(start, 0usize)];
        while let Some(&mut (n, ref mut next)) = way.last_mut() {
            if *next == 0 { if depth[n] > 1 { way.pop(); continue } depth[n] = 1 }
            if let Some(&c) = children[n].get(*next) {
                *next += 1;
                let c = c as usize;
                if c < children.len() { match depth[c] { 0 => way.push((c, 0)), 1 => return usize::MAX, _ => {} } }
            } else {
                depth[n] = 3 + children[n].iter().filter_map(|c| depth.get(*c as usize)).map(|d| d.saturating_sub(2)).max().unwrap_or(0);
                most = most.max(depth[n] - 2);
                way.pop();
            }
        }
    }
    most
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_people_write() {
        assert_eq!(deepest("", false), 0);
        assert_eq!(deepest("G1 X10 Y(comment) ((((\nM104 S200", false), 0);
        assert!(deepest("M104 S{nozzle_temperature[initial_extruder]}", false) <= 2);
        let t = "{if layer_z > 0.3 and (filament_type[0] == \"PLA\" or not (x - -1 > 2))}\n{if a}G4{elsif b}G5{else}G6{endif}\n{endif}\n".repeat(200);
        assert!(deepest(&t, false) < 8, "{}", deepest(&t, false));
        // names that only begin like the words
        assert!(deepest(&"{iffy}{notes}{note - 1}{endiff}".repeat(500), false) < 4);
    }

    #[test]
    fn what_ends_programs() {
        let n = 100_000;
        for t in [format!("{{{}1{}}}", "(".repeat(n), ")".repeat(n)), format!("{{{}1}}", "-".repeat(n)), format!("{{{}1}}", "- ".repeat(n)), format!("{{{}true}}", "!".repeat(n)), format!("{{{}true}}", "not ".repeat(n)),
            format!("{{{}true}}", "!(-(".repeat(n)), "{if 1}".repeat(n), "{ if 1 } x ".repeat(n), "{".repeat(n), "[".repeat(n)] {
            assert!(deepest(&t, false) >= n, "{}", &t[..20]);
        }
        // a condition has no braces around it
        for t in [format!("{}1==1{}", "(".repeat(n), ")".repeat(n)), format!("{}true", "not ".repeat(n)), format!("x[{}1", "-".repeat(n))] { assert!(deepest(&t, true) >= n && deepest(&t, false) < n + 3); }
        assert!(deepest("printer_notes=~/.*PRINTER_VENDOR_(X).*/ and nozzle_diameter[0]==0.4 and (a or (b))]]", true) < 7);
        // letters of more than one byte, and brackets that don't fit together
        assert!(deepest("{\u{e4}\u{1f600}(}))){endif}{endif}", false) < 5);
    }

    #[test]
    fn models_of_other_programs() {
        let n = 50_000;
        let glb = |j: String| { let mut v = b"glTF\x02\0\0\0".to_vec(); v.extend((20 + j.len() as u32).to_le_bytes()); v.extend((j.len() as u32).to_le_bytes()); v.extend(b"JSON"); v.extend(j.as_bytes()); v };
        let tree = |c: &str| format!(r#"{{"asset":{{"generator":"a \"{{[ b"}},"nodes":[{c}],"scenes":[{{"nodes":[0]}}]}}"#);
        // a small one: 0 has 1 and 2, 2 has 3
        let small = tree(r#"{"name":"x","children":[1,2]},{"mesh":0},{"children":[3],"translation":[1,2,3.5]},{}"#);
        assert_eq!((chain(&[vec![1, 2], vec![], vec![3], vec![]]), deepest_model(small.as_bytes()), deepest_model(&glb(small.clone()))), (3, 4, 4));
        let long = tree(&(0..n).map(|i| format!(r#"{{"children":[{}]}}"#, i + 1)).collect::<Vec<_>>().join(","));
        assert!(deepest_model(&glb(long)) >= n);
        assert_eq!(deepest_model(tree(r#"{"children":[1]},{"children":[0]}"#).as_bytes()), usize::MAX);
        assert!(deepest_model(format!(r#"{{"extras":{}{}}}"#, "[".repeat(n), "]".repeat(n)).as_bytes()) > n);
        // FBX, as text and in binary
        assert!(deepest_model(format!("; FBX 7.4.0 project file\n{}{}", "A: {\n".repeat(n), "}\n".repeat(n)).as_bytes()) == n);
        assert_eq!(deepest_model(b"; FBX 7.4.0 project file\nA: \"{{{{\" {\nB: {\n}\n}\n"), 2);
        let mut b = b"Kaydara FBX Binary  \0\x1a\0".to_vec(); b.extend(7400u32.to_le_bytes());
        let end = (27 + 14 * n) as u32; for _ in 0..n { b.extend(end.to_le_bytes()); b.extend(0u32.to_le_bytes()); b.extend(0u32.to_le_bytes()); b.extend([1, b'A']) }
        assert!(deepest_model(&b) >= n - 1, "{}", deepest_model(&b));
        // nothing of that, and cut off anywhere
        assert_eq!((deepest_model(b""), deepest_model(b"solid x"), deepest_model(b"glTF"), deepest_model(b"Kaydara FBX Binary")), (0, 0, 0, 0));
        for cut in 0..small.len() { deepest_model(&small.as_bytes()[..cut]); deepest_model(&b[..cut]); }
    }
}
