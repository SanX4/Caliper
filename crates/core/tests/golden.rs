//! Compares our results with those of the original app's functions. The
//! fixtures come from `node scripts/golden/build.mjs`.

use caliper_core::calendar::Calendar;
use caliper_core::recurrence::{Cycle, MonthlyAnchor, Schedule};
use chrono::NaiveDate;
use serde_json::Value;

fn day(v: &Value) -> Option<NaiveDate> {
    v.as_str().map(|s| s.parse().unwrap())
}

fn schedule(cfg: &Value) -> Schedule {
    let names = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
    let weekdays =
        names.iter().enumerate().filter(|(_, n)| cfg[n] == true).fold(0, |bits, (i, _)| bits | 1 << i);
    Schedule {
        calendar: Calendar::Gregorian,
        cycle: match cfg["repeatCycle"].as_str().unwrap() {
            "DAILY" => Cycle::Daily,
            "WEEKLY" => Cycle::Weekly,
            "MONTHLY" => Cycle::Monthly,
            _ => Cycle::Yearly,
        },
        every: cfg["repeatEvery"].as_u64().unwrap() as u32,
        weekdays,
        anchor: match (cfg["monthlyWeekOfMonth"].as_i64(), cfg["monthlyWeekday"].as_u64()) {
            (Some(n), Some(w)) => MonthlyAnchor::NthWeekday { n: n as i32, weekday: w as u32 },
            _ if cfg["monthlyLastDay"] == true => MonthlyAnchor::LastDay,
            _ => MonthlyAnchor::StartDay,
        },
        start: day(&cfg["startDate"]),
        until: day(&cfg["repeatUntilDay"]),
        last_created: day(&cfg["lastTaskCreationDay"]),
        from_completion: cfg["repeatFromCompletionDate"] == true,
        skipped: cfg["deletedInstanceDates"]
            .as_array()
            .map(|a| a.iter().filter_map(day).collect())
            .unwrap_or_default(),
    }
}

#[test]
fn recurrence_matches_the_original() {
    let rows: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/recurrence.json")).unwrap();
    let mut wrong = Vec::new();
    for row in &rows {
        let s = schedule(&row["cfg"]);
        let from = day(&row["from"]).unwrap();
        let ours = [
            ("next", s.next(from, row["inclusive"] == true)),
            ("newest", s.newest_due(from)),
            ("first", s.first()),
            ("created", s.next_created(from)),
        ];
        for (name, got) in ours {
            if got != day(&row[name]) {
                wrong.push(format!("{name}: got {got:?}, original {} for {row}", row[name]));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {} differ:\n{}", wrong.len(), rows.len() * 4, wrong[..wrong.len().min(8)].join("\n"));
}

#[test]
fn quick_add_matches_the_original() {
    use chrono::NaiveDateTime;
    use caliper_core::quick_add::{parse, Context, Moment};
    use serde_json::json;

    // The archived project of the generator is left out: callers filter those.
    let lists: Value =
        serde_json::from_str(include_str!("fixtures/quick_add_lists.json")).unwrap();
    let own = |name: &str| -> Vec<(String, String)> {
        serde_json::from_value(lists[name].clone()).unwrap()
    };
    let (tags, projects) = (own("tags"), own("projects"));
    let rows: Vec<Value> = serde_json::from_str(include_str!("fixtures/quick_add.json")).unwrap();
    let mut wrong = Vec::new();
    for row in &rows {
        let now =
            NaiveDateTime::parse_from_str(row["now"].as_str().unwrap(), "%Y-%m-%dT%H:%M").unwrap();
        let context = Context {
            now,
            calendar: Calendar::Gregorian,
            day_first: false,
            tags: &tags,
            projects: &projects,
        };
        let p = parse(row["input"].as_str().unwrap(), &context);
        // Without a time the original keeps an arbitrary hour, so only the day
        // is compared then.
        let ours = |m: Option<Moment>| match m {
            Some(Moment { date, time: Some(t) }) => json!(format!("{date}T{}", t.format("%H:%M"))),
            Some(Moment { date, time: None }) => json!(date.to_string()),
            None => Value::Null,
        };
        let theirs = |at: &str, has_time: &str| match row[at].as_str() {
            Some(s) if row[has_time] == true => json!(s),
            Some(s) => json!(s[..10]),
            None => Value::Null,
        };
        let repeat = p.repeat.map(|r| match (r.cycle, r.every, r.weekdays) {
            (Cycle::Weekly, 1, Some(0b011_1110)) => "MONDAY_TO_FRIDAY".to_string(),
            (Cycle::Daily, 1, _) => "DAILY".into(),
            (Cycle::Weekly, 1, _) => "WEEKLY_CURRENT_WEEKDAY".into(),
            (Cycle::Monthly, 1, _) => "MONTHLY_CURRENT_DATE".into(),
            (Cycle::Yearly, 1, _) => "YEARLY_CURRENT_DATE".into(),
            (cycle, n, _) => format!("{cycle:?}/{n}").to_uppercase(),
        });
        let spans: Vec<String> = p
            .spans
            .iter()
            .map(|s| format!("{}:{}-{}", format!("{:?}", s.kind).to_lowercase(), s.start, s.end))
            .collect();
        // The original lists a tag twice when it is typed twice. We do not.
        let mut their_tags = row["tags"].as_array().cloned().unwrap_or_default();
        their_tags.dedup();
        let checks = [
            ("title", json!(p.title), row["title"].clone()),
            ("priority", json!(p.priority), row["priority"].clone()),
            ("estimate", json!(p.estimate_ms), row["estimate"].clone()),
            ("spent", json!(p.spent_ms), row["spent"].clone()),
            ("due", ours(p.due), theirs("due", "dueHasTime")),
            ("deadline", ours(p.deadline), theirs("deadline", "deadlineHasTime")),
            ("project", json!(p.project_id), row["project"].clone()),
            ("tags", json!(p.tag_ids), json!(their_tags)),
            ("newTags", json!(p.new_tags), if row["newTags"].is_null() { json!([]) } else { row["newTags"].clone() }),
            ("repeat", json!(repeat), row["repeat"].clone()),
            ("spans", json!(spans.join(" ")), json!(row["ranges"].as_str().unwrap_or(""))),
        ];
        // Where the target month is shorter, the original's dates spill over into
        // the month after ("in 1 month" on January 31st gives March 3rd). We
        // stay on the last day, as both apps do for repeating tasks.
        let input = row["input"].as_str().unwrap();
        let spills = match row["now"].as_str().unwrap() {
            "2025-01-31T09:00" => input.contains("month") && !input.contains("every"),
            "2028-02-29T23:30" => row["repeat"].as_str().is_some_and(|r| r.starts_with("YEARLY")),
            _ => false,
        };
        for (name, got, want) in checks {
            if name == "due" && spills {
                let clamped = ["2025-02-28", "2029-02-28"].map(|d| got.as_str().is_some_and(|g| g.starts_with(d)));
                assert!(got == want || clamped.contains(&true), "{input}: {got}");
            } else if got != want {
                wrong.push(format!("{} {:?} {name}: got {got}, original {want}", row["now"], row["input"]));
            }
        }
    }
    assert!(wrong.is_empty(), "{} fields differ in {} cases:\n{}", wrong.len(), rows.len(), wrong[..wrong.len().min(60)].join("\n"));
}
