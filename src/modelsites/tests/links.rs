//! Links as the sites have them, and links of somebody who wants something else.

use modelsites::take::{Take, safe_name, take};

fn file(link: &str) -> Option<String> {
    match take(link) {
        Take::File(url) => Some(url),
        _ => None,
    }
}

#[test]
fn slicer_links_of_the_sites() {
    let stl = "https://files.printables.com/media/prints/1/stls/2_a/box.stl";
    for link in [
        "prusaslicer://open?file=https%3A%2F%2Ffiles.printables.com%2Fmedia%2Fprints%2F1%2Fstls%2F2_a%2Fbox.stl",
        "PrusaSlicer://open/?file=https%3A%2F%2Ffiles.printables.com%2Fmedia%2Fprints%2F1%2Fstls%2F2_a%2Fbox.stl&name=box",
        "orcaslicer://open?file=https://files.printables.com/media/prints/1/stls/2_a/box.stl",
        "cura://open?file=https%253A%252F%252Ffiles.printables.com%252Fmedia%252Fprints%252F1%252Fstls%252F2_a%252Fbox.stl",
        "intent://open?file=https%3A%2F%2Ffiles.printables.com%2Fmedia%2Fprints%2F1%2Fstls%2F2_a%2Fbox.stl#Intent;scheme=prusaslicer;package=com.example;S.browser_fallback_url=https%3A%2F%2Fevil.example;end",
    ] {
        assert_eq!(file(link).as_deref(), Some(stl), "{link}");
    }
    assert_eq!(
        file("bambustudioopen://https%3A%2F%2Fmakerworld.bblmw.com%2Fm%2Fa.3mf%3Fexp%3D1%26key%3D2").as_deref(),
        Some("https://makerworld.bblmw.com/m/a.3mf?exp=1&key=2")
    );
    assert_eq!(
        file("bambustudio://open?file=https://makerworld.bblmw.com/m/a.3mf?exp=1&key=2").as_deref(),
        Some("https://makerworld.bblmw.com/m/a.3mf?exp=1&key=2")
    );
    assert_eq!(
        file("crealityprintlink://open?file=https%3A%2F%2Ffile-cdn.creality.com%2Fa%20b.3mf").as_deref(),
        Some("https://file-cdn.creality.com/a%20b.3mf")
    );
}

#[test]
fn hostile_slicer_links_give_no_file() {
    for inner in [
        "https://evil.example/box.stl",
        "http://files.printables.com/box.stl",
        "https://files.printables.com.evil.example/box.stl",
        "https://evilprintables.com/box.stl",
        "https://files.printables.com@evil.example/box.stl",
        r"https://evil.example\@files.printables.com/box.stl",
        r"https://files.printables.com\@evil.example/box.stl",
        "https://files.printables.com:444/box.stl",
        "https://evil.example#.printables.com/",
        "https://evil.example?.printables.com/",
        "https://evil.example/https://files.printables.com/",
        "file:///data/data/x/files/printers.json",
        "content://settings/secure",
        "javascript:alert(1)//https://printables.com",
        "/data/local/tmp/x.stl",
        "smb://printables.com/x",
        "",
        "https://printables.com%00.evil.example/",
        "https://\u{ff50}rintables.com/",
        "https://192.168.1.1/x.stl",
        "https://10.0.2.2/x.stl",
    ] {
        let encoded: String = inner.bytes().map(|b| format!("%{b:02X}")).collect();
        for link in [
            format!("prusaslicer://open?file={inner}"),
            format!("bambustudio://open?file={encoded}"),
            format!("bambustudioopen://{encoded}"),
            format!("intent://open?file={encoded}#Intent;scheme=orcaslicer;end"),
        ] {
            assert!(matches!(take(&link), Take::Tell(_)), "{link} -> {:?}", take(&link));
        }
    }
}

