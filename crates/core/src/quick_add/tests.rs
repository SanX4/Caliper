use super::*;
use chrono::Timelike;
use serde::de::DeserializeOwned;

/// The Persian inputs, with what should come out, are in a data file.
fn data<T: DeserializeOwned>(section: &str) -> T {
    static ALL: std::sync::LazyLock<serde_json::Value> = std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!("../../tests/fixtures/persian.json")).unwrap()
    });
    T::deserialize(&ALL[section]).unwrap()
}

/// Wednesday 24 Dey 1404 (14 January 2026), 10:20.
fn run(input: &str) -> Parsed {
    let now = NaiveDate::from_ymd_opt(2026, 1, 14).unwrap().and_hms_opt(10, 20, 0).unwrap();
    let context = Context {
        now,
        calendar: Calendar::Jalali,
        day_first: false,
        tags: &data::<Vec<_>>("tags"),
        projects: &data::<Vec<_>>("projects"),
    };
    parse(input, &context)
}

fn due(input: &str) -> String {
    let p = run(input);
    let Some(d) = p.due else { return format!("none|{}", p.title) };
    let (y, m, day) = Calendar::Jalali.ymd(d.date);
    let time = d.time.map(|t| format!(" {:02}:{:02}", t.hour(), t.minute())).unwrap_or_default();
    format!("{y}/{m}/{day}{time}|{}", p.title)
}

#[test]
fn persian_dates() {
    for (input, expected) in data::<Vec<(String, String)>>("dates") {
        assert_eq!(due(&input), expected, "for {input:?}");
    }
}

#[test]
fn persian_repeats() {
    #[derive(serde::Deserialize)]
    struct Case {
        input: String,
        cycle: Cycle,
        every: u32,
        weekdays: Option<Vec<u32>>,
        title: String,
        due: Option<(i32, u32, u32)>,
    }
    for c in data::<Vec<Case>>("repeats") {
        let p = run(&c.input);
        let r = p.repeat.unwrap_or_else(|| panic!("no repeat in {:?}", c.input));
        let weekdays = c.weekdays.map(|days| days.iter().fold(0, |mask, day| mask | 1 << day));
        let due = p.due.map(|d| Calendar::Jalali.ymd(d.date));
        assert_eq!(
            (r.cycle, r.every, r.weekdays, p.title, due),
            (c.cycle, c.every, weekdays, c.title, c.due),
            "for {:?}",
            c.input
        );
    }
}

#[test]
fn persian_tokens_together() {
    #[derive(serde::Deserialize)]
    struct Case {
        input: String,
        title: String,
        new_tag: String,
    }
    let c: Case = data("together");
    let p = run(&c.input);
    assert_eq!(p.title, c.title);
    assert_eq!(p.tag_ids, ["t1"]);
    assert_eq!(p.new_tags, [c.new_tag]);
    assert_eq!(p.project_id.as_deref(), Some("p1"));
    assert_eq!(p.estimate_ms, Some(45 * 60_000));
    assert_eq!(p.priority, Some(3));
}

#[test]
fn persian_durations() {
    for (input, title, minutes) in data::<Vec<(String, String, Option<i64>)>>("durations") {
        let p = run(&input);
        assert_eq!((p.title, p.estimate_ms.map(|ms| ms / 60_000)), (title, minutes), "{input:?}");
    }
}

#[test]
fn spans_count_utf16_units() {
    let p = run(&data::<String>("after_emoji"));
    assert_eq!(p.spans, [Span { kind: TokenKind::Due, start: 8, end: 13 }]);
}

#[test]
fn odd_input_never_panics() {
    let mut pieces = vec![
        "@", "#", "+", "!", "t", "1", "99", "h", "m", "/", ":", " ", "p1", "\u{200c}", "\u{1f600}",
        "every", "31st", ".",
    ];
    let persian: Vec<String> = data("pieces");
    pieces.extend(persian.iter().map(String::as_str));
    let mut seed = 7u64;
    for _ in 0..40_000 {
        let mut s = String::new();
        for _ in 0..(seed % 9) {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            s.push_str(pieces[(seed >> 33) as usize % pieces.len()]);
        }
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) >> 1;
        run(&s);
    }
}
