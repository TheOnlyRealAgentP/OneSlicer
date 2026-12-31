//! Runs one printer made of code on this device, for trying the app without a printer.
//!
//! `standins creality-k2 47000` prints the arguments for `printers.connect`; without arguments it lists all names.
//! After the port, faults can follow: `cut_file=100000` hangs up in the middle of a file, `drip=200` takes that many
//! milliseconds for every 16 kB, `refuse_start=1` does not print. Orders are printed as they come in.

use printers::standin::{NAMES, Standin};
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(name) = args.first() else {
        println!("standins NAME [FIRST PORT]\n{}\nspoolman\ncable", NAMES.join("\n"));
        return;
    };
    let base = args.get(1).and_then(|p| p.parse().ok()).unwrap_or(47_000);
    #[cfg(target_os = "linux")]
    if name == "cable" {
        let plug = printers::standin::cable::Plug::new(115_200).expect("a pseudo terminal");
        (plug.board().slow, plug.board().each) = (8_000, 30);
        println!("{}", serde_json::json!({"id": "cable", "family": "usb", "address": plug.address}));
        let mut told = 0;
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let done = plug.board().done.len();
            if done / 500 != told / 500 {
                println!("{done} lines");
            }
            told = done;
        }
    }
    if name == "spoolman" {
        let shelf = printers::standin::spoolman::Spoolman::start(base).expect("a free port");
        shelf.store().answer("POST", "/v1/filament", &[], &serde_json::json!({"name": "Galaxy black", "material": "PLA", "color_hex": "1D1D22", "weight": 1000, "density": 1.24, "diameter": 1.75}));
        shelf.store().answer("POST", "/v1/spool", &[], &serde_json::json!({"filament_id": 1}));
        println!("{}", shelf.address);
        loop {
            std::thread::sleep(Duration::from_millis(200));
            std::mem::take(&mut shelf.store().asked).iter().filter(|a| !a.starts_with("GET")).for_each(|a| println!("{a}"));
        }
    }
    let printer = match Standin::start(name, base) {
        Ok(printer) => printer,
        Err(e) => {
            eprintln!("{name}: {e}");
            std::process::exit(1);
        }
    };
    // long enough to look at
    printer.machine().print_time = Duration::from_secs(300);
    printer.machine().prepare_time = Duration::from_secs(10);
    for fault in args.iter().skip(2) {
        let (name, value) = fault.split_once('=').unwrap_or((fault, "1"));
        let value: u64 = value.parse().unwrap_or(1);
        printer.faults(|f| match name {
            "cut_file" => f.cut_file = Some(value),
            "drip" => f.drip = Some(Duration::from_millis(value)),
            "refuse_start" => f.refuse_start = value > 0,
            "pictures" => f.pictures = value > 0,
            _ => eprintln!("unknown fault {name}"),
        });
    }
    println!("{}", printer.connect);
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let orders = std::mem::take(&mut printer.machine().orders);
        for order in orders {
            println!("{order}");
        }
    }
}
