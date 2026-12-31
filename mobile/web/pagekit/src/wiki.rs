//! Links into the program's wiki (../../../wiki). The address is the one of the app (core/src/AppName.h, through build.rs).
use crate::words::escape as esc;

/// "calibration-tests#temperature": a page and the place on it, or "" for the first page. A test of the wiki reads these calls and fails when
/// a page or place does not exist.
pub fn wiki_page(page: &str) -> String {
    let (name, place) = page.split_once('#').map_or((page, String::new()), |(n, p)| (n, format!("#{p}")));
    format!("{}{name}{}{place}", env!("APP_WIKI"), if name.is_empty() { "" } else { ".html" })
}
/// under the explanation of a setting; the wiki opens beside this page
pub fn of_setting(key: &str) -> String {
    link(&wiki_page(&format!("settings#{key}")), "More in the wiki")
}
pub fn link(to: &str, says: &str) -> String {
    format!(r#"<a class="wiki" href="{}" target="_blank" rel="noopener">{says}</a>"#, esc(to))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses_are_whole() {
        assert!(wiki_page("").starts_with("https://") && wiki_page("").ends_with("/wiki/"));
        assert!(wiki_page("cost").ends_with("/wiki/cost.html"));
        assert!(of_setting("layer_height").contains("/wiki/settings.html#layer_height\" target=\"_blank\" rel=\"noopener\""));
    }
}
