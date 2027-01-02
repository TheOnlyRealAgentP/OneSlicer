//! Large STEP files in pieces. Each piece is a complete file of its own: the same header, products, places and units, and some of the bodies. Whoever reads
//! STEP can so read several at the same time, and has to hold only those in memory. Only the text is looked at here (ISO 10303-21), nothing is computed.

use std::collections::HashMap;

/// What is a body, or a surface that stands for one.
const BODIES: [&[u8]; 9] = [
    b"MANIFOLD_SOLID_BREP", b"BREP_WITH_VOIDS", b"FACETED_BREP", b"SHELL_BASED_SURFACE_MODEL", b"FACE_BASED_SURFACE_MODEL", b"TESSELLATED_SOLID", b"TESSELLATED_SHELL", b"TRIANGULATED_FACE_SET", b"COMPLEX_TRIANGULATED_FACE_SET",
];
/// Colors, layers and the like hang on the bodies; nobody here asks for them.
const LOOKS: [&[u8]; 6] = [b"STYLED_ITEM", b"OVER_RIDING_STYLED_ITEM", b"PRESENTATION_LAYER_ASSIGNMENT", b"MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION", b"DRAUGHTING_MODEL", b"INVISIBILITY"];

const NONE: u32 = u32::MAX;
/// Belongs to several bodies.
const SHARED: u32 = u32::MAX - 1;

#[derive(Clone, Copy)]
struct Entity {
    id: u32,
    /// where its text begins, and how long it is with the semicolon
    from: u64,
    len: u32,
    /// its references in `refs`
    first: u32,
    count: u32,
    kind: Kind,
}
/// How the first product of a piece hangs together with the last one of the piece before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum GoesOn {
    No = 0,
    /// one shape with many bodies: they are one thing
    OneShape = 1,
    /// bodies with a shape each, tied together: each is a part by itself
    Tied = 2,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Body,
    Look,
    /// says that two shapes are the same product
    Tie,
    Other,
}

/// A file that can be had in pieces.
pub struct Pieces {
    text: Vec<u8>,
    /// where the entities begin and end: what is before and after goes into every piece
    data: (usize, usize),
    all: Vec<Entity>,
    refs: Vec<u32>,
    /// the body each entity belongs to, NONE: to none, SHARED: to several
    owner: Vec<u32>,
    /// the bodies of each piece, by their place in `all`; whether and how the last product of the piece before goes on in it
    pieces: Vec<(Vec<u32>, GoesOn)>,
    /// the entities that can lose something, in an order in which each comes after those it refers to
    shaky: Vec<u32>,
}

/// Reads one entity after the other. Strings and comments are skipped over, whatever is in them.
struct Scan<'a> {
    text: &'a [u8],
    at: usize,
}
impl Scan<'_> {
    fn peek(&self) -> u8 {
        self.text.get(self.at).copied().unwrap_or(0)
    }
    fn space(&mut self) {
        loop {
            while self.peek().is_ascii_whitespace() { self.at += 1 }
            if !self.text[self.at.min(self.text.len())..].starts_with(b"/*") { return }
            self.at = find(self.text, self.at + 2, b"*/").map_or(self.text.len(), |e| e + 2);
        }
    }
    fn number(&mut self) -> Option<u32> {
        let from = self.at;
        let mut n = 0u32;
        while self.peek().is_ascii_digit() {
            n = n.checked_mul(10)?.checked_add(u32::from(self.peek() - b'0'))?;
            self.at += 1;
        }
        (self.at > from && n < SHARED).then_some(n)
    }
    fn word(&mut self) -> &[u8] {
        let from = self.at;
        while self.peek().is_ascii_alphanumeric() || self.peek() == b'_' { self.at += 1 }
        &self.text[from..self.at]
    }
    /// Over a string, a comment or one character. False at the end.
    fn step(&mut self) -> bool {
        match self.peek() {
            b'\'' => {
                // (two quotes inside of a string are one: that looks like the end and the beginning of another one, and comes to the same)
                let Some(e) = find(self.text, self.at + 1, b"'") else { return false };
                self.at = e + 1;
            }
            b'/' if self.text[self.at..].starts_with(b"/*") => self.space(),
            0 => return false,
            _ => self.at += 1,
        }
        true
    }
}
fn find(text: &[u8], from: usize, what: &[u8]) -> Option<usize> {
    let text = text.get(from..)?;
    text.windows(what.len()).position(|w| w == what).map(|p| p + from)
}
fn is(list: &[&[u8]], name: &[u8]) -> bool {
    list.iter().any(|l| l.eq_ignore_ascii_case(name))
}

