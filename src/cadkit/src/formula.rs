//! Names and simple formulas: `Width = 2 * d0`, `40 - 2 * wall`, `1 1/2 in`, `round(d / 3; 0.5)`.
//!
//! A length knows that it is a length. A plain number becomes one, in the unit of the design, where a length is needed:
//! in an inch design `Width + 1` adds one inch, while `2 * Width` only doubles. Angles are in degrees.
//!
//! Formulas also come with saved designs from anywhere, so their length, nesting and work are limited.

use crate::text::Text;
use std::collections::HashMap;
use std::ops::Range;

/// Longest formula in bytes.
pub const MAX_LENGTH: usize = 1000;
/// Most names in one design.
pub const MAX_NAMES: usize = 5000;
const MAX_DEPTH: usize = 40;
const INCH: f64 = 25.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Millimeter,
    Inch,
}

impl Unit {
    pub fn millimeters(self) -> f64 {
        match self {
            Unit::Millimeter => 1.0,
            Unit::Inch => INCH,
        }
    }
}

/// What a value is needed for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// millimeters
    Length,
    /// degrees
    Angle,
    /// a count or a factor
    Plain,
}

/// A number and which power of a length it is: 0 for a plain number, 1 for a length, 2 for an area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantity {
    pub value: f64,
    pub power: i32,
}

impl Quantity {
    pub const fn plain(value: f64) -> Self {
        Quantity { value, power: 0 }
    }
    pub const fn length(value: f64) -> Self {
        Quantity { value, power: 1 }
    }

    /// The value for `kind`, a plain number read in `unit` where a length is needed.
    pub fn to(self, kind: Kind, unit: Unit) -> Result<f64, Text> {
        let v = match (kind, self.power) {
            (Kind::Length, 1) | (Kind::Angle | Kind::Plain, 0) => self.value,
            (Kind::Length, 0) => self.value * unit.millimeters(),
            (Kind::Length, 2) => return Err(Text::new("This is an area, not a length.")),
            (Kind::Length, _) => return Err(Text::new("This is not a length.")),
            (Kind::Angle, _) => return Err(Text::new("This is a length, not an angle.")),
            (Kind::Plain, _) => return Err(Text::new("This is a length. A plain number is needed.")),
        };
        if v.is_finite() { Ok(v) } else { Err(Text::new("The result is too large.")) }
    }
}

/// What is wrong, and where in the formula (bytes).
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub at: Range<usize>,
    pub text: Text,
}

