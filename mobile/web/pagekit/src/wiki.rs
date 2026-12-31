//! Links into the program's wiki (../../../wiki). It lies beside this page at both of its addresses: where a network lets only one of them through,
//! the help is there, too. A copy of the page somewhere else has none, and its links lead to the address of the app (core/src/AppName.h, through build.rs).
use crate::{place::Place, words::escape as esc};

fn wiki(place: Place) -> &'static str {
    if place == Place::Other { env!("APP_WIKI") } else { "../wiki/" }
}

/// "calibration-tests#temperature": a page and the place on it, or "" for the first page. A test of the wiki reads these calls and fails when
/// a page or place does not exist.
pub fn wiki_page(page: &str) -> String {
    let (name, place) = page.split_once('#').map_or((page, String::new()), |(n, p)| (n, format!("#{p}")));
    format!("{}{name}{}{place}", wiki(crate::place::here()), if name.is_empty() { "" } else { ".html" })
}
/// under the explanation of a setting; the wiki opens beside this page
pub fn of_setting(key: &str) -> String {
    link(&wiki_page(&format!("settings#{key}")), "More in the wiki")
}
pub fn link(to: &str, says: &str) -> String {
    format!(r#"<a class="wiki" href="{}" target="_blank" rel="noopener">{says}</a>"#, esc(to))
}

/// A new issue in our own repository, with the version already in it. It opens in a tab of its own, and nothing is sent before the person does it there.
pub fn report(version: &str) -> String {
    let body = format!("**What I did**\n\n\n**What I expected**\n\n\n**What happened instead**\n\n\n---\nOneSlicer Lite {version}, which browser, on which device?\n_A picture or the project file helps. Please leave out access codes and serial numbers._");
    let safe = |b: u8| b.is_ascii_alphanumeric() || b"-_.~".contains(&b);
    let body: String = body.bytes().map(|b| if safe(b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect();
    link(&format!("https://github.com/TheOnlyRealAgentP/OneSlicer/issues/new?body={body}"), "Report a mistake")
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_report_has_the_version_and_only_safe_letters() {
        let r = super::report("0.13.1");
        assert!(r.contains("issues/new?body=%2A%2AWhat%20I%20did") && r.contains("OneSlicer%20Lite%200.13.1%2C%20which") && !r.contains("codes and"), "{r}");
    }

    use super::*;
    #[test]
    fn beside_the_page_at_both_addresses() {
        assert_eq!([Place::New, Place::Old, Place::Other].map(wiki), ["../wiki/", "../wiki/", "https://oneslicer3d.com/wiki/"]);
        for page in [crate::place::NEW, crate::place::OLD] { assert!(page.ends_with("/app/"), "{page}"); }
    }
    #[test]
    fn addresses_are_whole() {
        assert!(wiki_page("").starts_with("https://") && wiki_page("").ends_with("/wiki/"));
        assert!(wiki_page("cost").ends_with("/wiki/cost.html"));
        assert!(of_setting("layer_height").contains("/wiki/settings.html#layer_height\" target=\"_blank\" rel=\"noopener\""));
    }
}
