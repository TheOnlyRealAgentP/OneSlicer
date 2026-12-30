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
        println!("standins NAME [FIRST PORT]\n{}", NAMES.join("\n"));
        return;
    };
    let base = args.get(1).and_then(|p| p.parse().ok()).unwrap_or(47_000);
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
