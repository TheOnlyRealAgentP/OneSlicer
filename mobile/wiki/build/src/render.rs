//! Markdown to HTML, and what the menu, the search and the checks need to know about a page.
use crate::{Res, escape, slug};
use pulldown_cmark::{BlockQuoteKind, CodeBlockKind, CowStr, Event, HeadingLevel, Options, Parser, Tag, TagEnd, html};
use std::collections::HashSet;

/// a piece of a page that the search can find: from one heading to the next
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub anchor: String,
    pub title: String,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct Body {
    pub html: String,
    /// headings: level (2 or 3), anchor, text
    pub toc: Vec<(u8, String, String)>,
    pub parts: Vec<Part>,
    /// words in bold: by rule these are words of the program, as they stand on the screen
    pub quoted: Vec<String>,
    pub words: usize,
}

/// what the text needs from outside
pub trait World {
    /// where a link goes: "first-print.md#file" -> "first-print.html#file"
    fn link(&self, to: &str) -> Res<String>;
    /// width and height of a picture
    fn picture(&self, name: &str) -> Res<(u32, u32)>;
    /// the picture this one is a part of: "easy.webp" is cut out of "easy-whole.webp"
    fn whole(&self, _: &str) -> Option<String> {
        None
    }
}

pub fn note(k: BlockQuoteKind) -> (&'static str, &'static str) {
    match k {
        BlockQuoteKind::Note => ("note", "Good to know"),
        BlockQuoteKind::Tip => ("tip", "Tip"),
        BlockQuoteKind::Important => ("important", "Important"),
        BlockQuoteKind::Warning => ("warning", "Careful"),
        BlockQuoteKind::Caution => ("warning", "Danger"),
    }
}