fn problem<T>(at: Range<usize>, text: Text) -> Result<T, Problem> {
    Err(Problem { at, text })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Function {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sqrt,
    Abs,
    Round,
    Floor,
    Ceil,
    Min,
    Max,
}

impl Function {
    const ALL: [(&'static str, Function, Range<usize>); 13] = [
        ("sin", Function::Sin, 1..2),
        ("cos", Function::Cos, 1..2),
        ("tan", Function::Tan, 1..2),
        ("asin", Function::Asin, 1..2),
        ("acos", Function::Acos, 1..2),
        ("atan", Function::Atan, 1..2),
        ("sqrt", Function::Sqrt, 1..2),
        ("abs", Function::Abs, 1..2),
        ("round", Function::Round, 1..3),
        ("floor", Function::Floor, 1..2),
        ("ceil", Function::Ceil, 1..2),
        ("min", Function::Min, 1..21),
        ("max", Function::Max, 1..21),
    ];

    fn find(name: &str) -> Option<&'static (&'static str, Function, Range<usize>)> {
        static TABLE: [(&str, Function, Range<usize>); 13] = Function::ALL;
        TABLE.iter().find(|f| f.0 == name)
    }
}

/// Words that cannot be the name of a value.
fn is_reserved(name: &str) -> bool {
    name == "pi" || Function::find(name).is_some() || unit_of(name).is_some()
}

fn unit_of(word: &str) -> Option<Quantity> {
    Some(match word {
        "mm" => Quantity::length(1.0),
        "cm" => Quantity::length(10.0),
        "m" => Quantity::length(1000.0),
        "in" | "\"" => Quantity::length(INCH),
        "ft" | "'" => Quantity::length(12.0 * INCH),
        "deg" | "°" => Quantity::plain(1.0),
        "rad" => Quantity::plain(180.0 / std::f64::consts::PI),
        _ => return None,
    })
}

/// Is this a name a value can have? Letters, digits and `_`, not starting with a digit.
pub fn check_name(name: &str) -> Result<(), Text> {
    let mut chars = name.chars();
    let start = chars.next().is_some_and(|c| c.is_alphabetic() || c == '_');
    if name.is_empty() {
        Err(Text::new("The name is empty."))
    } else if name.len() > 60 {
        Err(Text::new("The name is too long."))
    } else if !start || !chars.all(|c| c.is_alphanumeric() || c == '_') {
        Err(Text::new("A name has letters, digits and _, and starts with a letter."))
    } else if is_reserved(name) {
        Err(Text::new("\"%1%\" already has a meaning in formulas.").with(name))
    } else {
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(f64),
    Word(String),
    Sign(char),
}

fn tokens(source: &str) -> Result<Vec<(Token, Range<usize>)>, Problem> {
    let mut out: Vec<(Token, Range<usize>)> = Vec::new();
    // for every open bracket: does it hold the values of a function? There a comma separates, elsewhere it is a decimal comma
    let mut brackets: Vec<bool> = Vec::new();
    let mut rest = source.char_indices().peekable();
    while let Some((at, c)) = rest.next() {
        if c.is_whitespace() {
            continue;
        }
        let token = if c.is_ascii_digit() || (c == '.' && rest.peek().is_some_and(|n| n.1.is_ascii_digit())) {
            let mut digits = String::from(c);
            let mut point = c == '.';
            while let Some(&(_, n)) = rest.peek() {
                let separator = n == '.' || (n == ',' && !brackets.last().is_some_and(|f| *f));
                if n.is_ascii_digit() {
                    digits.push(n);
                } else if separator && !point {
                    // only a separator with a digit behind it belongs to the number
                    let mut ahead = rest.clone();
                    ahead.next();
                    if n == ',' && !ahead.peek().is_some_and(|x| x.1.is_ascii_digit()) {
                        break;
                    }
                    point = true;
                    digits.push('.');
                } else {
                    break;
                }
                rest.next();
            }
            match digits.parse::<f64>() {
                Ok(v) if v.is_finite() => Token::Number(v),
                _ => return problem(at..at + digits.len(), Text::new("This number can't be read.")),
            }
        } else if c.is_alphabetic() || c == '_' {
            let mut word = String::from(c);
            while let Some(&(_, n)) = rest.peek() {
                if !n.is_alphanumeric() && n != '_' {
                    break;
                }
                word.push(n);
                rest.next();
            }
            Token::Word(word)
        } else {
            match c {
                '"' | '\'' | '°' => Token::Word(c.into()),
                '”' | '″' => Token::Word("\"".into()),
                '’' | '′' => Token::Word("'".into()),
                '×' | '·' | '*' => Token::Sign('*'),
                '÷' | '/' => Token::Sign('/'),
                '−' | '–' | '-' => Token::Sign('-'),
                '+' | '^' | ';' | ',' => Token::Sign(c),
                '(' => {
                    brackets.push(matches!(out.last(), Some((Token::Word(_), _))));
                    Token::Sign('(')
                }
                ')' => {
                    brackets.pop();
                    Token::Sign(')')
                }
                _ => return problem(at..at + c.len_utf8(), Text::new("\"%1%\" has no meaning here.").with(c)),
            }
        };
        let end = rest.peek().map_or(source.len(), |n| n.0);
        out.push((token, at..end));
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Value(Quantity),
    Name(usize),
    Negate,
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Call(Function, usize),
}

/// A formula that has been read and can be computed. Kept as a list of operations, so that computing never recurses.
#[derive(Clone, Debug)]
pub struct Formula {
    code: Vec<(Op, Range<usize>)>,
    names: Vec<(String, Range<usize>)>,
}

struct Parser<'a> {
    tokens: &'a [(Token, Range<usize>)],
    next: usize,
    end: usize,
    depth: usize,
    code: Vec<(Op, Range<usize>)>,
    names: Vec<(String, Range<usize>)>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.next).map(|t| &t.0)
    }
    fn at(&self) -> Range<usize> {
        self.tokens.get(self.next).map_or(self.end..self.end, |t| t.1.clone())
    }
    fn takes(&mut self, sign: char) -> bool {
        let yes = self.peek() == Some(&Token::Sign(sign));
        self.next += usize::from(yes);
        yes
    }
    fn number(&self, ahead: usize) -> Option<f64> {
        match self.tokens.get(self.next + ahead)?.0 {
            Token::Number(v) => Some(v),
            _ => None,
        }
    }
    fn unit(&self, ahead: usize) -> Option<Quantity> {
        match &self.tokens.get(self.next + ahead)?.0 {
            Token::Word(w) => unit_of(w),
            _ => None,
        }
    }

    fn sum(&mut self) -> Result<(), Problem> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return problem(self.at(), Text::new("Too many brackets."));
        }
        self.product()?;
        loop {
            let at = self.at();
            let op = if self.takes('+') {
                Op::Add
            } else if self.takes('-') {
                Op::Subtract
            } else {
                break;
            };
            self.product()?;
            self.code.push((op, at));
        }
        self.depth -= 1;
        Ok(())
    }

    fn product(&mut self) -> Result<(), Problem> {
        self.signed()?;
        loop {
            let at = self.at();
            let op = if self.takes('*') {
                Op::Multiply
            } else if self.takes('/') {
                Op::Divide
            } else {
                break;
            };
            self.signed()?;
            self.code.push((op, at));
        }
        Ok(())
    }

    fn signed(&mut self) -> Result<(), Problem> {
        let at = self.at();
        let mut negative = false;
        loop {
            if self.takes('-') {
                negative = !negative;
            } else if !self.takes('+') {
                break;
            }
        }
        self.atom()?;
        let power = self.at();
        if self.takes('^') {
            // the exponent may have a sign and a power of its own: 2^-1, 2^3^2 = 2^9
            self.depth += 1;
            if self.depth > MAX_DEPTH {
                return problem(power, Text::new("Too many brackets."));
            }
            self.signed()?;
            self.depth -= 1;
            self.code.push((Op::Power, power));
        }
        if negative {
            self.code.push((Op::Negate, at));
        }
        Ok(())
    }

    fn atom(&mut self) -> Result<(), Problem> {
        let at = self.at();
        match self.peek().cloned() {
            Some(Token::Number(first)) => {
                self.next += 1;
                let slash = |p: &Self, ahead: usize| matches!(p.tokens.get(p.next + ahead), Some((Token::Sign('/'), _)));
                let mut value = first;
                // 1 1/2 in and 1/2 in, as inch rulers are read: the unit belongs to the whole fraction
                if let (Some(a), true, Some(b)) = (self.number(0), slash(self, 1), self.number(2)) {
                    if b == 0.0 {
                        return problem(self.tokens[self.next + 2].1.clone(), Text::new("Division by zero."));
                    }
                    value += a / b;
                    self.next += 3;
                } else if let (true, Some(b), Some(_)) = (slash(self, 0), self.number(1), self.unit(2)) {
                    if b == 0.0 {
                        return problem(self.tokens[self.next + 1].1.clone(), Text::new("Division by zero."));
                    }
                    value /= b;
                    self.next += 2;
                }
                let mut quantity = Quantity::plain(value);
                if let Some(unit) = self.unit(0) {
                    quantity = Quantity { value: value * unit.value, power: unit.power };
                    self.next += 1;
                }
                let end = self.tokens[self.next - 1].1.end;
                self.code.push((Op::Value(quantity), at.start..end));
                Ok(())
            }
            Some(Token::Word(word)) => {
                self.next += 1;
                if let Some((_, function, count)) = Function::find(&word) {
                    if !self.takes('(') {
                        return problem(at, Text::new("%1% needs brackets: %1%(…)").with(&word));
                    }
                    let mut n = 0;
                    if !self.takes(')') {
                        loop {
                            self.sum()?;
                            n += 1;
                            if self.takes(')') {
                                break;
                            }
                            if !self.takes(';') && !self.takes(',') {
                                return problem(self.at(), Text::new("A closing bracket is missing."));
                            }
                        }
                    }
                    if !count.contains(&n) {
                        return problem(at, Text::new("%1% can't take %2% values.").with(&word).with(n));
                    }
                    self.code.push((Op::Call(*function, n), at));
                } else if word == "pi" {
                    self.code.push((Op::Value(Quantity::plain(std::f64::consts::PI)), at));
                } else if unit_of(&word).is_some() {
                    return problem(at, Text::new("There is no number before \"%1%\".").with(&word));
                } else {
                    self.code.push((Op::Name(self.names.len()), at.clone()));
                    self.names.push((word, at));
                }
                Ok(())
            }
            Some(Token::Sign('(')) => {
                self.next += 1;
                self.sum()?;
                if self.takes(')') { Ok(()) } else { problem(self.at(), Text::new("A closing bracket is missing.")) }
            }
            Some(Token::Sign(c)) => problem(at, Text::new("There is a number missing before \"%1%\".").with(c)),
            None => problem(at, Text::new("There is something missing at the end.")),
        }
    }
}

