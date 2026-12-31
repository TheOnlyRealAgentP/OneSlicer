//! The page stands at two addresses with the same content. What a browser keeps, and which print station lets the page in, goes by the address.

/// The main address and the first one, from core/src/AppName.h.
pub const NEW: &str = env!("APP_PAGE");
pub const OLD: &str = env!("APP_PAGE_BEFORE");

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Place {
    New,
    Old,
    /// Somebody's own copy, or a test.
    #[default]
    Other,
}

/// Where a page with this address is. Both addresses end with "/", so nothing that only begins like them is taken for them.
pub fn at(href: &str) -> Place {
    if href.starts_with(NEW) { Place::New } else if href.starts_with(OLD) { Place::Old } else { Place::Other }
}
/// For tests on this computer: "?place=new" and "?place=old", with "&other=" and the address of the other one there. Nowhere else.
fn pretends(host: &str, query: &str) -> Option<(Place, String)> {
    if !local(host) { return None }
    let of = |key: &str| query.trim_start_matches('?').split('&').find_map(|p| p.strip_prefix(key)?.strip_prefix('='));
    let place = match of("place")? { "new" => Place::New, "old" => Place::Old, _ => return None };
    // the other one is on this computer, too
    let other = of("other").filter(|o| o.strip_prefix("http://").and_then(|o| o.split([':', '/']).next()).is_some_and(local)).unwrap_or("");
    Some((place, other.into()))
}
fn local(host: &str) -> bool { ["localhost", "127.0.0.1"].contains(&host) }

#[cfg(target_arch = "wasm32")]
fn pretending() -> Option<(Place, String)> {
    let l = crate::page::window().location();
    pretends(&l.hostname().unwrap_or_default(), &l.search().unwrap_or_default())
}
#[cfg(target_arch = "wasm32")]
pub fn here() -> Place {
    pretending().map_or_else(|| at(&crate::page::window().location().href().unwrap_or_default()), |p| p.0)
}
/// The tests have no address.
#[cfg(not(target_arch = "wasm32"))]
pub fn here() -> Place {
    let _ = (pretends, at);
    Place::Other
}
/// The other address of this page.
#[cfg(target_arch = "wasm32")]
pub fn other() -> String {
    match pretending() { Some((_, o)) if !o.is_empty() => o, _ => if here() == Place::New { OLD } else { NEW }.into() }
}
/// What has to stand behind an address there, so that a test goes on being one: nothing for the real ones.
#[cfg(target_arch = "wasm32")]
pub fn other_query() -> String {
    let Some((p, _)) = pretending().filter(|p| !p.1.is_empty()) else { return String::new() };
    let l = crate::page::window().location();
    let me = l.href().unwrap_or_default().split(['?', '#']).next().and_then(|h| h.rsplit_once('/')).map(|h| h.0.to_string()).unwrap_or_default();
    format!("?place={}&other={me}/", if p == Place::New { "old" } else { "new" })
}
/// The same for a page beside this one.
#[cfg(target_arch = "wasm32")]
pub fn query() -> String {
    if pretending().is_some() { crate::page::window().location().search().unwrap_or_default() } else { String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_addresses_and_no_other() {
        for (page, place) in [(NEW, Place::New), (OLD, Place::Old)] {
            assert!(page.starts_with("https://") && page.ends_with('/'), "{page}");
            for more in ["", "?a=1", "#station=192.168.1.20&code=123456", "index.html?x#y"] { assert_eq!(at(&format!("{page}{more}")), place, "{page}{more}"); }
            // nothing that only looks like it
            assert_eq!(at(&page.replace("https://", "http://")), Place::Other);
            assert_eq!(at(&page.replacen(".com/", ".com.example/", 1).replacen(".io/", ".io.example/", 1)), Place::Other);
            assert_eq!(at(&format!("https://example.org/?{page}")), Place::Other);
        }
        assert_eq!([at(""), at("http://localhost:8080/app/")], [Place::Other; 2]);
        // the station compares with exactly these two
        let o = [NEW, OLD].map(|p| station::wire::origin(p).unwrap());
        assert_eq!(o, ["https://oneslicer3d.com", "https://theonlyrealagentp.github.io"]);
    }

    #[test]
    fn pretending_only_on_this_computer() {
        assert_eq!([pretends("localhost", "?place=new"), pretends("127.0.0.1", "?a=1&place=old")], [Some((Place::New, String::new())), Some((Place::Old, String::new()))]);
        assert_eq!(pretends("localhost", "?place=old&other=http://127.0.0.1:81/app/"), Some((Place::Old, "http://127.0.0.1:81/app/".into())));
        for other in ["https://example.org/", "http://localhost.example.org/", "http://example.org/?http://localhost/"] { assert_eq!(pretends("localhost", &format!("?place=old&other={other}")), Some((Place::Old, String::new())), "{other}"); }
        assert_eq!([pretends("localhost", "?place=x"), pretends("localhost", ""), pretends("example.org", "?place=new"), pretends("localhost.example.org", "?place=new")], [None, None, None, None]);
    }
}