impl Pieces {
    /// Pieces of about `most` bytes. None when there is nothing to split, or when the file is not as the norm says: then it is read as a whole, and who
    /// reads it knows better what is wrong with it.
    pub fn of(text: Vec<u8>, most: usize) -> Option<Pieces> {
        let (first, end, all, refs) = Self::entities(&text, most)?;
        Self::split(text, (first, end), all, refs, most)
    }
    /// Where they begin and end, and what there is.
    #[allow(clippy::type_complexity)]
    fn entities(text: &[u8], most: usize) -> Option<(usize, usize, Vec<Entity>, Vec<u32>)> {
        if text.len() <= most { return None }
        let mut s = Scan { text, at: 0 };
        // the word that begins the data, outside of strings
        let begin = loop {
            s.space();
            if s.peek().is_ascii_alphabetic() {
                if s.word().eq_ignore_ascii_case(b"DATA") { break s.at }
            } else if !s.step() {
                return None;
            }
        };
        // (newer files can say something about each of several parts)
        s.space();
        if s.peek() != b';' { return None }
        s.at = begin + 1;
        let first = loop { s.space(); if s.peek() == b'#' { break s.at } else if s.peek() == b';' { s.at += 1 } else { return None } };
        let (mut all, mut refs): (Vec<Entity>, Vec<u32>) = (Vec::with_capacity(text.len() / 60), Vec::with_capacity(text.len() / 30));
        let end = loop {
            s.space();
            if s.peek() != b'#' { break s.at }
            let from = s.at;
            s.at += 1;
            let id = s.number()?;
            s.space();
            if s.peek() != b'=' { return None }
            s.at += 1;
            s.space();
            let mut kind = Kind::Other;
            if s.peek() == b'(' {
                // several names at once
                let here = s.at;
                let mut depth = 0;
                loop {
                    match s.peek() {
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        b';' => return None,
                        c if depth == 1 && c.is_ascii_alphabetic() => {
                            let w = s.word();
                            if is(&BODIES, w) { kind = Kind::Body } else if is(&LOOKS, w) && kind == Kind::Other { kind = Kind::Look }
                            continue;
                        }
                        _ => {}
                    }
                    if depth == 0 { break }
                    if !s.step() { return None }
                }
                s.at = here;
            } else {
                let w = s.word();
                // (among others it is the place of a part in an assembly, and that is no tie)
                if is(&BODIES, w) { kind = Kind::Body } else if is(&LOOKS, w) { kind = Kind::Look } else if w.eq_ignore_ascii_case(b"SHAPE_REPRESENTATION_RELATIONSHIP") { kind = Kind::Tie }
            }
            let (before, mut depth) = (refs.len(), 0);
            loop {
                match s.peek() {
                    b';' => break,
                    b'#' => { s.at += 1; refs.push(s.number()?); continue }
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    _ => {}
                }
                if depth < 0 || !s.step() { return None }
            }
            if depth != 0 { return None }
            s.at += 1;
            all.push(Entity { id, from: from as u64, len: u32::try_from(s.at - from).ok()?, first: u32::try_from(before).ok()?, count: (refs.len() - before) as u32, kind });
        };
        // one part only, and it ends as it should
        if !text[end..].get(..6)?.eq_ignore_ascii_case(b"ENDSEC") || find(text, end, b"DATA;").is_some() { return None }
        Some((first, end, all, refs))
    }

