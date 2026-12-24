//! Brings in a backup of Super Productivity. Its ids are kept, so importing
//! the same file again adds only what is new.
//!
//! The file is what that app exports: one JSON object with a state per kind of
//! thing, most of them `{ ids, entities }`. Everything is read leniently, since
//! files from years of versions are around.

use crate::cx::*;
use crate::repeat::{self, Template};
use chrono::NaiveDate;
use rusqlite::types::ToSql;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

const INBOX: &str = "INBOX_PROJECT";
const TODAY: &str = "TODAY";
/// Tags and boards that app creates by itself.
const OWN_TAGS: [&str; 3] = ["EM_URGENT", "EM_IMPORTANT", "KANBAN_IN_PROGRESS"];
const OWN_BOARDS: [&str; 2] = ["EISENHOWER_MATRIX", "KANBAN_DEFAULT"];
/// Those have a key for a title until the user renames them.
const OWN_TITLES: [(&str, &str); 9] = [
    ("EISENHAUER_MATRIX", "Eisenhower Matrix"),
    ("KANBAN", "Kanban"),
    ("URGENT_IMPORTANT", "Urgent & Important"),
    ("NOT_URGENT_IMPORTANT", "Not Urgent & Important"),
    ("URGENT_NOT_IMPORTANT", "Urgent & Not Important"),
    ("NOT_URGENT_NOT_IMPORTANT", "Not Urgent & Not Important"),
    ("TO_DO", "To Do"),
    ("IN_PROGRESS", "In Progress"),
    ("DONE", "Done"),
];
const WEEKDAYS: [&str; 7] =
    ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];

pub struct Data(Map<String, Value>);

pub fn read(text: &str) -> Result<Data> {
    let wrong = || invalid("This file is not a backup of Super Productivity.");
    let Ok(Value::Object(mut data)) = serde_json::from_str(text.trim_start_matches('\u{feff}')) else {
        return wrong();
    };
    if data.contains_key("crossModelVersion") || !data.contains_key("task") {
        if let Some(Value::Object(inner)) = data.remove("data") {
            data = inner;
        }
    }
    if !["task", "project"].iter().all(|k| data.get(*k).is_some_and(|v| v["entities"].is_object())) {
        return wrong();
    }
    Ok(Data(data))
}

/// The entities of a state, in its order.
fn entities(state: &Value) -> Vec<(&str, &Value)> {
    let Some(all) = state["entities"].as_object() else { return vec![] };
    let listed = strings(&state["ids"]);
    let known: HashSet<&str> = listed.iter().copied().collect();
    let rest = all.keys().map(String::as_str).filter(|id| !known.contains(id));
    let ids: Vec<&str> = listed.iter().copied().chain(rest).collect();
    let mut seen = HashSet::new();
    ids.into_iter()
        .filter(|id| !id.is_empty() && seen.insert(*id))
        .filter_map(|id| Some((id, all.get(id).filter(|v| v.is_object())?)))
        .collect()
}

fn strings(list: &Value) -> Vec<&str> {
    list.as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}

fn text<'a>(v: &'a Value, field: &str) -> &'a str {
    v[field].as_str().unwrap_or_default()
}

fn title(v: &Value) -> String {
    text(v, "title").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A time stamp or length in milliseconds. Zero counts as none.
fn number(v: &Value) -> Option<i64> {
    v.as_i64().or(v.as_f64().map(|n| n as i64)).filter(|n| *n > 0 && *n < 1 << 53)
}

fn date(v: &Value) -> Option<NaiveDate> {
    v.as_str()?.parse().ok()
}

fn yes(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}

fn priority(v: &Value) -> i64 {
    match v.as_str() {
        Some("low") => 1,
        Some("medium") => 2,
        Some("high") => 3,
        _ => v.as_i64().filter(|n| (1..=3).contains(n)).unwrap_or(0),
    }
}

/// "#abc", "#aabbcc" or "rgb(1, 2, 3)".
fn color(v: &Value) -> Option<String> {
    let v = v.as_str()?.trim();
    if let Some(hex) = v.strip_prefix('#') {
        let hex = match hex.len() {
            3 => hex.chars().flat_map(|c| [c, c]).collect(),
            _ => hex.to_string(),
        };
        let good = hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit());
        return good.then(|| format!("#{}", hex.to_uppercase()));
    }
    let parts: Vec<u8> =
        v.strip_prefix("rgb(")?.strip_suffix(')')?.split(',').map_while(|p| p.trim().parse().ok()).collect();
    match parts[..] {
        [r, g, b] => Some(format!("#{r:02X}{g:02X}{b:02X}")),
        _ => None,
    }
}

