use cadkit::formula::{Formula, Kind, MAX_LENGTH, Quantity, Unit, check_name, compute_all, rename};
use std::collections::HashMap;

fn length(source: &str) -> Result<f64, String> {
    length_in(source, Unit::Millimeter)
}

fn length_in(source: &str, unit: Unit) -> Result<f64, String> {
    let names: HashMap<&str, Quantity> =
        [("Width", Quantity::length(40.0)), ("d0", Quantity::length(8.0)), ("n", Quantity::plain(3.0)), ("Größe", Quantity::length(5.0))].into();
    let q = Formula::parse(source).map_err(|p| p.text.to_string())?.compute(unit, |n| names.get(n).copied()).map_err(|p| p.text.to_string())?;
    q.to(Kind::Length, unit).map_err(|t| t.to_string())
}

fn close(source: &str, expected: f64) {
    let v = length(source).unwrap_or_else(|e| panic!("{source}: {e}"));
    assert!((v - expected).abs() < 1e-9, "{source} = {v}, expected {expected}");
}

#[test]
fn arithmetic() {
    for (s, v) in [
        ("20", 20.0), (" 20 ", 20.0), ("2+3*4", 14.0), ("(2+3)*4", 20.0), ("2-3-4", -5.0), ("24/4/2", 3.0), ("-5", -5.0), ("--5", 5.0),
        ("2*-3", -6.0), ("-2^2", -4.0), ("2^3^2", 512.0), ("2^-1", 0.5), (".5", 0.5), ("5.", 5.0), ("2 × 3", 6.0), ("6 ÷ 4", 1.5), ("7 − 2", 5.0),
    ] {
        close(s, v);
    }
}

#[test]
fn names() {
    close("2 * d0", 16.0);
    close("Width - 2*d0", 24.0);
    close("Width/n", 40.0 / 3.0);
    close("Größe*2", 10.0);
    assert_eq!(length("width").unwrap_err(), "There is no value called \"width\".");
}

#[test]
fn units() {
    for (s, v) in [
        ("1 in", 25.4), ("1in", 25.4), ("1\"", 25.4), ("1/2 in", 12.7), ("1 1/2 in", 38.1), ("1 1/2", 1.5), ("3/4\"", 19.05), ("2 cm", 20.0),
        ("0.5 m", 500.0), ("1 ft", 304.8), ("5' 6\"", f64::NAN), ("10/2 mm", 5.0), ("1 in + 2 mm", 27.4), ("Width + 1/2 in", 52.7),
    ] {
        if v.is_nan() {
            assert!(length(s).is_err(), "{s}");
        } else {
            close(s, v);
        }
    }
}

#[test]
fn a_plain_number_takes_the_unit_of_the_design_where_a_length_is_needed() {
    let inch = |s| length_in(s, Unit::Inch).unwrap();
    assert!((inch("2") - 50.8).abs() < 1e-9);
    assert!((inch("Width + 1") - 65.4).abs() < 1e-9);
    assert!((inch("2 * Width") - 80.0).abs() < 1e-9);
    assert!((inch("10 mm") - 10.0).abs() < 1e-9);
    assert!((inch("max(Width; 2)") - 50.8).abs() < 1e-9);
    assert!((inch("round(Width)") - 50.8).abs() < 1e-9);
}

#[test]
fn a_decimal_comma_works_and_separates_only_inside_functions() {
    close("2,5", 2.5);
    close("2,5 * 2", 5.0);
    close("(2,5)", 2.5);
    close("max(1,5)", 5.0);
    close("max(1.5; 2)", 2.0);
    close("max((1,5); 1)", 1.5);
    assert!(length("1,2,3").is_err());
    assert!(length("1.2.3").is_err());
}