impl Formula {
    pub fn parse(source: &str) -> Result<Self, Problem> {
        if source.len() > MAX_LENGTH {
            return problem(0..0, Text::new("The formula is too long."));
        }
        let tokens = tokens(source)?;
        if tokens.is_empty() {
            return problem(0..source.len(), Text::new("Type a number or a formula."));
        }
        let mut p = Parser { tokens: &tokens, next: 0, end: source.len(), depth: 0, code: Vec::new(), names: Vec::new() };
        p.sum()?;
        if let Some((token, at)) = tokens.get(p.next) {
            return match token {
                Token::Sign(')') => problem(at.clone(), Text::new("There is one closing bracket too many.")),
                _ => problem(at.clone(), Text::new("There is a sign missing here, such as + or *.")),
            };
        }
        Ok(Formula { code: p.code, names: p.names })
    }

    /// The names this formula uses, in the order they appear.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(|n| n.0.as_str())
    }

    /// Is it just a number with a unit?
    pub fn is_length(&self) -> bool {
        self.names.is_empty() && self.code.len() <= 3 && self.compute(Unit::Millimeter, |_| None).is_ok_and(|q| q.power == 1)
    }
    /// Is it just a number, typed as such? Then nothing needs to be kept but its value.
    pub fn is_number(&self) -> bool {
        matches!(self.code[..], [(Op::Value(_), _)] | [(Op::Value(_), _), (Op::Negate, _)])
    }

    /// What somebody typed who sees the design in another unit than the one it was made in: numbers that stand for a length there get
    /// that unit written behind them, factors stay as they are. None when that can't be told.
    pub fn typed_in(source: &str, seen: Unit, own: Unit, value_of: impl Fn(&str) -> Option<Quantity>) -> Option<String> {
        let source = source.trim();
        let value = |s: &str, unit: Unit| Formula::parse(s).ok()?.compute(unit, &value_of).ok()?.to(Kind::Length, unit).ok();
        let wanted = value(source, seen)?;
        let same = |v: Option<f64>| v.is_some_and(|v| (v - wanted).abs() <= 1e-9 * wanted.abs().max(1.0));
        if seen == own || same(value(source, own)) { return Some(source.into()) }
        let word = if seen == Unit::Inch { " in" } else { " mm" };
        let mut out = source.to_string();
        // the places behind each number, from the last to the first
        let b = source.as_bytes();
        let mut ends = Vec::new();
        let mut k = 0;
        while k < b.len() {
            let inside = k > 0 && (b[k - 1].is_ascii_alphanumeric() || b[k - 1] == b'_' || b[k - 1] == b'.' || b[k - 1] >= 128);
            if b[k].is_ascii_digit() && !inside {
                while k < b.len() && (b[k].is_ascii_digit() || b[k] == b'.') { k += 1 }
                ends.push(k);
            } else { k += 1 }
        }
        for at in ends.into_iter().rev() {
            if same(value(&out, own)) { break }
            let mut with = out.clone();
            with.insert_str(at, word);
            // still a length, and still the same one for the person who typed it
            if same(value(&with, seen)) { out = with }
        }
        same(value(&out, own)).then_some(out)
    }

    pub fn compute(&self, unit: Unit, value_of: impl Fn(&str) -> Option<Quantity>) -> Result<Quantity, Problem> {
        let mut stack: Vec<Quantity> = Vec::new();
        for (op, at) in &self.code {
            let fail = |text| Problem { at: at.clone(), text };
            let result = match *op {
                Op::Value(q) => q,
                Op::Name(i) => {
                    let name = &self.names[i].0;
                    value_of(name).ok_or_else(|| fail(Text::new("There is no value called \"%1%\".").with(name)))?
                }
                Op::Negate => {
                    let a = stack.pop().expect("the parser gives every sign its value");
                    Quantity { value: -a.value, ..a }
                }
                Op::Call(function, count) => {
                    let values = stack.split_off(stack.len() - count);
                    call(function, &values, unit).map_err(fail)?
                }
                _ => {
                    let b = stack.pop().expect("the parser gives every sign two values");
                    let a = stack.pop().expect("the parser gives every sign two values");
                    combine(*op, a, b, unit).map_err(fail)?
                }
            };
            if !result.value.is_finite() {
                return Err(fail(Text::new("The result is too large.")));
            }
            stack.push(result);
        }
        Ok(stack.pop().expect("a formula has a result"))
    }
}