    fn split(text: Vec<u8>, data: (usize, usize), all: Vec<Entity>, mut refs: Vec<u32>, most: usize) -> Option<Pieces> {
        // from numbers to places. A number that is given twice, or that leads nowhere: the file is damaged, and what it means is not for us to say
        let highest = all.iter().map(|e| e.id).max()? as usize;
        let places: Box<dyn Fn(u32) -> u32> = if highest < 8 * all.len() + 1024 {
            let mut l = vec![NONE; highest + 1];
            for (i, e) in all.iter().enumerate() { if std::mem::replace(&mut l[e.id as usize], i as u32) != NONE { return None } }
            Box::new(move |id| l.get(id as usize).copied().unwrap_or(NONE))
        } else {
            let l: HashMap<u32, u32> = all.iter().enumerate().map(|(i, e)| (e.id, i as u32)).collect();
            if l.len() != all.len() { return None }
            Box::new(move |id| l.get(&id).copied().unwrap_or(NONE))
        };
        for r in &mut refs { *r = places(*r); if *r == NONE { return None } }
        drop(places);
        let of = |e: u32| { let e = &all[e as usize]; refs[e.first as usize..(e.first + e.count) as usize].iter().copied().filter(|r| *r != NONE) };
        let bodies: Vec<u32> = (0..all.len() as u32).filter(|&e| all[e as usize].kind == Kind::Body).collect();
        if bodies.len() < 2 { return None }
        // what each body is made of, and how much text that is
        let mut owner = vec![NONE; all.len()];
        let mut size = vec![0usize; bodies.len()];
        let mut stack = Vec::new();
        for (k, &b) in bodies.iter().enumerate() {
            stack.push((b, k as u32));
            while let Some((e, k)) = stack.pop() {
                let now = owner[e as usize];
                if now == k || now == SHARED { continue }
                let new = if now == NONE { k } else { SHARED };
                if now != NONE && now != SHARED { size[now as usize] = size[now as usize].saturating_sub(all[e as usize].len as usize) }
                if new != SHARED { size[new as usize] += all[e as usize].len as usize }
                owner[e as usize] = new;
                stack.extend(of(e).map(|r| (r, new)));
            }
        }
        // a body inside another one is none of its own
        if bodies.iter().enumerate().any(|(k, &b)| owner[b as usize] != k as u32) { return None }
        // who holds each body: the bodies of one product stay together, unless there are too many of them
        let mut holder = vec![NONE; bodies.len()];
        for e in 0..all.len() as u32 {
            if owner[e as usize] == NONE && all[e as usize].kind != Kind::Look {
                for r in of(e) { if let Ok(k) = bodies.binary_search(&r) && holder[k] == NONE { holder[k] = e } }
            }
        }
        // some programs give each body of a product a shape of its own and tie them together
        let mut tied: HashMap<u32, u32> = HashMap::new();
        fn first(tied: &HashMap<u32, u32>, mut e: u32) -> u32 { while let Some(n) = tied.get(&e) { e = *n } e }
        for e in all.iter().filter(|e| e.kind == Kind::Tie) {
            let mut two = refs[e.first as usize..(e.first + e.count) as usize].iter().filter(|r| **r != NONE).map(|r| first(&tied, *r));
            if let (Some(a), Some(b)) = (two.next(), two.next()) && a != b { tied.insert(a.max(b), a.min(b)); }
        }
        let mut groups: Vec<Vec<u32>> = Vec::new();
        let mut number: HashMap<u32, usize> = HashMap::new();
        for (k, h) in holder.iter().enumerate() {
            let g = if *h == NONE { groups.len() } else { *number.entry(first(&tied, *h)).or_insert(groups.len()) };
            if g == groups.len() { groups.push(Vec::new()) }
            groups[g].push(k as u32);
        }
        let mut pieces: Vec<(Vec<u32>, GoesOn)> = Vec::new();
        let mut room = 0usize;
        for g in groups {
            let whole: usize = g.iter().map(|k| size[*k as usize]).sum();
            let how = if g.iter().all(|k| holder[*k as usize] == holder[g[0] as usize]) { GoesOn::OneShape } else { GoesOn::Tied };
            if whole > room { pieces.push((Vec::new(), GoesOn::No)); room = most }
            for (i, k) in g.iter().enumerate() {
                let s = size[*k as usize];
                if s > room && pieces.last().is_some_and(|p| !p.0.is_empty()) { pieces.push((Vec::new(), if i > 0 { how } else { GoesOn::No })); room = most }
                room = room.saturating_sub(s);
                if let Some(p) = pieces.last_mut() { p.0.push(*k) }
            }
        }
        if pieces.len() < 2 { return None }
        // What refers to something of a body, or to something that does so itself. The others are the same in every piece.
        let mut state = vec![0u8; all.len()];   // 1: on the way, 2: stays as it is, 3: can lose something
        let mut shaky = Vec::new();
        for s in 0..all.len() as u32 {
            if owner[s as usize] != NONE || state[s as usize] != 0 { continue }
            let mut way = vec![(s, 0u32)];
            state[s as usize] = 1;
            while let Some((e, i)) = way.pop() {
                let x = &all[e as usize];
                if i < x.count {
                    way.push((e, i + 1));
                    let r = refs[(x.first + i) as usize];
                    if r != NONE && owner[r as usize] == NONE && state[r as usize] == 0 { state[r as usize] = 1; way.push((r, 0)) }
                    // in a circle nobody can say what comes first
                    else if r != NONE && owner[r as usize] == NONE && state[r as usize] == 1 { return None }
                    continue;
                }
                let loses = x.kind == Kind::Look || of(e).any(|r| owner[r as usize] < SHARED || state[r as usize] == 3);
                state[e as usize] = if loses { 3 } else { 2 };
                if loses { shaky.push(e) }
            }
        }
        Some(Pieces { text, data, all, refs, owner, pieces, shaky })
    }