#[test]
fn functions() {
    for (s, v) in [
        ("sin(30)", 0.5), ("cos(60)", 0.5), ("sin(180)", 0.0), ("cos(90)", 0.0), ("tan(45)", 1.0), ("sin(30 deg)", 0.5), ("sin(pi/6 * 1 rad)", 0.5),
        ("asin(1)", 90.0), ("sqrt(16)", 4.0), ("sqrt(Width*Width)", 40.0), ("sqrt(Width^2 + 30^2 * 1 mm^2)", 50.0), ("abs(-3)", 3.0),
        ("round(3.4)", 3.0), ("round(3.4; 0.5)", 3.5), ("floor(3.9)", 3.0), ("ceil(3.1)", 4.0), ("min(3; 1; 2)", 1.0), ("max(d0; 10)", 10.0), ("max(3)", 3.0),
    ] {
        close(s, v);
    }
}

#[test]
fn what_makes_no_sense_is_named() {
    for (s, e) in [
        ("", "Type a number or a formula."),
        ("   ", "Type a number or a formula."),
        ("2+", "There is something missing at the end."),
        ("*2", "There is a number missing before \"*\"."),
        ("(2+3", "A closing bracket is missing."),
        ("2+3)", "There is one closing bracket too many."),
        ("2 3", "There is a sign missing here, such as + or *."),
        ("2 $ 3", "\"$\" has no meaning here."),
        ("1/0", "Division by zero."),
        ("1/0 in", "Division by zero."),
        ("1 1/0", "Division by zero."),
        ("d0/(n-3)", "Division by zero."),
        ("sqrt(-1)", "There is no square root of a negative number."),
        ("tan(90)", "This has no result."),
        ("asin(2)", "This has no result."),
        ("(-8)^0.5", "This has no result."),
        ("sin", "sin needs brackets: sin(…)"),
        ("sin()", "sin can't take 0 values."),
        ("sin(1;2)", "sin can't take 2 values."),
        ("mm", "There is no number before \"mm\"."),
        ("Width*Width", "This is an area, not a length."),
        ("Width*Width*Width", "This is not a length."),
        ("Width + Width*Width", "A length and an area can't be added or compared."),
        ("2^Width", "An exponent can't be a length."),
        ("Width^0.5", "A length can only be raised to a small whole number."),
        ("sin(Width)", "This needs an angle, not a length."),
        ("9^9^9^9", "The result is too large."),
        ("1e5", "There is a sign missing here, such as + or *."),
    ] {
        assert_eq!(length(s).unwrap_err(), e, "for {s:?}");
    }
}

#[test]
fn the_place_of_a_problem_is_a_valid_part_of_the_formula() {
    for s in ["2+", "ä + $", "(2", "Größe + wer", "2 ° °", "sin(1;2)", "”"] {
        let at = match Formula::parse(s) {
            Err(p) => p.at,
            Ok(f) => match f.compute(Unit::Millimeter, |_| None) {
                Err(p) => p.at,
                Ok(_) => continue,
            },
        };
        assert!(s.get(at.clone()).is_some(), "{s:?}: {at:?}");
    }
}

#[test]
fn an_angle_or_a_count_can_not_be_a_length() {
    let to = |s, kind| Formula::parse(s).unwrap().compute(Unit::Millimeter, |_| None).unwrap().to(kind, Unit::Millimeter);
    assert_eq!(to("45", Kind::Angle), Ok(45.0));
    assert_eq!(to("45°", Kind::Angle), Ok(45.0));
    assert!(to("45 mm", Kind::Angle).is_err());
    assert!(to("3 mm", Kind::Plain).is_err());
    assert_eq!(to("6 mm / 2 mm", Kind::Plain), Ok(3.0));
}

#[test]
fn a_number_is_told_from_a_formula() {
    for (s, yes) in [("20", true), ("-5", true), ("1 1/2 in", true), ("2+3", false), ("d0", false), ("pi", true)] {
        assert_eq!(Formula::parse(s).unwrap().is_number(), yes, "{s}");
    }
}

fn all(names: &[(&str, &str)]) -> HashMap<String, Result<f64, String>> {
    let names: Vec<_> = names.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    compute_all(&names, Unit::Millimeter).into_iter().map(|(k, v)| (k, v.map(|q| q.value).map_err(|t| t.to_string()))).collect()
}

