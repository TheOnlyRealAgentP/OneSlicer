//! Days and months out of seconds since 1970 and the hours a place is away from Greenwich.

/// Days since 1970 as year, month, day.
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days.clamp(-100_000_000, 100_000_000) + 719_468; let era = z.div_euclid(146_097); let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; (yoe + era * 400 + i64::from(m <= 2), m as u32, (doy - (153 * mp + 2) / 5 + 1) as u32)
}
pub fn from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - i64::from(m <= 2); let era = y.div_euclid(400); let yoe = y.rem_euclid(400); let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1; era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}
/// the day a second lies in; `tz`: minutes east of Greenwich
pub fn day_of(seconds: i64, tz: i32) -> i64 { (seconds.clamp(-1 << 45, 1 << 45) + i64::from(tz) * 60).div_euclid(86_400) }
pub fn text(days: i64) -> String { let (y, m, d) = civil(days); format!("{y:04}-{m:02}-{d:02}") }
pub fn read(t: &str) -> Option<i64> {
    let mut p = t.trim().split('-'); let (y, m, d) = (p.next()?, p.next()?, p.next()?); if p.next().is_some() || y.len() != 4 { return None }
    let (y, m, d) = (y.parse::<i64>().ok()?, m.parse::<u32>().ok()?, d.parse::<u32>().ok()?);
    let n = ((1..=12).contains(&m) && (1..=31).contains(&d)).then(|| from_civil(y, m, d))?; (civil(n) == (y, m, d)).then_some(n)
}
pub fn is_day(t: &str) -> bool { read(t).is_some() }
pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
/// How days and times are written where the person is. The device tells it ("when" in a question); without that it follows the country.
#[derive(Clone, Debug, PartialEq)]
pub struct Style { months: [String; 12], /** "{m} {d}" */ day: String, /** "{m} {d}, {y}" */ year: String, /** twelve hours, and what stands behind them */ half: Option<[String; 2]> }
impl Style {
    pub fn of(when: &serde_json::Value, region: &str) -> Style {
        let first = matches!(region, "US" | "PH" | "PR" | "GU"); let twelve = matches!(region, "US" | "CA" | "AU" | "NZ" | "PH" | "PR" | "GU" | "IN" | "PK" | "EG" | "SA");
        let t = |k: &str, or: &str| when[k].as_str().filter(|p| p.contains("{d}") && p.contains("{m}")).unwrap_or(or).to_string(); let half = |i: usize, or: &str| when["half"][i].as_str().filter(|t| !t.is_empty()).unwrap_or(or).to_string();
        Style { months: std::array::from_fn(|i| when["months"][i].as_str().filter(|m| !m.is_empty()).unwrap_or(MONTHS[i]).to_string()), day: t("day", if first { "{m} {d}" } else { "{d} {m}" }), year: t("year", if first { "{m} {d}, {y}" } else { "{d} {m} {y}" }), half: when["twelve"].as_bool().unwrap_or(twelve).then(|| [half(0, "AM"), half(1, "PM")]) }
    }
    /// "today", "yesterday", "December 27", with the year when it is another one than `today`'s
    pub fn day(&self, days: i64, today: i64) -> String {
        let (y, m, d) = civil(days);
        match today - days { 0 => "today".into(), 1 => "yesterday".into(), _ => (if y == civil(today).0 { &self.day } else { &self.year }).replace("{m}", &self.months[m as usize - 1]).replace("{d}", &d.to_string()).replace("{y}", &y.to_string()) }
    }
    /// the seconds of a day as "9:40 PM" or "21:40"
    pub fn time(&self, s: i64) -> String { let (h, m) = (s.rem_euclid(86_400) / 3600, s.rem_euclid(3600) / 60); match &self.half { Some(t) => format!("{}:{m:02} {}", (h + 11) % 12 + 1, t[usize::from(h >= 12)]), None => format!("{h:02}:{m:02}") } }
    pub fn month(&self, y: &str, m: usize) -> Option<String> { Some(format!("{} {y}", self.months.get(m.checked_sub(1)?)?)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn days_there_and_back() {
        for (t, n) in [("1970-01-01", 0), ("2000-02-29", 11_016), ("2026-12-31", 20_818), ("1969-12-31", -1)] { assert_eq!((read(t), text(n).as_str()), (Some(n), t)) }
        for n in -200_000..200_000 { let (y, m, d) = civil(n); assert_eq!(from_civil(y, m, d), n) }
        for t in ["", "2026-13-01", "2026-02-30", "26-01-01", "2026-1", "2026-01-01-01", "today"] { assert_eq!(read(t), None, "{t}") }
        // eleven in the evening in Utah is the next day in Greenwich
        assert_eq!((text(day_of(1_798_700_000, 0)), text(day_of(1_798_696_800, -420))), ("2026-12-31".into(), "2026-12-30".into()));
        let s = |r: &str| Style::of(&serde_json::Value::Null, r); let four = |s: &Style| (s.day(20_818, 20_818), s.day(20_817, 20_818), s.day(20_800, 20_818), s.day(20_000, 20_818)); let is = |a: [&str; 4]| (a[0].to_string(), a[1].to_string(), a[2].to_string(), a[3].to_string());
        assert_eq!(four(&s("GB")), is(["today", "yesterday", "13 December", "4 October 2024"])); assert_eq!(four(&s("US")), is(["today", "yesterday", "December 13", "October 4, 2024"]));
        // what the device says goes before the country, and nonsense does no harm
        let de = Style::of(&serde_json::json!({"months": ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"], "day": "{d}. {m}", "year": "{d}. {m} {y}", "twelve": false}), "US"); assert_eq!((de.day(20_800, 20_818), de.day(20_000, 20_818), de.time(78_000), de.month("2026", 12)), ("13. Dezember".into(), "4. Oktober 2024".into(), "21:40".into(), Some("Dezember 2026".into())));
        let odd = Style::of(&serde_json::json!({"months": 5, "day": "today", "year": [], "twelve": "x", "half": ["", 3]}), "US"); assert_eq!(odd, s("US")); assert_eq!([0, 43_200, 78_000, 3_599].map(|t| odd.time(t)), ["12:00 AM", "12:00 PM", "9:40 PM", "12:59 AM"]); assert_eq!((odd.month("2026", 0), odd.month("2026", 13)), (None, None));
    }
}