    pub fn len(&self) -> usize {
        self.pieces.len()
    }
    /// How many bodies are in a piece.
    pub fn bodies(&self, piece: usize) -> usize {
        self.pieces.get(piece).map_or(0, |p| p.0.len())
    }
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }
    /// The first product in this piece is the last one of the piece before: it had too many bodies for one.
    pub fn goes_on(&self, piece: usize) -> GoesOn {
        self.pieces.get(piece).map_or(GoesOn::No, |p| p.1)
    }

    /// One piece as the text of a file.
    pub fn piece(&self, piece: usize) -> Vec<u8> {
        let Some((bodies, _)) = self.pieces.get(piece) else { return Vec::new() };
        let mut here = vec![false; self.pieces.iter().flat_map(|p| &p.0).count()];
        bodies.iter().for_each(|b| here[*b as usize] = true);
        // what is left of those that can lose something: None: as it is, Some(text): this, and nothing at all when it is empty
        let mut left: HashMap<u32, Option<Vec<u8>>> = HashMap::with_capacity(self.shaky.len());
        for &e in &self.shaky {
            let x = &self.all[e as usize];
            let gone = |r: u32| r != NONE && match self.owner[r as usize] { NONE => left.get(&r).is_some_and(|l| l.as_ref().is_some_and(Vec::is_empty)), SHARED => false, k => !here[k as usize] };
            let refs = &self.refs[x.first as usize..(x.first + x.count) as usize];
            let now = if x.kind == Kind::Look { Some(Vec::new()) } else if refs.iter().any(|r| gone(*r)) { Some(without(self.words(x), refs, &gone).unwrap_or_default()) } else { None };
            left.insert(e, now);
        }
        let mut out = Vec::with_capacity(self.text.len() / self.pieces.len() * 5 / 4 + self.data.0);
        out.extend_from_slice(&self.text[..self.data.0]);
        for (e, x) in self.all.iter().enumerate() {
            match self.owner[e] {
                NONE => match left.get(&(e as u32)) {
                    Some(Some(t)) if t.is_empty() => continue,
                    Some(Some(t)) => out.extend_from_slice(t),
                    _ => out.extend_from_slice(self.words(x)),
                },
                SHARED => out.extend_from_slice(self.words(x)),
                k if here[k as usize] => out.extend_from_slice(self.words(x)),
                _ => continue,
            }
            out.push(b'\n');
        }
        out.extend_from_slice(&self.text[self.data.1..]);
        out
    }
    fn words(&self, x: &Entity) -> &[u8] {
        &self.text[x.from as usize..x.from as usize + x.len as usize]
    }
}

