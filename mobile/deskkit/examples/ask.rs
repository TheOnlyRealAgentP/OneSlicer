//! For tests: asks the desktop one question after the other. usage: ask '{"op": "look"}' ...
fn main() {
    for q in std::env::args().skip(1) {
        println!("{}", deskkit::ask(&q));
    }
}
