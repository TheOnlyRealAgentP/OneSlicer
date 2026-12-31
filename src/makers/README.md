# Makers

Things made from a picture, a text or a few numbers, ready to print: lithophanes, reliefs, key tags and signs from a logo, stamps, cookie cutters,
QR codes, and bins and base plates that work with Gridfinity. The Android app, the Linux program and the web page all use this crate, so all of them make the
same thing from the same choices.

It reads no files, asks no network and writes no log. Pictures and texts stay in memory. What is typed as a password or a contact (`Kind::Secret`)
is never kept or written anywhere; it is only in the code itself.

## A maker

A maker is an entry in `ALL` (`src/lib.rs`): its id, name, a line and words for the search, the fields it asks for (`src/form.rs`), a picture to try
it with when it begins with one, and a function that makes closed parts from what was chosen. The screens show the fields as they are described, so
a new maker needs no work on them. Two things belong to it:

- its card: `resources/makers/index.json` is written by `WRITE=1 cargo test --release`, and `ID.png` (320 x 240) by
  `core/tests/scripts/maker_cards.steps` of the app
- tests: every choice gives a closed part or a sentence that says what is wrong

Parts of one object touch and do not overlap. A color on a part means that it can be printed with a material of its own; `changes` says at which
heights the color changes when one nozzle prints everything.

## To try it

```
cargo run --release --example make -- lithophane width=80 picture=photo.jpg out=lithophane.stl
cargo run --release --example look -- picture.png cutter stamp=on
cargo run --release --example read -- screen.png        # reads QR codes in a picture, with another reader than what writes them
```

## Gridfinity

The bins and base plates work with Gridfinity, which is by Zack Freedman (2022). `src/grid.rs` is made anew from the published measures
(<https://gridfinity.xyz/specification/>) and contains nothing from other files. It is the only file about it: without it and its entry in `ALL`
the rest stays as it is.