#[test]
fn other_links() {
    assert_eq!(take("https://www.printables.com/model/2"), Take::Stay);
    assert_eq!(take("http://www.printables.com/a b"), Take::Go("https://www.printables.com/a%20b".into()));
    for link in [
        "about:blank",
        "javascript:alert(1)",
        "data:text/html,x",
        "blob:https://x/1",
        "mailto:a@b.example",
        "tel:1",
        "file:///sdcard/x.stl",
        "content://x",
        "",
        "nothing",
        "http://user@evil.example/",
        "a b:c",
    ] {
        assert_eq!(take(link), Take::Ignore, "{link:?}");
    }
    for link in [
        "bambulab://print?x=1",
        "market://details?id=x",
        "intent://x#Intent;scheme=market;end",
        "intent://x#Intent;package=com.example;component=a/b;end",
        "intent:#Intent;action=android.intent.action.CALL;end",
        "crealityprintlink://open?code=abc",
    ] {
        assert!(matches!(take(link), Take::Tell(_)), "{link:?}");
    }
}

#[test]
fn pages_of_the_sites_own_slicers() {
    for link in [
        "https://www.printables.com/slice",
        "https://www.printables.com/de/slice?x=1",
        "https://www.crealitycloud.com/flowslicer/project?id=1",
    ] {
        assert!(matches!(take(link), Take::Hint(_)), "{link}");
    }
    let handy = "https://makerworld.com/en/open-app?toPath=%2Fdesign%2Fmodel%2Fdetail%3Fdesign_id%3D1&from=Model";
    assert!(matches!(take(handy), Take::Tell(_)));
    for link in [
        "https://www.printables.com/model/1-slice",
        "https://www.printables.com/@slice",
        "https://evil.example/slice",
        "https://makerworld.com/en/models/1-open-app",
        "https://www.printables.com/",
        "https://10.0.0.1/slice",
    ] {
        assert_eq!(take(link), Take::Stay, "{link}");
    }
}

#[test]
fn names_stay_in_their_folder() {
    let name = |n: &str| safe_name(n);
    assert_eq!(name("box.STL").as_deref(), Some("box.stl"));
    assert_eq!(name("../../files/a.3mf").as_deref(), Some("a.3mf"));
    assert_eq!(name(r"C:\x\..\a.stl").as_deref(), Some("a.stl"));
    assert_eq!(name(".stl").as_deref(), None);
    assert_eq!(name("a\u{202e}lts.gcode").as_deref(), Some("alts.gcode"));
    assert_eq!(name(&format!("{}.stl", "ü".repeat(500))).map(|n| n.len() <= 204), Some(true));
    for bad in ["", "a", "a.exe", "a.stl.exe", "a.apk", "stl", "..", "a.stl/"] {
        assert_eq!(name(bad), None, "{bad:?}");
    }
}

#[test]
fn any_text_is_survived() {
    let mut seed = 7u64;
    let bits = [
        "https",
        "://",
        "%",
        "%2",
        "%C3",
        "file=",
        "open?",
        "intent:",
        "#Intent;",
        "scheme=",
        "orcaslicer",
        ";",
        "&",
        "\\",
        "@",
        ":",
        "printables.com",
        "ü",
        "\u{0}",
        "/",
        " ",
    ];
    for _ in 0..200_000 {
        let mut s = String::new();
        for _ in 0..12 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            s.push_str(bits[(seed >> 33) as usize % bits.len()]);
        }
        if let Take::File(url) = take(&s) {
            assert!(url.starts_with("https://printables.com/") || url.contains(".printables.com/"), "{s:?} -> {url}");
        }
        safe_name(&s);
    }
}

/// The cases the desktop program had for its own rules before these.
#[test]
fn links_of_the_desktop_program() {
    assert_eq!(file("orcaslicer://open?file=https%3A%2F%2Ffiles.printables.com%2Fa%2Fb.stl").as_deref(), Some("https://files.printables.com/a/b.stl"));
    assert_eq!(file("prusaslicer://open?file=https://files.printables.com/a.3mf?t=1&u=2").as_deref(), Some("https://files.printables.com/a.3mf?t=1&u=2"));
    for bad in [
        "orcaslicer://open?file=https%3A%2F%2Fevil.example%2Fb.stl",
        "orcaslicer://open?file=file%3A%2F%2F%2Fetc%2Fpasswd",
        "orcaslicer://open?file=http://printables.com/a.stl",
        "orcaslicer://open?file=https://printables.com@evil.example/a.stl",
        "orcaslicer://open",
    ] {
        assert_eq!(file(bad), None, "{bad}");
    }
}