/// Two values that are added or compared have to be the same kind of thing. A plain number becomes a length next to one.
fn alike(a: Quantity, b: Quantity, unit: Unit) -> Result<(Quantity, Quantity), Text> {
    let lift = |q: Quantity| Quantity::length(q.value * unit.millimeters());
    match (a.power, b.power) {
        (x, y) if x == y => Ok((a, b)),
        (0, 1) => Ok((lift(a), b)),
        (1, 0) => Ok((a, lift(b))),
        _ => Err(Text::new("A length and an area can't be added or compared.")),
    }
}

fn combine(op: Op, a: Quantity, b: Quantity, unit: Unit) -> Result<Quantity, Text> {
    Ok(match op {
        Op::Add | Op::Subtract => {
            let (a, b) = alike(a, b, unit)?;
            Quantity { value: if matches!(op, Op::Add) { a.value + b.value } else { a.value - b.value }, power: a.power }
        }
        Op::Multiply => Quantity { value: a.value * b.value, power: a.power + b.power },
        Op::Divide if b.value == 0.0 => return Err(Text::new("Division by zero.")),
        Op::Divide => Quantity { value: a.value / b.value, power: a.power - b.power },
        Op::Power => {
            if b.power != 0 {
                return Err(Text::new("An exponent can't be a length."));
            }
            if a.power != 0 && (b.value.fract() != 0.0 || b.value.abs() > 10.0) {
                return Err(Text::new("A length can only be raised to a small whole number."));
            }
            let value = a.value.powf(b.value);
            if value.is_nan() {
                return Err(Text::new("This has no result."));
            }
            Quantity { value, power: if a.power == 0 { 0 } else { a.power * b.value as i32 } }
        }
        _ => unreachable!("only signs with two values come here"),
    })
}