#[test]
fn values_that_need_each_other() {
    let v = all(&[("a", "2*b"), ("b", "c+1"), ("c", "4")]);
    assert_eq!((v["a"].clone(), v["b"].clone(), v["c"].clone()), (Ok(10.0), Ok(5.0), Ok(4.0)));

    let v = all(&[("a", "b"), ("b", "c"), ("c", "b"), ("d", "a + 1"), ("e", "5"), ("f", "f")]);
    assert_eq!(v["b"], Err("The values need each other: b → c → b".into()));
    assert_eq!(v["c"], v["b"]);
    assert_eq!(v["a"], Err("\"b\" has no valid value.".into()));
    assert_eq!(v["d"], Err("\"a\" has no valid value.".into()));
    assert_eq!(v["e"], Ok(5.0));
    assert_eq!(v["f"], Err("The values need each other: f → f".into()));

    let v = all(&[("a", "1"), ("a", "2"), ("b", "2 +"), ("c", "nobody")]);
    assert_eq!(v["a"], Err("There are two values called \"a\".".into()));
    assert_eq!(v["b"], Err("There is something missing at the end.".into()));
    assert_eq!(v["c"], Err("There is no value called \"nobody\".".into()));
}

#[test]
fn a_chain_of_thousands_needs_no_deep_stack() {
    let names: Vec<_> = (0..5000).map(|i| (format!("v{i}"), if i == 4999 { "7".into() } else { format!("v{}", i + 1) })).collect();
    let v = compute_all(&names, Unit::Millimeter);
    assert_eq!(v["v0"].as_ref().unwrap().value, 7.0);
}

#[test]
fn renaming_touches_only_the_name() {
    assert_eq!(rename("2 * d0 + d01 - sin(d0)", "d0", "Länge"), "2 * Länge + d01 - sin(Länge)");
    assert_eq!(rename("Größe+1", "Größe", "g"), "g+1");
    assert_eq!(rename("2 +", "d0", "x"), "2 +");
}

#[test]
fn names_that_can_be_given() {
    for good in ["Width", "d0", "_x", "Größe", "wall_2", "幅"] {
        assert!(check_name(good).is_ok(), "{good}");
    }
    for bad in ["", "2x", "a b", "a-b", "sin", "mm", "pi", "in", "m", &"x".repeat(61)] {
        assert!(check_name(bad).is_err(), "{bad}");
    }
}

#[test]
fn hostile_formulas_end_quickly_with_a_text() {
    for n in [50, 400, 499] {
        assert!(length(&format!("{}1{}", "(".repeat(n), ")".repeat(n))).is_err());
    }
    assert!(length(&"2^".repeat(400)).is_err());
    assert!(length(&format!("{}1", "-".repeat(900))).is_ok());
    assert!(length(&"1".repeat(MAX_LENGTH)).is_err());
    assert!(length(&"1".repeat(MAX_LENGTH + 1)).is_err());
    assert!(length(&"abs(".repeat(240)).is_err());
}

/// Random strings from the pieces of formulas: whatever comes, there is a result or a text, never a panic.
#[test]
fn random_input_never_panics() {
    let parts = ["1", "2.5", ",", ";", "+", "-", "*", "/", "^", "(", ")", "sin", "max(", "round(", "d0", "Width", " ", "in", "\"", "°", "ä", "0", ".", "pi", "min(", "😀", "1/2", "mm", "sqrt("];
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut worked = 0;
    for _ in 0..200_000 {
        let mut s = String::new();
        for _ in 0..1 + seed % 12 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            s.push_str(parts[(seed >> 20) as usize % parts.len()]);
        }
        seed = seed.wrapping_add(1);
        for unit in [Unit::Millimeter, Unit::Inch] {
            match length_in(&s, unit) {
                Ok(v) => {
                    assert!(v.is_finite(), "{s}");
                    worked += 1;
                }
                Err(e) => assert!(!e.is_empty(), "{s}"),
            }
        }
    }
    assert!(worked > 1000, "only {worked} random formulas made sense, the test says little");
}
