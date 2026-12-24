//! Windows notifications for reminders and focus sessions.

use crate::registry;
use crate::service::Service;
use crate::words::{digits, word};
use caliper_core::settings::Language;
use caliper_core::Notice;
use caliper_protocol::product::{ID, NAME};
use caliper_protocol::Actor;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use windows::core::{IInspectable, Interface, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{
    ToastActivatedEventArgs, ToastNotification, ToastNotificationManager,
};

const SNOOZE_MIN: u32 = 10;
/// Clicks only arrive while the notification object lives.
const KEPT: usize = 20;

pub struct Notifier {
    data_dir: PathBuf,
    shown: Mutex<Vec<ToastNotification>>,
    registered: OnceLock<()>,
}

/// Title, text, buttons (text and action), and what a click on the rest does.
struct Toast {
    tag: String,
    title: String,
    text: String,
    buttons: Vec<(String, String)>,
    click: String,
}

/// Somebody is back, and the timer ran on without them.
pub struct Away {
    pub task: String,
    pub title: String,
    pub minutes: i64,
}

fn describe_away(away: &Away, language: Language) -> Toast {
    let say = |key| word(language, key).replace("{n}", &digits(language, &away.minutes.to_string()));
    Toast {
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

fn describe(notice: &Notice, language: Language) -> Toast {
    let say = |key| word(language, key);
    match notice {
        Notice::Task { id, title, due } => Toast {
            tag: id.clone(),
            title: title.clone(),
            text: say("notify.due").replace("{time}", &digits(language, due.split('T').nth(1).unwrap_or(""))),
            buttons: vec![
                (say("task.start"), format!("start:{id}")),
                (say("notify.snooze").replace("{n}", &digits(language, &SNOOZE_MIN.to_string())), format!("snooze:{id}")),
                (say("task.complete"), format!("done:{id}")),
            ],
            click: format!("task:{id}"),
        },
        Notice::WorkOver => Toast {
            tag: "focus".into(),
            title: say("focus.workOver"),
            text: say("focus.workOver.body"),
            buttons: vec![(say("focus.startBreak"), "next:".into()), (say("focus.end"), "stop:".into())],
            click: "focus:".into(),
        },
        Notice::TakeBreak(minutes) => Toast {
            tag: "break".into(),
            title: say("focus.workOver"),
            text: say("notify.break").replace("{n}", &digits(language, &minutes.to_string())),
            buttons: vec![(say("task.stop"), "pause:".into()), (say("notify.break.later"), "keep:".into())],
            click: "keep:".into(),
        },
        Notice::BreakOver => Toast {
            tag: "focus".into(),
            title: say("focus.breakOver"),
            text: say("focus.breakOver.body"),
            buttons: vec![(say("focus.startWork"), "next:".into()), (say("focus.end"), "stop:".into())],
            click: "focus:".into(),
        },
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // Not allowed in XML at all.
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn xml(t: &Toast, language: Language) -> String {
    let lang = if language == Language::Fa { "fa-IR" } else { "en-US" };
    let actions: String = t
        .buttons
        .iter()
        .map(|(text, args)| format!(r#"<action content="{}" arguments="{}"/>"#, escape(text), escape(args)))
        .collect();
    format!(
        r#"<toast launch="{}" scenario="reminder"><visual lang="{lang}"><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual><actions>{actions}</actions></toast>"#,
        escape(&t.click),
        escape(&t.title),
        escape(&t.text),
    )
}

/// What a click asks for, as a request to the service.
fn act(service: &Service, arguments: &str) {
    let (verb, id) = arguments.split_once(':').unwrap_or((arguments, ""));
    let call = |method: &str, params: Value| {
        let _ = service.handle(method, params, &Actor::user(), None);
    };
    match verb {
        "task" => call("open_app", json!({ "task": id })),
        "start" => call("timer", json!({ "action": "start", "task": id })),
        "done" => call("update_tasks", json!({ "tasks": [{ "id": id, "done": true }] })),
        "snooze" => call("snooze", json!({ "task": id, "minutes": SNOOZE_MIN })),
        "next" | "stop" => call("focus", json!({ "action": verb })),
        "pause" => call("timer", json!({ "action": "stop" })),
        "away" => {
            if let Some((task, minutes)) = id.split_once(':') {
                call("was_away", json!({ "task": task, "minutes": minutes.parse().unwrap_or(0) }));
            }
        }
        "focus" => service.go(json!({ "view": "focus" })),
        _ => {}
    }
}

impl Notifier {
    pub fn new(data_dir: PathBuf) -> Self {
        Notifier { data_dir, shown: Mutex::default(), registered: OnceLock::new() }
    }

    /// Windows shows notifications only from programs it knows the name of.
    fn register(&self) {
        self.registered.get_or_init(|| {
            let icon = self.data_dir.join("icon.png");
            // Always: an earlier version may have left another picture there.
            let _ = std::fs::write(&icon, include_bytes!("../icons/icon.png"));
            registry::set(&key(), "DisplayName", NAME);
            registry::set(&key(), "IconUri", &icon.to_string_lossy());
        });
    }

    pub fn show(&self, service: &Arc<Service>, notice: &Notice, language: Language) {
        self.put(service, describe(notice, language), language);
    }

    pub fn show_away(&self, service: &Arc<Service>, away: &Away, language: Language) {
        self.put(service, describe_away(away, language), language);
    }

    fn put(&self, service: &Arc<Service>, toast: Toast, language: Language) {
        if crate::window::testing() {
            return self.write_down(&toast);
        }
        self.register();
        if let Err(e) = self.send(&toast, language, Arc::downgrade(service)) {
            eprintln!("cannot notify: {e}");
        }
    }

    /// The test scripts read this instead of popping up in somebody's work.
    fn write_down(&self, t: &Toast) {
        use std::io::Write;
        let file = std::fs::File::options().create(true).append(true).open(self.data_dir.join("notified.jsonl"));
        if let Ok(mut file) = file {
            let _ = writeln!(file, "{}", json!({ "title": t.title, "text": t.text, "buttons": t.buttons }));
        }
    }

    fn send(&self, t: &Toast, language: Language, service: Weak<Service>) -> windows::core::Result<()> {
        let doc = XmlDocument::new()?;
        doc.LoadXml(&HSTRING::from(xml(t, language)))?;
        let toast = ToastNotification::CreateToastNotification(&doc)?;
        // A new one takes the place of an earlier one about the same thing.
        toast.SetTag(&HSTRING::from(&t.tag))?;
        toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(move |_, args| {
            let arguments = args.ok()?.cast::<ToastActivatedEventArgs>()?.Arguments()?.to_string();
            let service = service.clone();
            std::thread::spawn(move || {
                if let Some(service) = service.upgrade() {
                    act(&service, &arguments);
                }
            });
            Ok(())
        }))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id()))?.Show(&toast)?;
        let mut shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        shown.push(toast);
        if shown.len() > KEPT {
            shown.remove(0);
        }
        Ok(())
    }
}

fn key() -> String {
    format!("Software\\Classes\\AppUserModelId\\{}", app_id())
}

pub fn unregister() {
    registry::remove_key(&key());
}

fn app_id() -> String {
    format!("app.{ID}.desktop")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_cannot_break_out_of_the_notification() {
        let notice = Notice::Task {
            id: "a1".into(),
            title: "Buy <b>\"milk\"</b> & eggs\u{7}".into(),
            due: "2026-03-04T10:05".into(),
        };
        for language in [Language::En, Language::Fa] {
            let text = xml(&describe(&notice, language), language);
            XmlDocument::new().unwrap().LoadXml(&HSTRING::from(&text)).unwrap_or_else(|e| panic!("{e}: {text}"));
            assert!(text.contains("Buy &lt;b&gt;&quot;milk&quot;&lt;/b&gt; &amp; eggs"));
            assert!(!text.contains("{time}") && !text.contains("{n}"));
        }
    }
}
