//! The pictures to try the makers with, as files. usage: cargo run --release --example sample -- MAKER OUT.png
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let at = std::time::Instant::now();
    let p = makers::maker(&a[0]).and_then(|m| m.sample).expect("a maker that begins with a picture")();
    println!("{} ms", at.elapsed().as_millis());
    std::fs::write(&a[1], p.small_png(p.w)).unwrap();
}