fn call(function: Function, values: &[Quantity], unit: Unit) -> Result<Quantity, Text> {
    let a = values[0];
    let plain = |f: fn(f64) -> f64| {
        if a.power != 0 {
            return Err(Text::new("This needs a plain number, not a length."));
        }
        let value = f(a.value);
        if value.is_nan() { Err(Text::new("This has no result.")) } else { Ok(Quantity::plain(value)) }
    };
    // exact at the angles people use, where the usual functions are off by a hair
    let turn = |f: fn(f64) -> f64, degrees: f64| {
        let v = f(degrees.to_radians());
        let near = (v * 2.0).round() / 2.0;
        if (v - near).abs() < 1e-14 { near } else { v }
    };
    match function {
        Function::Sin | Function::Cos | Function::Tan => {
            if a.power != 0 {
                return Err(Text::new("This needs an angle, not a length."));
            }
            let degrees = a.value % 360.0;
            let (sin, cos) = (turn(f64::sin, degrees), turn(f64::cos, degrees));
            Ok(Quantity::plain(match function {
                Function::Sin => sin,
                Function::Cos => cos,
                _ if cos == 0.0 => return Err(Text::new("This has no result.")),
                _ => sin / cos,
            }))
        }
        Function::Asin => plain(|v| v.asin().to_degrees()),
        Function::Acos => plain(|v| v.acos().to_degrees()),
        Function::Atan => plain(|v| v.atan().to_degrees()),
        Function::Sqrt => {
            if a.value < 0.0 {
                Err(Text::new("There is no square root of a negative number."))
            } else if a.power % 2 != 0 {
                Err(Text::new("The square root of a length is not a length."))
            } else {
                Ok(Quantity { value: a.value.sqrt(), power: a.power / 2 })
            }
        }
        Function::Abs => Ok(Quantity { value: a.value.abs(), ..a }),
        Function::Floor | Function::Ceil | Function::Round => {
            // whole millimeters, or whole inches in an inch design; round takes the step as a second value
            let whole = if a.power == 0 { 1.0 } else { unit.millimeters() };
            let (a, step) = match values.get(1) {
                Some(step) => {
                    let (a, step) = alike(a, *step, unit)?;
                    (a, step.value.abs())
                }
                None => (a, whole),
            };
            if step == 0.0 {
                return Err(Text::new("Division by zero."));
            }
            let n = a.value / step;
            let n = match function {
                Function::Floor => n.floor(),
                Function::Ceil => n.ceil(),
                _ => n.round(),
            };
            Ok(Quantity { value: n * step, power: a.power })
        }
        Function::Min | Function::Max => values[1..].iter().try_fold(a, |best, v| {
            let (best, v) = alike(best, *v, unit)?;
            let first = if function == Function::Min { best.value <= v.value } else { best.value >= v.value };
            Ok(if first { best } else { v })
        }),
    }
}

