//! usage: oneslicer-wiki [--other-settings] OUT      makes the wiki in the folder OUT (it is written anew)
//! --other-settings: also when the engine's answers about its settings are not from the version in app/VERSION
use oneslicer_wiki::{Places, site};
use std::path::Path;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let any = args.iter().position(|a| a == "--other-settings").map(|i| args.remove(i)).is_some();
    let Some(out) = args.pop().filter(|a| !a.starts_with('-') && args.is_empty()) else {
        eprintln!("usage: oneslicer-wiki [--other-settings] OUT");
        std::process::exit(2)
    };
    let done = Places::find().and_then(|at| {
        let s = site::build(&at, any)?;
        site::write(&s, Path::new(&out))?;
        Ok(s)
    });
    match done {
        Ok(s) => {
            let words = |set: bool| s.pages.iter().zip(&s.bodies).filter(|(p, _)| matches!(p.source, oneslicer_wiki::page::Source::Settings(..)) == set).map(|(_, b)| b.words).sum::<usize>();
            let size: usize = s.files.values().map(Vec::len).sum();
            println!("{out}: {} pages, {} words, {} more in the reference of {} settings, {} files, {:.1} MB", s.pages.len(), words(false), words(true), s.settings.opts.len(), s.files.len(), size as f64 / 1e6);
            if any {
                println!("settings: {}", s.settings.fits(&Places::find().and_then(|p| p.version()).unwrap_or_default()).map(|_| "from this version".to_string()).unwrap_or_else(|e| format!("NOT for publishing: {e}")));
            }
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1)
        }
    }
}
