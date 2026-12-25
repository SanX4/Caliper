//! Notifications: what they say, and what their buttons ask for.

use crate::words::{digits, word};
use caliper_core::settings::Language;
use caliper_core::Notice;
use serde::Serialize;
use serde_json::{json, Value};

const SNOOZE_MIN: u32 = 10;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Note {
    /// A new one takes the place of an earlier one about the same thing.
    pub tag: String,
    pub title: String,
    pub text: String,
    /// What they say, and what [`request`] is to be asked then.
    pub buttons: Vec<(String, String)>,
    /// The same for a click on the rest.
    pub click: String,
}

/// Somebody is back, and the timer ran on without them.
pub struct Away {
    pub task: String,
    pub title: String,
    pub minutes: i64,
}

pub fn describe_away(away: &Away, language: Language) -> Note {
    let say = |key| word(language, key).replace("{n}", &digits(language, &away.minutes.to_string()));
    Note {
        tag: "away".into(),
        title: say("notify.away"),
        text: say("notify.away.body").replace("{title}", &away.title),
        buttons: vec![
            (say("notify.away.off"), format!("away:{}:{}", away.task, away.minutes)),
            (say("notify.away.keep"), "keep:".into()),
        ],
        click: format!("task:{}", away.task),
    }
}

pub fn describe(notice: &Notice, language: Language) -> Note {
    let say = |key| word(language, key);
    let count = |n: i64| digits(language, &n.to_string());
    match notice {
        Notice::Task { id, title, due } => Note {
            tag: id.clone(),
            title: title.clone(),
            text: say("notify.due").replace("{time}", &digits(language, due.split('T').nth(1).unwrap_or(""))),
            buttons: vec![
                (say("task.start"), format!("start:{id}")),
                (say("notify.snooze").replace("{n}", &count(SNOOZE_MIN.into())), format!("snooze:{id}")),
                (say("task.complete"), format!("done:{id}")),
            ],
            click: format!("task:{id}"),
        },
        Notice::WorkOver => Note {
            tag: "focus".into(),
            title: say("focus.workOver"),
            text: say("focus.workOver.body"),
            buttons: vec![(say("focus.startBreak"), "next:".into()), (say("focus.end"), "stop:".into())],
            click: "focus:".into(),
        },
        Notice::TakeBreak(minutes) => Note {
            tag: "break".into(),
            title: say("focus.workOver"),
            text: say("notify.break").replace("{n}", &count(*minutes)),
            buttons: vec![(say("task.stop"), "pause:".into()), (say("notify.break.later"), "keep:".into())],
            click: "keep:".into(),
        },
        Notice::BreakOver => Note {
            tag: "focus".into(),
            title: say("focus.breakOver"),
            text: say("focus.breakOver.body"),
            buttons: vec![(say("focus.startWork"), "next:".into()), (say("focus.end"), "stop:".into())],
            click: "focus:".into(),
        },
        Notice::StillBusy { task, title, minutes } => Note {
            tag: "busy".into(),
            title: say("notify.busy"),
            text: say("notify.busy.body").replace("{n}", &count(*minutes)).replace("{title}", title),
            buttons: vec![
                (say("notify.busy.yes"), "busy:yes".into()),
                (say("task.stop"), "pause:".into()),
                (say("notify.away.off"), "busy:no".into()),
            ],
            click: format!("task:{task}"),
        },
    }
}

/// What a button or a click asks for.
#[derive(Debug, PartialEq)]
pub enum Request {
    Call(&'static str, Value),
    /// The app opens there, given as the UI's own route.
    Go(Value),
    Nothing,
}

pub fn request(arguments: &str) -> Request {
    let (verb, id) = arguments.split_once(':').unwrap_or((arguments, ""));
    match verb {
        "task" => Request::Go(json!({ "task": id })),
        "focus" => Request::Go(json!({ "view": "focus" })),
        "start" => Request::Call("timer", json!({ "action": "start", "task": id })),
        "done" => Request::Call("update_tasks", json!({ "tasks": [{ "id": id, "done": true }] })),
        "snooze" => Request::Call("snooze", json!({ "task": id, "minutes": SNOOZE_MIN })),
        "next" | "stop" => Request::Call("focus", json!({ "action": verb })),
        "hold" => Request::Call("focus", json!({ "action": "pause" })),
        "resume" => Request::Call("focus", json!({ "action": "resume" })),
        "pause" => Request::Call("timer", json!({ "action": "stop" })),
        "busy" => Request::Call("still_busy", json!({ "yes": id == "yes" })),
        "away" => match id.split_once(':') {
            Some((task, minutes)) => {
                let minutes: i64 = minutes.parse().unwrap_or(0);
                Request::Call("was_away", json!({ "task": task, "minutes": minutes }))
            }
            None => Request::Nothing,
        },
        _ => Request::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_note_says_all_and_every_button_does_something() {
        let task = || ("a1".to_string(), "Write".to_string());
        let ((id, title), (other, same)) = (task(), task());
        for notice in [
            Notice::Task { id, title, due: "2026-03-04T10:05".into() },
            Notice::WorkOver,
            Notice::BreakOver,
            Notice::TakeBreak(60),
            Notice::StillBusy { task: other, title: same, minutes: 120 },
        ] {
            for language in [Language::En, Language::Fa] {
                let note = describe(&notice, language);
                let all = format!("{note:?}");
                assert!(!["{n}", "{time}", "{title}", "{app}"].iter().any(|gap| all.contains(gap)), "{all}");
                assert!(!note.buttons.iter().any(|(text, _)| text.contains('.')), "a missing word: {all}");
                for (_, arguments) in note.buttons {
                    assert!(arguments == "keep:" || request(&arguments) != Request::Nothing, "{arguments}");
                }
            }
        }
    }
}