/// An entity without what is gone. In a list one is left out; what has to be there can't be, and then nothing is left of the entity, nor when a list loses
/// all it had.
fn without(text: &[u8], refs: &[u32], gone: &dyn Fn(u32) -> bool) -> Option<Vec<u8>> {
    let mut s = Scan { text, at: 0 };
    while s.peek() != b'=' { s.at += 1 }
    s.at += 1;
    s.space();
    // the depth at which the values of the entity are themselves; with several names there is a bracket around all
    let own = if s.peek() == b'(' { 2 } else { 1 };
    let mut out = text[..s.at].to_vec();
    let mut next = refs.iter();
    // for each open bracket where it began in `out`, and how many things in it were kept and lost
    let mut open: Vec<(usize, usize)> = Vec::new();
    let mut comma = false;
    while s.at < text.len() {
        match s.peek() {
            b'(' => { open.push((0, 0)); out.push(b'('); s.at += 1; comma = false }
            b')' => {
                let (kept, lost) = open.pop()?;
                if lost > 0 && kept == 0 { return None }
                out.push(b')');
                s.at += 1;
                comma = false;
                if let Some(o) = open.last_mut() { o.0 += 1 }
            }
            b',' => { s.at += 1; comma = true; if open.len() <= own || open.last().is_some_and(|o| o.0 > 0) { out.push(b',') } else { comma = false } }
            b'#' if text.get(s.at + 1).is_some_and(u8::is_ascii_digit) => {
                let from = s.at;
                s.at += 1;
                s.number()?;
                if gone(*next.next()?) {
                    if open.len() <= own { return None }
                    open.last_mut()?.1 += 1;
                    // with the comma before it; the one behind it is not written when it was the first
                    if comma && out.last() == Some(&b',') { out.pop(); }
                } else {
                    out.extend_from_slice(&text[from..s.at]);
                    if let Some(o) = open.last_mut() { o.0 += 1 }
                }
                comma = false;
            }
            // (spaces and comments mean nothing, and would stand between a comma and what comes after it)
            c if c.is_ascii_whitespace() || text[s.at..].starts_with(b"/*") => s.space(),
            _ => {
                let from = s.at;
                if !s.step() { return None }
                out.extend_from_slice(&text[from..s.at]);
                if let Some(o) = open.last_mut() { o.0 += 1; comma = false }
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two products with a body each, one with three, colors on some, and words that look like something else.
    fn file() -> String {
        let mut l: Vec<String> = Vec::new();
        let mut e = |s: String| { l.push(s); l.len() };
        let ctx = e("APPLICATION_CONTEXT('it''s; #7 (a) /* no comment */')".into());
        let unit = e("( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) )".into());
        let frame = e(format!("( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNIT_ASSIGNED_CONTEXT((#{unit})) REPRESENTATION_CONTEXT('a','3D') )"));
        let zero = e("CARTESIAN_POINT('',(0.,0.,0.))".into());
        let axis = e(format!("AXIS2_PLACEMENT_3D('',#{zero},$,$)"));
        let style = e("PRESENTATION_STYLE_ASSIGNMENT(())".into());
        let (mut styled, mut reps) = (Vec::new(), Vec::new());
        for (name, count) in [("one", 1), ("three", 3), ("last", 1)] {
            let mut bodies = Vec::new();
            for k in 0..count {
                let p = e(format!("CARTESIAN_POINT('{}',({k}.,1.E1,2.))", "x".repeat(300)));
                let v = e(format!("VERTEX_POINT('',#{p})"));
                let f = e(format!("ADVANCED_FACE('',(#{v},#{zero}),#{v},.T.)"));
                let s = e(format!("CLOSED_SHELL('',(#{f}))"));
                let b = e(format!("MANIFOLD_SOLID_BREP('{name} {k}',#{s})"));
                styled.push(e(format!("STYLED_ITEM('',(#{style}),#{b})")));
                styled.push(e(format!("STYLED_ITEM('',(#{style}),#{f})")));
                bodies.push(b);
            }
            let list = bodies.iter().map(|b| format!("#{b}")).collect::<Vec<_>>().join(", ");
            let rep = e(format!("ADVANCED_BREP_SHAPE_REPRESENTATION('{name}',(#{axis}, {list}),#{frame})"));
            let product = e(format!("PRODUCT('{name}','{name}','',(#{ctx}))"));
            reps.push(e(format!("SHAPE_DEFINITION_REPRESENTATION(#{product},#{rep})")));
        }
        let list = styled.iter().map(|b| format!("#{b}")).collect::<Vec<_>>().join(",");
        let looks = e(format!("MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION('',({list}),#{frame})"));
        e(format!("PROPERTY('',#{looks})"));
        let body: String = l.iter().enumerate().map(|(i, s)| format!("#{}={s};{}", i + 1, if i % 3 == 0 { "\r\n" } else { "\n/* DATA; */" })).collect();
        format!("ISO-10303-21;\nHEADER;\nFILE_NAME('DATA; x','');\nENDSEC;\nDATA;\n{body}ENDSEC;\nEND-ISO-10303-21;\n")
    }
    /// Every reference leads somewhere, nothing is there twice.
    fn sound(text: &[u8]) -> (usize, usize) {
        let p = Pieces::read(text);
        let ids: std::collections::HashSet<u32> = p.0.iter().map(|e| e.id).collect();
        assert_eq!(ids.len(), p.0.len());
        for r in &p.1 { assert!(ids.contains(r), "#{r} is missing in\n{}", String::from_utf8_lossy(text)) }
        (p.0.len(), p.0.iter().filter(|e| e.kind == Kind::Body).count())
    }
    impl Pieces {
        /// (the entities and references of a text, for the tests)
        fn read(text: &[u8]) -> (Vec<Entity>, Vec<u32>) {
            let long = [text, &vec![b' '; 64]].concat();
            let mut s = Scan { text: &long, at: find(text, 0, b"\nDATA;").unwrap() + 6 };
            let (mut all, mut refs) = (Vec::new(), Vec::new());
            loop {
                s.space();
                if s.peek() != b'#' { break }
                s.at += 1;
                let id = s.number().unwrap();
                while s.peek() != b'=' { s.at += 1 }
                s.at += 1;
                s.space();
                let kind = if is(&BODIES, s.word()) { Kind::Body } else { Kind::Other };
                while s.peek() != b';' { if s.peek() == b'#' { s.at += 1; refs.push(s.number().unwrap()) } else { assert!(s.step()) } }
                s.at += 1;
                all.push(Entity { id, from: 0, len: 0, first: 0, count: 0, kind });
            }
            // nothing was left behind in a list
            let bare: String = String::from_utf8_lossy(text).chars().filter(|c| !c.is_whitespace()).collect();
            assert!(!["(,", ",,", ",)"].iter().any(|x| bare.contains(x)), "{bare}");
            assert!(text[s.at..].starts_with(b"ENDSEC;\nEND-ISO-10303-21;"), "{}", String::from_utf8_lossy(&text[s.at..]));
            (all, refs)
        }
    }

    #[test]
    fn each_piece_is_a_file_of_its_own() {
        let t = file();
        let p = Pieces::of(t.clone().into_bytes(), 900).unwrap();
        assert!(p.len() > 2);
        let mut bodies = 0;
        for i in 0..p.len() {
            let x = p.piece(i);
            bodies += sound(&x).1;
            let x = String::from_utf8(x).unwrap();
            assert!(x.contains("it''s; #7 (a) /* no comment */") && x.contains("FILE_NAME('DATA; x','');") && x.contains("SI_UNIT(.MILLI.,.METRE.)"));
            assert!(!x.contains("STYLED_ITEM") && !x.contains("PROPERTY"), "colors and what hangs on them stay away");
        }
        assert_eq!(bodies, 5, "each body once");
        // the product with three bodies is in several pieces, and says so; the others are whole
        assert!((1..p.len()).any(|i| p.goes_on(i) == GoesOn::OneShape) && p.goes_on(0) == GoesOn::No);
        assert_eq!((0..p.len()).filter(|i| p.goes_on(*i) != GoesOn::No).count(), 1 + p.len() - 4, "{}", p.len());
        // in large pieces it stays together
        let p = Pieces::of(t.clone().into_bytes(), 1700).unwrap();
        assert!((0..p.len()).all(|i| p.goes_on(i) == GoesOn::No), "{}", p.len());
    }
    /// A product whose bodies have a shape each stays together like one whose shape has them all.
    #[test]
    fn bodies_that_are_tied_together() {
        let mut t = String::from("ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=SHAPE_REPRESENTATION('all',(#2),#3);\n#2=AXIS('');\n#3=CONTEXT();\n");
        for k in 0..6 {
            let n = 10 * (k + 1);
            t += &format!("#{n}=CARTESIAN_POINT('{}',(0.,0.,0.));\n#{}=MANIFOLD_SOLID_BREP('{k}',#{n});\n#{}=ADVANCED_BREP_SHAPE_REPRESENTATION('',(#2,#{}),#3);\n", "y".repeat(200), n + 1, n + 2, n + 1);
            if k < 4 { t += &format!("#{}=SHAPE_REPRESENTATION_RELATIONSHIP('','',#{},#1);\n", n + 3, n + 2) }
        }
        t += "ENDSEC;\nEND-ISO-10303-21;\n";
        let p = Pieces::of(t.clone().into_bytes(), 1100).unwrap();
        let bodies = |i: usize| sound(&p.piece(i)).1;
        assert_eq!((p.len(), bodies(0), bodies(1)), (2, 4, 2));
        // too large for one piece: then it goes on, and says so
        let p = Pieces::of(t.clone().into_bytes(), 600).unwrap();
        assert!(p.len() > 2 && p.goes_on(1) == GoesOn::Tied && p.goes_on(0) == GoesOn::No && p.goes_on(p.len() - 1) == GoesOn::No, "{}", p.len());
    }
    #[test]
    fn what_is_left_of_an_entity() {
        let t = |s: &str, lost: &[u32]| {
            let mut refs = Vec::new();
            let mut i = Scan { text: s.as_bytes(), at: s.find('=').unwrap() };
            while i.at < s.len() { if i.peek() == b'#' { i.at += 1; refs.push(i.number().unwrap()) } else if !i.step() { break } }
            without(s.as_bytes(), &refs, &|r| lost.contains(&r)).map(|t| String::from_utf8(t).unwrap())
        };
        assert_eq!(t("#1=A('#2',(#2,#3,#4),#5);", &[2]).as_deref(), Some("#1=A('#2',(#3,#4),#5);"));
        assert_eq!(t("#1=A('',(#2,#3,#4),#5);", &[3]).as_deref(), Some("#1=A('',(#2,#4),#5);"));
        assert_eq!(t("#1=A('',(#2,#3,#4),#5);", &[3, 4]).as_deref(), Some("#1=A('',(#2),#5);"));
        assert_eq!(t("#1=A('',(#2,#3,#4),#5);", &[2, 3]).as_deref(), Some("#1=A('',(#4),#5);"));
        assert_eq!(t("#1=A('',(#2,#3),$,#5);", &[2, 3]), None, "a list that lost all it had");
        assert_eq!(t("#1=A('',(#2,#3),#5);", &[5]), None, "what has to be there");
        assert_eq!(t("#1=A((),(#2,#3),#5);", &[2]).as_deref(), Some("#1=A((),(#3),#5);"));
        assert_eq!(t("#1=( A((#2,#3)) B(*,#4) );", &[3]).as_deref(), Some("#1=(A((#2))B(*,#4));"));
        // many programs write their lists with spaces, and some with lines and comments in between
        assert_eq!(t("#1=A('a, b',(#2, #3, #4), #5);", &[3]).as_deref(), Some("#1=A('a, b',(#2,#4),#5);"));
        assert_eq!(t("#1=A('',(#2, #3, #4), #5);", &[3, 4]).as_deref(), Some("#1=A('',(#2),#5);"));
        assert_eq!(t("#1=A('',( #2, #3 , #4 ), #5);", &[2, 3]).as_deref(), Some("#1=A('',(#4),#5);"));
        assert_eq!(t("#1=A('',(/* #9, */ #2,\r\n #3,/* x */#4),#5);", &[2]).as_deref(), Some("#1=A('',(#3,#4),#5);"));
        assert_eq!(t("#1=A('',( #2 , /* */ #3 ), #5);", &[2, 3]), None);
        assert_eq!(t("#1=A((1., -2.E-3, .T., $), (#2, $, #3));", &[2]).as_deref(), Some("#1=A((1.,-2.E-3,.T.,$),($,#3));"));
        assert_eq!(t("#1=( A((#2,#3)) B(*,#4) );", &[4]), None);
        assert_eq!(t("#1=A(((#2,#3),(#4)),1.);", &[3]).as_deref(), Some("#1=A(((#2),(#4)),1.);"));
    }
    #[test]
    fn what_cannot_be_split_is_left_as_it_is() {
        let t = file();
        assert!(Pieces::of(t.clone().into_bytes(), t.len()).is_none(), "small enough");
        assert!(Pieces::of(Vec::new(), 0).is_none() && Pieces::of(b"solid x\nfacet".to_vec(), 1).is_none());
        for cut in [30, 90, 400, 1500, t.len() - 30] { assert!(Pieces::of(t.as_bytes()[..cut].to_vec(), 20).is_none(), "{cut}") }
        // one body only
        let one = t.replace("MANIFOLD_SOLID_BREP('three", "SOMETHING_ELSE('three").replace("MANIFOLD_SOLID_BREP('last", "SOMETHING_ELSE('last");
        assert!(Pieces::of(one.into_bytes(), 900).is_none());
        // two parts with data
        assert!(Pieces::of(t.replace("ENDSEC;\nEND-", "ENDSEC;\nDATA;\nENDSEC;\nEND-").into_bytes(), 900).is_none());
        // a number that is given twice, and one that leads nowhere
        assert!(Pieces::of(t.replace("#2=", "#3=").into_bytes(), 900).is_none());
        assert!(Pieces::of(t.replacen(",#4)", ",#99999)", 1).into_bytes(), 900).is_none());
    }
    /// Damaged in any way: never a panic. Either it is left as it is, or every piece is a file without loose ends, and all bodies are there once.
    #[test]
    fn damaged_files() {
        let whole = file().into_bytes();
        let mut r = crate::rng::Rng::new(4);
        let (mut split, mut left) = (0, 0);
        for _ in 0..std::env::var("ROUNDS").map_or(4000, |n| n.parse().unwrap()) {
            let mut b = whole.clone();
            for _ in 0..1 + r.below(3) {
                if b.len() < 40 { break }
                let most = [3, 40, 2000][r.below(3) as usize];
                let (i, n) = (r.below(b.len() as u32) as usize, r.below(most) as usize);
                let j = (i + n).min(b.len());
                match r.below(6) {
                    0..=2 => b[i] = b"#(),;'=*/0A19 \n$"[r.below(16) as usize],
                    3 => { b.drain(i..j); }
                    4 => { let x = b[i..j].to_vec(); let to = r.below(b.len() as u32) as usize; b.splice(to..to, x); }
                    _ => b.truncate(i.max(40)),
                }
            }
            let Some(p) = Pieces::of(b.clone(), 900) else { left += 1; continue };
            split += 1;
            let (_, end, all, _) = Pieces::entities(&b, 0).unwrap();
            let mut bodies: Vec<u32> = Vec::new();
            for i in 0..p.len() {
                let x = p.piece(i);
                let (_, to, here, refs) = Pieces::entities(&x, 0).unwrap_or_else(|| panic!("a piece that can't be read:\n{}", String::from_utf8_lossy(&x)));
                let ids: std::collections::HashSet<u32> = here.iter().map(|e| e.id).collect();
                assert_eq!(ids.len(), here.len());
                assert!(refs.iter().all(|r| ids.contains(r)), "a loose end");
                assert_eq!(x[to..], b[end..], "the end of the file");
                let own: Vec<u32> = here.iter().filter(|e| e.kind == Kind::Body).map(|e| e.id).collect();
                assert_eq!(own.len(), p.bodies(i));
                bodies.extend(own);
            }
            bodies.sort_unstable();
            let mut want: Vec<u32> = all.iter().filter(|e| e.kind == Kind::Body).map(|e| e.id).collect();
            want.sort_unstable();
            assert_eq!(bodies, want, "each body once");
        }
        println!("{split} were split, {left} left as they are");
        assert!(split > 100 && left > 100);
    }
}