pub fn render(name: &str, text: &str, world: &dyn World) -> Res<Body> {
    let opts = Options::ENABLE_TABLES | Options::ENABLE_HEADING_ATTRIBUTES | Options::ENABLE_GFM | Options::ENABLE_STRIKETHROUGH;
    let events: Vec<Event> = Parser::new_ext(text, opts).collect();
    let (mut out, mut b, mut ids) = (Vec::<Event>::new(), Body { parts: vec![Part::default()], ..Default::default() }, HashSet::<String>::new());
    let raw = |s: String| Event::Html(CowStr::from(s));
    let (mut i, mut heads, mut head_row) = (0, Vec::<String>::new(), false);
    let mut column = 0;
    while i < events.len() {
        let e = events[i].clone();
        match e {
            Event::Start(Tag::Heading { level, ref id, .. }) => {
                let end = i + events[i..].iter().position(|e| matches!(e, Event::End(TagEnd::Heading(_)))).ok_or("a heading without end")?;
                let title = plain(&events[i + 1..end]);
                let n = match level {
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    _ => return Err(format!("{name}: \"{title}\": only ## and ### are used, the title is the page's own")),
                };
                let id = id.as_ref().map(|s| s.to_string()).unwrap_or_else(|| slug(&title));
                if id.is_empty() || !ids.insert(id.clone()) {
                    return Err(format!("{name}: the anchor \"{id}\" is there twice, give one of them a name: ## {title} {{#name}}"));
                }
                b.toc.push((n, id.clone(), title.clone()));
                b.parts.push(Part { anchor: id.clone(), title, text: String::new() });
                out.push(raw(format!("<h{n} id=\"{id}\">")));
                out.extend(events[i + 1..end].iter().cloned());
                out.push(raw(format!("<a class=\"here\" href=\"#{id}\" aria-label=\"Link to this place\">#</a></h{n}>\n")));
                i = end + 1;
                continue;
            }
            // a picture with a paragraph of its own is a figure
            Event::Start(Tag::Paragraph) if matches!(events.get(i + 1), Some(Event::Start(Tag::Image { .. }))) => {
                let mut html = String::new();
                let mut n = 0;
                i += 1;
                while let Some(Event::Start(Tag::Image { dest_url, title, .. })) = events.get(i) {
                    let end = i + events[i..].iter().position(|e| matches!(e, Event::End(TagEnd::Image))).ok_or("a picture without end")?;
                    let alt = plain(&events[i + 1..end]);
                    if alt.trim().len() < 10 {
                        return Err(format!("{name}: the picture {dest_url} needs a text that says what it shows"));
                    }
                    let (w, h) = world.picture(dest_url)?;
                    add(&mut b, &format!("{alt} {title}"));
                    html += &format!("<figure{}><a class=\"zoom\" href=\"{}\"><img src=\"{dest_url}\" width=\"{w}\" height=\"{h}\" alt=\"{}\" loading=\"lazy\" decoding=\"async\"></a>", if h > w { " class=\"tall\"" } else { "" }, world.whole(dest_url).unwrap_or_else(|| dest_url.to_string()), escape(&alt));
                    if !title.is_empty() {
                        html += &format!("<figcaption>{}</figcaption>", escape(title));
                    }
                    html += "</figure>\n";
                    n += 1;
                    i = end + 1;
                    if matches!(events.get(i), Some(Event::SoftBreak)) {
                        i += 1;
                    }
                }
                if !matches!(events.get(i), Some(Event::End(TagEnd::Paragraph))) {
                    return Err(format!("{name}: a picture stands by itself, with an empty line before and after it"));
                }
                out.push(raw(if n > 1 { format!("<div class=\"side\">{html}</div>\n") } else { html }));
            }
            Event::Start(Tag::Image { ref dest_url, .. }) => return Err(format!("{name}: {dest_url} is in the middle of a text")),
            Event::Start(Tag::Link { link_type, ref dest_url, ref title, ref id }) => {
                let to = world.link(dest_url).map_err(|e| format!("{name}: {e}"))?;
                out.push(Event::Start(Tag::Link { link_type, dest_url: to.into(), title: title.clone(), id: id.clone() }));
            }
            Event::Start(Tag::Strong) => {
                let end = i + events[i..].iter().position(|e| matches!(e, Event::End(TagEnd::Strong))).ok_or("bold without end")?;
                b.quoted.push(plain(&events[i + 1..end]));
                out.push(raw("<b>".into()));
            }
            Event::End(TagEnd::Strong) => out.push(raw("</b>".into())),
            Event::Start(Tag::BlockQuote(Some(k))) => {
                let (class, title) = note(k);
                out.push(raw(format!("<div class=\"note {class}\" role=\"note\"><p class=\"what\">{title}</p>\n")));
            }
            Event::End(TagEnd::BlockQuote(Some(_))) => out.push(raw("</div>\n".into())),
            // a list that goes on after a table or a picture: the numbers are drawn by the style sheet, which has to know where to begin
            Event::Start(Tag::List(Some(n))) if n > 1 => out.push(raw(format!("<ol start=\"{n}\" style=\"counter-reset:step {}\">\n", n - 1))),
            // a table can be moved sideways on a small screen; there each cell also says which column it is
            Event::Start(Tag::Table(_)) => {
                heads.clear();
                out.push(raw("<div class=\"table\" role=\"region\" aria-label=\"Table\" tabindex=\"0\">".into()));
                out.push(e);
            }
            Event::End(TagEnd::Table) => {
                out.push(e);
                out.push(raw("</div>\n".into()));
            }
            Event::Start(Tag::TableHead) => {
                head_row = true;
                column = 0;
                out.push(e);
            }
            Event::End(TagEnd::TableHead) => {
                head_row = false;
                out.push(e);
            }
            Event::Start(Tag::TableRow) => {
                column = 0;
                out.push(e);
            }
            Event::Start(Tag::TableCell) => {
                if head_row {
                    let end = i + events[i..].iter().position(|e| matches!(e, Event::End(TagEnd::TableCell))).ok_or("a cell without end")?;
                    heads.push(plain(&events[i + 1..end]));
                }
                column += 1;
                add(&mut b, " ");
                out.push(e);
            }
            Event::Start(Tag::CodeBlock(ref k)) => {
                let kind = if let CodeBlockKind::Fenced(k) = k { k.to_string() } else { String::new() };
                out.push(raw(format!("<pre tabindex=\"0\"{}><code>", if kind.is_empty() { String::new() } else { format!(" data-kind=\"{}\"", escape(&kind)) })));
            }
            Event::End(TagEnd::CodeBlock) => out.push(raw("</code></pre>\n".into())),
            Event::Text(ref t) => {
                add(&mut b, t);
                out.push(e);
            }
            Event::Code(ref t) => {
                add(&mut b, t);
                out.push(e);
            }
            Event::SoftBreak | Event::HardBreak | Event::End(TagEnd::Paragraph | TagEnd::Item) => {
                add(&mut b, " ");
                out.push(e);
            }
            _ => out.push(e),
        }
        i += 1;
    }
    let _ = column;
    html::push_html(&mut b.html, out.into_iter());
    for p in &mut b.parts {
        p.text = p.text.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    b.parts.retain(|p| !p.title.is_empty() || !p.text.is_empty());
    b.words = b.parts.iter().map(|p| p.text.split(' ').count() + p.title.split(' ').count()).sum();
    Ok(b)
}

fn add(b: &mut Body, t: &str) {
    if let Some(p) = b.parts.last_mut() {
        p.text.push_str(t)
    }
}

fn plain(e: &[Event]) -> String {
    let mut s = String::new();
    for e in e {
        match e {
            Event::Text(t) | Event::Code(t) => s.push_str(t),
            Event::SoftBreak | Event::HardBreak => s.push(' '),
            _ => {}
        }
    }
    s
}

/// Width and height out of the first bytes of a WebP, PNG or SVG file.
pub fn size_of(data: &[u8]) -> Option<(u32, u32)> {
    let le = |a: usize, n: usize| (0..n).map(|i| Some((*data.get(a + i)? as u32) << (8 * i))).sum::<Option<u32>>();
    if data.starts_with(b"\x89PNG") {
        let be = |a: usize| Some(u32::from_be_bytes(data.get(a..a + 4)?.try_into().ok()?));
        return Some((be(16)?, be(20)?));
    }
    if data.starts_with(b"RIFF") && data.get(8..12)? == b"WEBP" {
        return match data.get(12..16)? {
            b"VP8X" => Some((le(24, 3)? + 1, le(27, 3)? + 1)),
            b"VP8L" => le(21, 4).map(|v| ((v & 0x3FFF) + 1, (v >> 14 & 0x3FFF) + 1)),
            b"VP8 " => Some((le(26, 2)? & 0x3FFF, le(28, 2)? & 0x3FFF)),
            _ => None,
        };
    }
    let t = std::str::from_utf8(data).ok()?;
    let v = t.split_once("viewBox=\"")?.1.split_once('"')?.0;
    let n: Vec<f32> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    (n.len() == 4).then(|| (n[2] as u32, n[3] as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    struct W;
    impl World for W {
        fn link(&self, to: &str) -> Res<String> {
            Ok(to.replace(".md", ".html"))
        }
        fn picture(&self, _: &str) -> Res<(u32, u32)> {
            Ok((800, 600))
        }
    }
    #[test]
    fn headings_have_anchors_and_make_parts() {
        let b = render("x", "Before.\n\n## Walls and *infill*\n\nPress **Slice plate** at the [right](a.md#b).\n\n### More {#own}\n\nText", &W).unwrap();
        assert_eq!(b.toc, vec![(2, "walls-and-infill".into(), "Walls and infill".into()), (3, "own".into(), "More".into())]);
        assert_eq!(b.quoted, ["Slice plate"]);
        assert!(b.html.contains("<h2 id=\"walls-and-infill\">"), "{}", b.html);
        assert!(b.html.contains("href=\"a.html#b\""));
        assert_eq!(b.parts[0].text, "Before.");
        assert_eq!(b.parts[1].text, "Press Slice plate at the right.");
        assert_eq!(b.parts.len(), 3);
    }
    #[test]
    fn mistakes_are_told() {
        assert!(render("x", "## A\n\n## A\n", &W).unwrap_err().contains("twice"));
        assert!(render("x", "# A\n", &W).is_err());
        assert!(render("x", "![](a.webp)\n", &W).unwrap_err().contains("needs a text"));
        assert!(render("x", "Look ![a long enough text](a.webp) here\n", &W).unwrap_err().contains("middle"));
    }
    #[test]
    fn a_list_goes_on_after_a_table() {
        let b = render("x", "1. One\n2. Two\n\n| a |\n|---|\n| b |\n\n3. Three\n", &W).unwrap();
        assert!(b.html.contains("<ol start=\"3\" style=\"counter-reset:step 2\">"), "{}", b.html);
        assert_eq!(b.html.matches("</ol>").count(), 2);
    }
    #[test]
    fn pictures_and_notes() {
        let b = render("x", "![The plate with a cube](a.webp \"A cube\")\n\n> [!WARNING]\n> Hot.\n", &W).unwrap();
        assert!(b.html.contains("<figure><a class=\"zoom\" href=\"a.webp\"><img src=\"a.webp\" width=\"800\" height=\"600\" alt=\"The plate with a cube\""), "{}", b.html);
        assert!(b.html.contains("<figcaption>A cube</figcaption>"));
        assert!(b.html.contains("<div class=\"note warning\" role=\"note\"><p class=\"what\">Careful</p>"), "{}", b.html);
    }
}
