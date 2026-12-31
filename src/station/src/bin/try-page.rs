//! A web page that is a program: pairs with a station, prints something small on its first printer and tells what happens.
//! For tests of the app. usage: try-page ORIGIN ADDRESS FILE-WITH-THE-CODE [LABEL]     waits until the file is there
//! With STAY=1 it keeps the conversation open and prints what it hears.

use station::native::{Client, pair};
use station::wire::*;
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [origin, address, file] = &args[..3] else { panic!("which page, address and file?") };
    let code = loop {
        match std::fs::read_to_string(file) {
            Ok(code) if code.trim().len() == 6 => break code,
            _ => std::thread::sleep(Duration::from_millis(200)),
        }
    };
    let pass =
        pair(address, origin, code.trim(), args.get(3).map_or("Chrome on Windows", String::as_str)).unwrap_or_else(|t| panic!("{t}"));
    println!("paired with {}", pass.station);
    let (mut page, welcome) = Client::open(&pass, origin).unwrap_or_else(|t| panic!("{t}"));
    println!("{}", serde_json::to_string(&welcome).unwrap_or_default());
    let Some(printer) = welcome.printers.first() else { return println!("no printer") };
    let model = if printer.model.is_empty() { "" } else { &printer.model };
    let mut gcode = format!("; HEADER_BLOCK_START\nG28\n; printer_model = Creality {model}\n");
    (0..200_000).for_each(|_| gcode.push_str("G1 X10.5 Y20.25 E0.0312\n"));
    let order = Order {
        printer: printer.id.clone(),
        name: "Hook for the kitchen.gcode".into(),
        size: 0,
        start: true,
        level_bed: Some(true),
        timelapse: None,
        plate: None,
        filaments: vec![Filament {
            material: "PLA".into(),
            color: "#FF0000".into(),
            slot: printer.slots.iter().find(|s| s.filled == Some(true) && !s.external).map(|s| s.id.clone()),
        }],
        other_model: false,
        later: false,
        spool: None,
    };
    let mut last = None;
    let end = page.print(order, gcode.as_bytes(), &mut |j| {
        if last.replace(j.stage) != Some(j.stage) {
            println!("{:?}", j.stage);
        }
    });
    println!("end {end:?}");
    while std::env::var_os("STAY").is_some() {
        match page.next_news(Duration::from_secs(5)) {
            Ok(Some(n)) => println!("{}", serde_json::to_string(&n).unwrap_or_default().chars().take(300).collect::<String>()),
            Ok(None) => {}
            Err(t) => return println!("{t}"),
        }
    }
}