/// The same formula after a value got another name.
pub fn rename(source: &str, old: &str, new: &str) -> String {
    let Ok(formula) = Formula::parse(source) else { return source.into() };
    let mut out = String::with_capacity(source.len());
    let mut done = 0;
    for (name, at) in &formula.names {
        if name == old {
            out.push_str(&source[done..at.start]);
            out.push_str(new);
            done = at.start + old.len();
        }
    }
    out.push_str(&source[done..]);
    out
}

/// Computes all named values of a design, whatever their order. For every name its value or what is wrong with it.
pub fn compute_all(names: &[(String, String)], unit: Unit) -> HashMap<String, Result<Quantity, Text>> {
    let mut done: HashMap<String, Result<Quantity, Text>> = HashMap::new();
    let mut formulas: HashMap<&str, Formula> = HashMap::new();
    for (name, source) in names.iter().take(MAX_NAMES) {
        if formulas.contains_key(name.as_str()) || done.contains_key(name) {
            done.insert(name.clone(), Err(Text::new("There are two values called \"%1%\".").with(name)));
            continue;
        }
        match Formula::parse(source) {
            Ok(f) => drop(formulas.insert(name, f)),
            Err(p) => drop(done.insert(name.clone(), Err(p.text))),
        }
    }
    // each round of the stack computes a name or goes to one it needs, without recursion however long the chain is
    for (name, _) in names.iter().take(MAX_NAMES) {
        let mut path: Vec<&str> = vec![name];
        while let Some(&current) = path.last() {
            if done.contains_key(current) {
                path.pop();
                continue;
            }
            let Some(formula) = formulas.get(current) else {
                path.pop();
                continue;
            };
            let waiting = formula.names().find(|n| !done.contains_key(*n) && formulas.contains_key(n));
            if let Some(needed) = waiting {
                let needed: &str = formulas.get_key_value(needed).expect("just found").0;
                if let Some(start) = path.iter().position(|p| *p == needed) {
                    let circle = path[start..].iter().chain([&needed]).copied().collect::<Vec<_>>().join(" → ");
                    for p in &path[start..] {
                        done.insert((*p).into(), Err(Text::new("The values need each other: %1%").with(&circle)));
                    }
                } else {
                    path.push(needed);
                }
                continue;
            }
            let broken = formula.names().find(|n| matches!(done.get(*n), Some(Err(_))));
            let result = match broken {
                Some(n) => Err(Text::new("\"%1%\" has no valid value.").with(n)),
                None => formula.compute(unit, |n| done.get(n)?.as_ref().ok().copied()).map_err(|p| p.text),
            };
            done.insert(current.into(), result);
            path.pop();
        }
    }
    done
}