struct Import<'a> {
    cx: &'a Cx<'a>,
    data: &'a Data,
    /// What the ids in the file stand for here. None: nothing, as the inbox.
    projects: HashMap<&'a str, Option<String>>,
    tags: HashMap<&'a str, String>,
    added: Map<String, Value>,
    /// What this app has no place for.
    left_out: Map<String, Value>,
}

fn count(to: &mut Map<String, Value>, what: &str) {
    let n = to.get(what).and_then(Value::as_i64).unwrap_or(0);
    to.insert(what.into(), json!(n + 1));
}

pub fn run(cx: &Cx, data: &Data) -> Result<Value> {
    let mut import = Import {
        cx,
        data,
        projects: HashMap::from([(INBOX, None), ("", None)]),
        tags: HashMap::new(),
        added: Map::new(),
        left_out: Map::new(),
    };
    import.projects()?;
    import.folders()?;
    import.tags()?;
    import.repeats()?;
    let tasks = import.tasks()?;
    import.sections(&tasks)?;
    import.notes()?;
    import.habits()?;
    import.boards()?;
    import.days()?;
    // What fell due since the file was written.
    repeat::create_due(cx)?;
    Ok(json!({ "added": import.added, "left_out": import.left_out }))
}

impl<'a> Import<'a> {
    fn state(&self, key: &str) -> &'a Value {
        self.data.0.get(key).unwrap_or(&Value::Null)
    }

    /// Whether this id is taken, be it in the trash.
    fn exists(&self, table: &str, id: &str) -> Result<bool> {
        Ok(self.cx.one(&format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id = ?1)"), &[&id])?)
    }

    fn next_pos(&self, table: &str) -> Result<f64> {
        Ok(self.cx.one(&format!("SELECT coalesce(max(pos), 0) + 1 FROM {table}"), &[])?)
    }

    /// Rows that were here before, by their title.
    fn known(&self, table: &str) -> Result<HashMap<String, String>> {
        Ok(self.cx.titles(table)?.into_iter().map(|(id, title)| (title.to_lowercase(), id)).collect())
    }

    fn moment(&self, ms: i64) -> (String, String) {
        let at = local_at(self.cx.now, ms);
        (day_text(at.date()), time_text(at.time()))
    }

    fn projects(&mut self) -> Result<()> {
        let known = self.known("project")?;
        for (id, p) in entities(self.state("project")) {
            let title = title(p);
            if id == INBOX || title.is_empty() {
                self.projects.insert(id, None);
                continue;
            }
            let mut to = id.to_string();
            if !self.exists("project", id)? {
                if let Some(same) = known.get(&title.to_lowercase()) {
                    to = same.clone();
                } else {
                    let color = color(&p["theme"]["primary"]);
                    let archived = yes(&p["isArchived"]).then_some(self.cx.now.ms);
                    self.cx.run(
                        "INSERT INTO project(id, title, color, pos, hidden, created_at, archived_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        &[&id, &title, &color, &self.next_pos("project")?, &yes(&p["isHiddenFromMenu"]),
                          &self.cx.now.ms, &archived],
                    )?;
                    count(&mut self.added, "projects");
                }
            }
            self.projects.insert(id, Some(to));
        }
        Ok(())
    }

    fn folders(&mut self) -> Result<()> {
        let mut todo: Vec<(&Value, Option<String>)> =
            self.state("menuTree")["projectTree"].as_array().into_iter().flatten().map(|n| (n, None)).collect();
        todo.reverse();
        while let Some((node, parent)) = todo.pop() {
            let id = text(node, "id");
            if text(node, "k") != "f" {
                if let (Some(folder), Some(Some(project))) = (parent, self.projects.get(id)) {
                    self.cx.run(
                        "UPDATE project SET folder_id = ?2 WHERE id = ?1 AND folder_id IS NULL",
                        &[project, &folder],
                    )?;
                }
                continue;
            }
            if id.is_empty() {
                continue;
            }
            if !self.exists("folder", id)? {
                let name = Some(text(node, "name").trim()).filter(|n| !n.is_empty()).unwrap_or("-");
                self.cx.run(
                    "INSERT INTO folder(id, title, parent_id, pos) VALUES (?1, ?2, ?3, ?4)",
                    &[&id, &name, &parent, &self.next_pos("folder")?],
                )?;
                count(&mut self.added, "folders");
            }
            let children = node["children"].as_array().into_iter().flatten();
            todo.extend(children.rev().map(|n| (n, Some(id.to_string()))));
        }
        Ok(())
    }

    fn all_tasks(&self) -> Vec<(&'a str, &'a Value, bool)> {
        let mut out = Vec::new();
        let archives = [
            self.state("taskArchive"),
            &self.state("archiveYoung")["task"],
            &self.state("archiveOld")["task"],
        ];
        out.extend(entities(self.state("task")).into_iter().map(|(id, t)| (id, t, false)));
        for state in archives {
            out.extend(entities(state).into_iter().map(|(id, t)| (id, t, true)));
        }
        let mut seen = HashSet::new();
        out.retain(|(id, ..)| seen.insert(*id));
        out
    }

    fn tags(&mut self) -> Result<()> {
        let mut used: HashSet<&str> = HashSet::new();
        for (_, t, _) in self.all_tasks() {
            used.extend(strings(&t["tagIds"]));
        }
        for (_, r) in entities(self.state("taskRepeatCfg")) {
            used.extend(strings(&r["tagIds"]));
        }
        let boards = self.state("boards")["boardCfgs"].as_array().into_iter().flatten();
        for panel in boards
            .filter(|b| !OWN_BOARDS.contains(&text(b, "id")))
            .flat_map(|b| b["panels"].as_array().into_iter().flatten())
        {
            used.extend(strings(&panel["includedTagIds"]));
            used.extend(strings(&panel["excludedTagIds"]));
        }
        let known = self.known("tag")?;
        for (id, t) in entities(self.state("tag")) {
            let title = title(t);
            // That app's "today" is a list here, and "no list" was a stopgap.
            if matches!(id, TODAY | "NO_LIST") || title.is_empty() {
                continue;
            }
            if OWN_TAGS.contains(&id) && !used.contains(id) {
                continue;
            }
            let mut to = id.to_string();
            if !self.exists("tag", id)? {
                if let Some(same) = known.get(&title.to_lowercase()) {
                    to = same.clone();
                } else {
                    let color = color(&t["color"]).or_else(|| color(&t["theme"]["primary"]));
                    self.cx.run(
                        "INSERT INTO tag(id, title, color, pos, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                        &[&id, &title, &color, &self.next_pos("tag")?,
                          &number(&t["created"]).unwrap_or(self.cx.now.ms)],
                    )?;
                    count(&mut self.added, "tags");
                }
            }
            self.tags.insert(id, to);
        }
        Ok(())
    }

    fn project(&self, v: &Value) -> Option<String> {
        self.projects.get(text(v, "projectId")).cloned().flatten()
    }

    fn tag_ids(&self, list: &Value) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for id in strings(list) {
            if let Some(tag) = self.tags.get(id).filter(|t| !out.contains(t)) {
                out.push(tag.clone());
            }
        }
        out
    }

    fn repeats(&mut self) -> Result<()> {
        for (id, r) in entities(self.state("taskRepeatCfg")) {
            let title = title(r);
            if title.is_empty() || self.exists("repeat_cfg", id)? {
                continue;
            }
            let cycle = match text(r, "repeatCycle") {
                "DAILY" => "daily",
                "MONTHLY" => "monthly",
                "YEARLY" => "yearly",
                _ => "weekly",
            };
            let weekdays = (0..7).filter(|i| yes(&r[WEEKDAYS[*i]])).fold(0u8, |mask, i| mask | 1 << i);
            let nth = (r["monthlyWeekOfMonth"].as_i64(), r["monthlyWeekday"].as_i64());
            let (week, weekday) = match nth {
                (Some(n @ (-1 | 1..=4)), Some(day @ 0..=6)) => (Some(n), Some(day)),
                _ => (None, None),
            };
            let last = date(&r["lastTaskCreationDay"])
                .map(day_text)
                .or_else(|| number(&r["lastTaskCreation"]).map(|ms| self.moment(ms).0));
            let start = date(&r["startDate"]).map(day_text).or(last.clone());
            let skipped: Vec<_> = r["deletedInstanceDates"].as_array().into_iter().flatten().filter_map(date).collect();
            let fall_behind = match () {
                () if yes(&r["waitForCompletion"]) => "wait",
                () if yes(&r["skipOverdue"]) => "latest",
                () => "keep",
            };
            let due_time = r["startTime"]
                .as_str()
                .and_then(|t| ["%H:%M", "%H:%M:%S"].iter().find_map(|f| chrono::NaiveTime::parse_from_str(t.trim(), f).ok()))
                .map(time_text);
            let remind_min = match text(r, "remindAt") {
                "AtStart" => Some(0),
                "m5" => Some(5),
                "m10" => Some(10),
                "m15" => Some(15),
                "m30" => Some(30),
                "h1" => Some(60),
                "d1" => Some(1440),
                "d3" => Some(3 * 1440),
                "w1" => Some(7 * 1440),
                _ => None,
            };
            if r["deadlineOffsetDays"].is_number() {
                count(&mut self.left_out, "repeat_deadlines");
            }
            let subtasks = r["subTaskTemplates"].as_array().filter(|_| yes(&r["shouldInheritSubtasks"]));
            let template = Template {
                title: title.clone(),
                notes: text(r, "notes").into(),
                project_id: self.project(r),
                section_id: None,
                priority: priority(&r["priority"]),
                estimate_ms: number(&r["defaultEstimate"]).unwrap_or(0),
                remind_min: remind_min.filter(|_| due_time.is_some()),
                due_time,
                tags: self.tag_ids(&r["tagIds"]),
                subtasks: subtasks
                    .into_iter()
                    .flatten()
                    .map(|s| (self::title(s), number(&s["timeEstimate"]).unwrap_or(0)))
                    .filter(|(title, _)| !title.is_empty())
                    .collect(),
            };
            let paused = yes(&r["isPaused"]);
            self.cx.run(
                "INSERT INTO repeat_cfg(id, title, cycle, every, weekdays, month_week, month_weekday,
                        month_last_day, start_day, until_day, last_created_day, from_completion,
                        fall_behind, paused, resume_day, skipped, template, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
                &[
                    &id,
                    &title,
                    &cycle,
                    &r["repeatEvery"].as_i64().unwrap_or(1).clamp(1, 366),
                    &weekdays,
                    &week,
                    &weekday,
                    &(week.is_none() && yes(&r["monthlyLastDay"])),
                    &start.unwrap_or_else(|| day_text(self.cx.today)),
                    &date(&r["repeatUntilDay"]).map(day_text),
                    &last,
                    &yes(&r["repeatFromCompletionDate"]),
                    &fall_behind,
                    &paused,
                    &date(&r["resumeOnDay"]).filter(|_| paused).map(day_text),
                    &json!(skipped).to_string(),
                    &json!(template).to_string(),
                    &self.cx.now.ms,
                ],
            )?;
            count(&mut self.added, "repeats");
        }
        Ok(())
    }

    /// Returns the ids of the tasks that were added.
    fn tasks(&mut self) -> Result<HashSet<&'a str>> {
        let cx = self.cx;
        let all = self.all_tasks();
        let by_id: HashMap<&str, &Value> = all.iter().map(|(id, t, _)| (*id, *t)).collect();

        // The order is kept in the lists that hold the tasks.
        let mut rank: HashMap<&str, usize> = HashMap::new();
        let mut backlog: HashSet<&str> = HashSet::new();
        let mut order = Vec::new();
        for (_, p) in entities(self.state("project")) {
            let later = strings(&p["backlogTaskIds"]);
            order.extend(strings(&p["taskIds"]));
            order.extend(&later);
            backlog.extend(later);
        }
        for (id, t, _) in &all {
            order.extend(strings(&t["subTaskIds"]));
            order.push(id);
        }
        for id in order {
            let next = rank.len();
            rank.entry(id).or_insert(next);
        }
        let today_tag = &self.state("tag")["entities"][TODAY];
        let today: HashMap<&str, i64> =
            strings(&today_tag["taskIds"]).into_iter().zip(1i64..).collect();
        // Old versions kept the day of a task only in the planner.
        let mut planned: HashMap<&str, &str> = HashMap::new();
        for (day, ids) in self.state("planner")["days"].as_object().into_iter().flatten() {
            planned.extend(strings(ids).into_iter().map(|id| (id, day.as_str())));
        }
        let mut old_reminders: HashMap<&str, i64> = HashMap::new();
        let reminders = self.state("reminders");
        let list = reminders.as_array().map(|a| a.iter().collect()).unwrap_or_else(|| {
            entities(reminders).into_iter().map(|(_, r)| r).collect::<Vec<_>>()
        });
        for r in list {
            if let Some(at) = number(&r["remindAt"]) {
                old_reminders.insert(text(r, "id"), at);
            }
        }

        let base = self.next_pos("task")?;
        let mut added = HashSet::new();
        for (id, t, archived) in &all {
            let title = title(t);
            if title.is_empty() || self.exists("task", id)? {
                continue;
            }
            let parent = text(t, "parentId");
            let parent = Some(parent).filter(|p| *p != *id && by_id.get(p).is_some_and(|p| !title_is_empty(p)));
            // A subtask is where its parent is.
            let owner = parent.map_or(*t, |p| by_id[p]);
            let project = self.project(owner);

            let created = number(&t["created"]).unwrap_or(cx.now.ms).min(cx.now.ms);
            let done = yes(&t["isDone"]).then(|| number(&t["doneOn"]).unwrap_or(created));
            let done_day = done.map(|ms| day_text(logical_day(local_at(cx.now, ms), cx.settings)));
            let timed = number(&t["dueWithTime"]).or_else(|| number(&t["plannedAt"]));
            let (due_day, due_time) = match timed.map(|ms| self.moment(ms)) {
                Some((day, time)) => (Some(day), Some(time)),
                None => {
                    let day = date(&t["dueDay"]).or_else(|| planned.get(id).and_then(|d| d.parse().ok()));
                    let listed = || today.contains_key(id) || strings(&t["tagIds"]).contains(&TODAY);
                    // Before days were stored, today's list was all there was.
                    let day = day.or_else(|| (done.is_none() && !archived && listed()).then_some(cx.today));
                    (day.map(day_text), None)
                }
            };
            let remind_at =
                number(&t["remindAt"]).or_else(|| old_reminders.get(text(t, "reminderId")).copied());
            let remind_min = timed.zip(remind_at).map(|(due, at)| ((due - at) / 60_000).clamp(0, 43_200));
            let (deadline_day, deadline_time) = match number(&t["deadlineWithTime"]).map(|ms| self.moment(ms)) {
                Some((day, time)) => (Some(day), Some(time)),
                None => (date(&t["deadlineDay"]).map(day_text), None),
            };
            let repeat = Some(text(t, "repeatCfgId")).filter(|r| !r.is_empty() && parent.is_none());
            let repeat = repeat.filter(|r| self.exists("repeat_cfg", r).unwrap_or(false));
            let repeat_day = repeat.map(|_| due_day.clone().unwrap_or_else(|| self.moment(created).0));
            cx.run(
                "INSERT INTO task(id, parent_id, project_id, title, notes, done_at, done_day, priority,
                        estimate_ms, due_day, due_time, remind_min, deadline_day, deadline_time, backlog,
                        pos, today_pos, repeat_id, repeat_day, created_at, updated_at, archived_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18,
                         ?19, ?20, ?21, ?22)",
                &[
                    id as &dyn ToSql,
                    &parent,
                    &project,
                    &title,
                    &text(t, "notes"),
                    &done,
                    &done_day,
                    &priority(&t["priority"]),
                    &number(&t["timeEstimate"]).unwrap_or(0),
                    &due_day,
                    &due_time,
                    &remind_min,
                    &deadline_day,
                    &deadline_time,
                    &(project.is_some() && parent.is_none() && backlog.contains(id)),
                    &(base + rank[id] as f64),
                    &today.get(id),
                    &repeat,
                    &repeat_day,
                    &created,
                    &number(&t["modified"]).unwrap_or(created).max(created),
                    &archived.then(|| done.unwrap_or(cx.now.ms)),
                ],
            )?;
            added.insert(*id);
            count(&mut self.added, if *archived { "archived" } else { "tasks" });
            for (i, tag) in self.tag_ids(&t["tagIds"]).iter().enumerate() {
                cx.run("INSERT OR IGNORE INTO task_tag VALUES (?1, ?2, ?3)", &[id, tag, &(i as i64)])?;
            }
            self.time(id, t, &by_id)?;
            self.attachments(id, t)?;
            if !text(t, "issueId").is_empty() {
                count(&mut self.left_out, "issue_links");
            }
        }
        Ok(added)
    }

    /// That app adds the time of subtasks to their parent. Here each has its own.
    fn time(&mut self, id: &str, t: &Value, by_id: &HashMap<&str, &Value>) -> Result<()> {
        for (day, ms) in t["timeSpentOnDay"].as_object().into_iter().flatten() {
            let of_subtasks: i64 = strings(&t["subTaskIds"])
                .iter()
                .filter_map(|s| number(&by_id.get(s)?["timeSpentOnDay"][day.as_str()]))
                .sum();
            let own = number(ms).unwrap_or(0) - of_subtasks;
            if let Some(day) = day.parse().ok().filter(|_| own > 0) {
                crate::timer::add_time(self.cx, id, day, own)?;
            }
        }
        Ok(())
    }

    fn attachments(&mut self, id: &str, t: &Value) -> Result<()> {
        for (i, a) in t["attachments"].as_array().into_iter().flatten().enumerate() {
            let path = Some(text(a, "path").trim()).filter(|p| !p.is_empty());
            let path = path.unwrap_or(text(a, "originalImgPath").trim());
            // A command to run is no file.
            if path.is_empty() || matches!(text(a, "type"), "COMMAND" | "NOTE") {
                count(&mut self.left_out, "attachments");
                continue;
            }
            let title = title(a);
            let name = path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(path);
            self.cx.run(
                "INSERT INTO attachment VALUES (?1, ?2, ?3, ?4, ?5)",
                &[&self.cx.id()?, &id, &if title.is_empty() { name } else { &title }, &path, &(i as f64)],
            )?;
        }
        Ok(())
    }

    fn sections(&mut self, added: &HashSet<&str>) -> Result<()> {
        for (id, s) in entities(self.state("section")) {
            let title = title(s);
            let project = self.projects.get(text(s, "contextId")).cloned().flatten();
            let Some(project) = project.filter(|_| text(s, "contextType") == "PROJECT" && !title.is_empty()) else {
                count(&mut self.left_out, "sections");
                continue;
            };
            if !self.exists("section", id)? {
                self.cx.run(
                    "INSERT INTO section(id, project_id, title, pos) VALUES (?1, ?2, ?3, ?4)",
                    &[&id, &project, &title, &self.next_pos("section")?],
                )?;
                count(&mut self.added, "sections");
            }
            for task in strings(&s["taskIds"]).iter().filter(|t| added.contains(*t)) {
                self.cx.run(
                    "UPDATE task SET section_id = ?2 WHERE id = ?1 AND parent_id IS NULL AND project_id = ?3",
                    &[task, &id, &project],
                )?;
            }
        }
        Ok(())
    }

    fn notes(&mut self) -> Result<()> {
        for (id, n) in entities(self.state("note")) {
            let content = text(n, "content").trim();
            if content.is_empty() || self.exists("note", id)? {
                continue;
            }
            let created = number(&n["created"]).unwrap_or(self.cx.now.ms);
            self.cx.run(
                "INSERT INTO note(id, project_id, content, pinned, pos, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                &[&id, &self.project(n), &content, &yes(&n["isPinnedToToday"]), &self.next_pos("note")?,
                  &created, &number(&n["modified"]).unwrap_or(created)],
            )?;
            count(&mut self.added, "notes");
        }
        Ok(())
    }

    fn habits(&mut self) -> Result<()> {
        for (id, h) in entities(self.state("simpleCounter")) {
            let title = title(h);
            let enabled = yes(&h["isEnabled"]);
            let days: Vec<_> = h["countOnDay"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(day, n)| Some((day.parse::<NaiveDate>().ok()?, number(n)?)))
                .collect();
            // Three come with that app, switched off.
            if title.is_empty() || (!enabled && days.is_empty()) || self.exists("habit", id)? {
                continue;
            }
            let timed = text(h, "type") == "StopWatch";
            let goal = number(&h["streakMinValue"]).unwrap_or(1);
            let goal = if timed { ((goal + 59_999) / 60_000).max(1) } else { goal };
            let on = &h["streakWeekDays"];
            let mask = (0..7).filter(|i| yes(&on[i.to_string()])).fold(0u8, |mask, i| mask | 1 << i);
            self.cx.run(
                "INSERT INTO habit(id, title, kind, goal, weekdays, direction, pos, created_at, archived_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                &[
                    &id,
                    &title,
                    &if timed { "time" } else { "count" },
                    &goal.min(100_000),
                    &if mask == 0 { 127 } else { mask },
                    &if text(h, "streakDirection") == "avoid" { "avoid" } else { "build" },
                    &self.next_pos("habit")?,
                    &self.cx.now.ms,
                    &(!enabled).then_some(self.cx.now.ms),
                ],
            )?;
            for (day, n) in days {
                self.cx.run("INSERT INTO habit_day VALUES (?1, ?2, ?3)", &[&id, &day_text(day), &n])?;
            }
            count(&mut self.added, "habits");
        }
        Ok(())
    }

    fn boards(&mut self) -> Result<()> {
        let own = |title: &str| match title.strip_prefix("F.BOARDS.DEFAULT.") {
            Some(key) => OWN_TITLES.iter().find(|(k, _)| *k == key).map_or(key, |(_, t)| t).to_string(),
            None => title.split_whitespace().collect::<Vec<_>>().join(" "),
        };
        let used = |id: &str| self.tags.contains_key(id);
        let mut out = Vec::new();
        for b in self.state("boards")["boardCfgs"].as_array().into_iter().flatten() {
            let id = text(b, "id");
            let panels = b["panels"].as_array().map(Vec::as_slice).unwrap_or_default();
            let mentions = |p: &Value| strings(&p["includedTagIds"]).into_iter().any(used);
            // The ones it comes with, unless they were in use.
            if id.is_empty() || (OWN_BOARDS.contains(&id) && !panels.iter().any(mentions)) || self.exists("board", id)? {
                continue;
            }
            out.push((id, own(text(b, "title")), b["cols"].as_i64().unwrap_or(0), panels));
        }
        for (id, title, cols, panels) in out {
            let mut simplified = false;
            let panels: Vec<Value> = panels
                .iter()
                .map(|p| {
                    let (with, without) = (self.tag_ids(&p["includedTagIds"]), self.tag_ids(&p["excludedTagIds"]));
                    let projects: Vec<&str> =
                        strings(&p["projectIds"]).into_iter().filter(|p| !p.is_empty()).collect();
                    let text_rules = ["dueState", "deadlineState", "estimateRule", "timeSpentRule", "priorityRule"];
                    simplified |= projects.len() > 1
                        || (with.len() > 1 && text(p, "includedTagsMatch") == "any")
                        || (without.len() > 1 && text(p, "excludedTagsMatch") == "all")
                        || p["scheduledState"].as_i64().unwrap_or(1) != 1
                        || yes(&p["isUntagged"])
                        || text_rules.iter().any(|r| !text(p, r).is_empty());
                    let project = match projects[..] {
                        [one] => self.projects.get(one).cloned().flatten(),
                        _ => None,
                    };
                    json!({
                        "title": own(text(p, "title")),
                        "tag_ids": with,
                        "without_tag_ids": without,
                        "project_id": project,
                        "status": match p["taskDoneState"].as_i64() { Some(2) => "done", Some(3) => "open", _ => "all" },
                    })
                })
                .collect();
            self.cx.run(
                "INSERT INTO board(id, title, panels, cols, pos, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                &[&id, &if title.is_empty() { "-" } else { &title }, &json!(panels).to_string(), &cols.clamp(0, 6),
                  &self.next_pos("board")?, &self.cx.now.ms],
            )?;
            count(&mut self.added, "boards");
            if simplified {
                count(&mut self.left_out, "board_rules");
            }
        }
        Ok(())
    }

    /// What was written down at the end of a day.
    fn days(&mut self) -> Result<()> {
        for (id, m) in entities(self.state("metric")) {
            let list = m["reflections"].as_array().into_iter().flatten();
            let note = list.map(|r| text(r, "text").trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
            let Some(day) = id.parse::<NaiveDate>().ok().filter(|_| !note.is_empty()) else { continue };
            let new = self.cx.run("INSERT OR IGNORE INTO day_log(day, note) VALUES (?1, ?2)", &[&day_text(day), &note])?;
            if new > 0 {
                count(&mut self.added, "day_notes");
            }
        }
        Ok(())
    }
}

fn title_is_empty(v: &Value) -> bool {
    text(v, "title").trim().is_empty()
}
