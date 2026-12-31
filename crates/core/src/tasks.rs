//! Creating and changing tasks. The UI, the CLI and AIs all come through here.

use crate::cx::*;
use crate::quick_add::{self, Moment};
use crate::repeat::{self, RepeatInput};
use crate::{timer, views};
use caliper_protocol::ApiError;
use rusqlite::types::ToSql;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TaskInput {
    /// Only for updates.
    pub id: Option<String>,
    /// Quick-add line: "Call Sam @tomorrow 10:00 #work 30m p1".
    pub text: Option<String>,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub append_notes: Option<String>,
    #[serde(deserialize_with = "patch")]
    pub project: Patch<String>,
    #[serde(deserialize_with = "patch")]
    pub section: Patch<String>,
    #[serde(deserialize_with = "patch")]
    pub parent: Patch<String>,
    pub tags: Option<Vec<String>>,
    pub add_tags: Vec<String>,
    pub remove_tags: Vec<String>,
    #[serde(deserialize_with = "patch")]
    pub due: Patch<String>,
    #[serde(deserialize_with = "patch")]
    pub remind_min: Patch<i64>,
    #[serde(deserialize_with = "patch")]
    pub deadline: Patch<String>,
    #[serde(deserialize_with = "patch")]
    pub estimate_min: Patch<f64>,
    #[serde(deserialize_with = "patch")]
    pub priority: Patch<Priority>,
    pub done: Option<bool>,
    pub backlog: Option<bool>,
    pub archived: Option<bool>,
    #[serde(deserialize_with = "patch")]
    pub repeat: Patch<RepeatInput>,
    pub position: Option<Position>,
    pub attachments: Option<Vec<Attachment>>,
    pub subtasks: Vec<TaskInput>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    Low = 1,
    Medium = 2,
    High = 3,
}

pub fn priority_name(n: i64) -> Option<&'static str> {
    ["low", "medium", "high"].get((n - 1) as usize).copied()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attachment {
    pub title: Option<String>,
    /// A file path or a web address.
    pub path: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum List {
    /// The project, inbox or parent the task is in.
    #[default]
    Project,
    Today,
    /// The day the task is due.
    Day,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub struct Position {
    #[serde(default, rename = "in")]
    pub list: List,
    pub before: Option<String>,
    pub after: Option<String>,
    pub to: Option<Edge>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Top,
    Bottom,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct AddParams {
    tasks: Vec<TaskInput>,
    /// Used where neither the task nor its quick-add text says otherwise.
    defaults: TaskInput,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct UpdateParams {
    tasks: Vec<TaskInput>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct IdsParams {
    ids: Vec<String>,
}

const MAX_BATCH: usize = 500;

fn check_batch(len: usize) -> Result<()> {
    match len {
        0 => invalid("Nothing given: the list is empty."),
        n if n > MAX_BATCH => invalid(format!("At most {MAX_BATCH} items per request.")),
        _ => Ok(()),
    }
}

/// Puts the item number in front of an error, so a batch can be corrected.
fn numbered<T>(i: usize, len: usize, r: Result<T>) -> Result<T> {
    r.map_err(|e| match e {
        Error::Api(mut e) if len > 1 => {
            e.message = format!("Task {}: {} Nothing was changed.", i + 1, e.message);
            Error::Api(e)
        }
        e => e,
    })
}

pub fn add(cx: &Cx, params: Value) -> Result<Value> {
    let p: AddParams = input(params)?;
    check_batch(p.tasks.len())?;
    let mut ids = Vec::new();
    for (i, task) in p.tasks.iter().enumerate() {
        ids.push(numbered(i, p.tasks.len(), create(cx, task, &p.defaults, None))?);
    }
    Ok(json!({ "tasks": views::by_ids(cx, &ids)? }))
}

pub fn update(cx: &Cx, params: Value) -> Result<Value> {
    let p: UpdateParams = input(params)?;
    check_batch(p.tasks.len())?;
    let mut ids = Vec::new();
    for (i, task) in p.tasks.iter().enumerate() {
        let one = || {
            let id = match &task.id {
                Some(id) => existing(cx, id)?,
                None => return invalid("'id' is required. Use search_tasks to find it."),
            };
            change(cx, &id, task)?;
            for sub in &task.subtasks {
                create(cx, sub, &TaskInput::default(), Some(&id))?;
            }
            Ok(id)
        };
        ids.push(numbered(i, p.tasks.len(), one())?);
    }
    Ok(json!({ "tasks": views::by_ids(cx, &ids)? }))
}

pub fn existing(cx: &Cx, id: &str) -> Result<String> {
    match cx.maybe::<Option<i64>>("SELECT deleted_at FROM task WHERE id = ?1", &[&id])? {
        Some(None) => Ok(id.to_string()),
        Some(Some(_)) => Err(ApiError::new(
            "in_trash",
            format!("Task {id} is in the trash. Use restore_tasks first."),
        )
        .into()),
        None => Err(ApiError::new(
            "not_found",
            format!("No task with id '{id}'. Use search_tasks to find the id."),
        )
        .into()),
    }
}

/// `a`, with gaps filled from `b`.
fn filled(mut a: TaskInput, b: &TaskInput) -> TaskInput {
    macro_rules! fill { ($($f:ident),*) => { $( if a.$f.is_none() { a.$f = b.$f.clone(); } )* } }
    fill!(title, notes, project, section, due, remind_min, deadline, estimate_min, priority);
    fill!(done, backlog, archived, repeat, position, attachments, tags);
    a.add_tags.extend(b.add_tags.iter().cloned());
    a
}

/// Turns a quick-add line into the fields it stands for.
fn from_text(cx: &Cx, text: &str) -> Result<(TaskInput, Option<i64>)> {
    let (tags, projects) = (cx.titles("tag")?, cx.titles("project")?);
    let p = quick_add::parse(text, &cx.parse_context(&tags, &projects));
    let show = |m: Moment| join_moment(Some(day_text(m.date)), m.time.map(time_text));
    let task = TaskInput {
        title: Some(p.title),
        project: p.project_id.map(Some),
        add_tags: p.tag_ids.into_iter().chain(p.new_tags).collect(),
        due: p.due.map(show),
        deadline: p.deadline.map(show),
        estimate_min: p.estimate_ms.map(|ms| Some(ms as f64 / 60_000.0)),
        priority: p.priority.map(|n| {
            Some(match n {
                1 => Priority::Low,
                2 => Priority::Medium,
                _ => Priority::High,
            })
        }),
        repeat: p.repeat.map(|r| Some(RepeatInput::from_phrase(r))),
        ..Default::default()
    };
    Ok((task, p.spent_ms))
}

pub fn create(
    cx: &Cx,
    task: &TaskInput,
    defaults: &TaskInput,
    parent: Option<&str>,
) -> Result<String> {
    if task.id.is_some() {
        return invalid("New tasks get their own id. To change one, use update_tasks.");
    }
    let (parsed, spent_ms) = match &task.text {
        Some(text) => from_text(cx, text)?,
        None => Default::default(),
    };
    let mut task = filled(filled(task.clone(), &parsed), defaults);
    let title = clean_title(task.title.take())?;
    if let Some(parent) = parent {
        task.parent = Some(Some(parent.to_string()));
    }
    let id = cx.id()?;
    let pos: f64 = cx.one("SELECT coalesce(max(pos), 0) + 1 FROM task", &[])?;
    cx.run(
        "INSERT INTO task(id, title, pos, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
        &[&id, &title, &pos, &cx.now.ms],
    )?;
    let subtasks = std::mem::take(&mut task.subtasks);
    // Subtasks come first, so that a repeat template includes them.
    let repeat = task.repeat.take();
    change(cx, &id, &task)?;
    for sub in &subtasks {
        create(cx, sub, &TaskInput::default(), Some(&id))?;
    }
    if let Some(Some(r)) = &repeat {
        repeat::attach(cx, &id, r)?;
    }
    if let Some(ms) = spent_ms.filter(|ms| *ms > 0) {
        timer::add_time(cx, &id, cx.today, ms)?;
    }
    Ok(id)
}

fn clean_title(title: Option<String>) -> Result<String> {
    let title = title.unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return invalid("A task needs a title.");
    }
    Ok(title)
}

fn set(cx: &Cx, id: &str, column: &str, value: &dyn ToSql) -> Result<()> {
    cx.run(&format!("UPDATE task SET {column} = ?2 WHERE id = ?1"), &[&id, value])?;
    Ok(())
}

fn change(cx: &Cx, id: &str, t: &TaskInput) -> Result<()> {
    if t.text.is_some() && t.id.is_some() {
        return invalid("'text' is only for new tasks. Set the fields directly.");
    }
    if let Some(title) = &t.title {
        set(cx, id, "title", &clean_title(Some(title.clone()))?)?;
    }
    if let Some(notes) = &t.notes {
        set(cx, id, "notes", notes)?;
    }
    if let Some(more) = &t.append_notes {
        cx.run(
            "UPDATE task SET notes = CASE notes WHEN '' THEN ?2 ELSE notes || char(10) || ?2 END
             WHERE id = ?1",
            &[&id, more],
        )?;
    }
    if let Some(parent) = &t.parent {
        set_parent(cx, id, parent.as_deref())?;
    }
    if let Some(project) = &t.project {
        let project = cx.find_project(project.as_deref())?;
        let has_parent: bool = cx.one("SELECT parent_id IS NOT NULL FROM task WHERE id = ?1", &[&id])?;
        if has_parent && t.parent.is_none() {
            return invalid("A subtask is always in its parent's project.");
        }
        if !has_parent {
            cx.run(
                "UPDATE task SET project_id = ?2, section_id = NULL
                 WHERE (id = ?1 OR parent_id = ?1) AND project_id IS NOT ?2",
                &[&id, &project],
            )?;
        }
    }
    if let Some(section) = &t.section {
        set_section(cx, id, section.as_deref())?;
    }
    set_tags(cx, id, t)?;
    if let Some(due) = &t.due {
        set_due(cx, id, due.as_deref())?;
    }
    if let Some(remind) = t.remind_min {
        let timed: bool = cx.one("SELECT due_time IS NOT NULL FROM task WHERE id = ?1", &[&id])?;
        if remind.is_some() && !timed {
            return invalid("A reminder needs a due date with a time.");
        }
        if remind.is_some_and(|m| !(0..=43_200).contains(&m)) {
            return invalid("'remind_min' is the number of minutes before the due time.");
        }
        set(cx, id, "remind_min", &remind)?;
    }
    if let Some(deadline) = &t.deadline {
        let m = deadline.as_deref().filter(|d| !d.is_empty()).map(|d| cx.moment(d)).transpose()?;
        set(cx, id, "deadline_day", &m.map(|m| day_text(m.date)))?;
        set(cx, id, "deadline_time", &m.and_then(|m| m.time).map(time_text))?;
    }
    if let Some(minutes) = t.estimate_min {
        set(cx, id, "estimate_ms", &timer::minutes_to_ms(minutes.unwrap_or(0.0))?)?;
    }
    if let Some(priority) = t.priority {
        set(cx, id, "priority", &priority.map_or(0, |p| p as i64))?;
    }
    if let Some(backlog) = t.backlog {
        let has_project: bool =
            cx.one("SELECT project_id IS NOT NULL FROM task WHERE id = ?1", &[&id])?;
        if backlog && !has_project {
            return invalid("Only a project has a backlog.");
        }
        set(cx, id, "backlog", &backlog)?;
    }
    if let Some(files) = &t.attachments {
        set_attachments(cx, id, files)?;
    }
    if let Some(position) = &t.position {
        place(cx, id, position)?;
    }
    if let Some(archived) = t.archived {
        cx.run(
            "UPDATE task SET archived_at = ?2 WHERE (id = ?1 OR parent_id = ?1)
             AND (archived_at IS NULL) = (?2 IS NOT NULL)",
            &[&id, &archived.then_some(cx.now.ms)],
        )?;
    }
    if let Some(repeat) = &t.repeat {
        match repeat {
            Some(r) => repeat::attach(cx, id, r)?,
            None => repeat::detach(cx, id)?,
        }
    } else if t.remind_min.is_some() || t.due.is_some() {
        repeat::follow(cx, id, t.remind_min.is_some())?;
    }
    if let Some(done) = t.done {
        set_done(cx, id, done)?;
    }
    cx.run(
        "UPDATE task SET updated_at = ?2 WHERE id = ?1 AND updated_at != ?2",
        &[&id, &cx.now.ms],
    )?;
    Ok(())
}

fn set_parent(cx: &Cx, id: &str, parent: Option<&str>) -> Result<()> {
    let Some(parent) = parent else {
        return set(cx, id, "parent_id", &None::<String>);
    };
    let parent = existing(cx, parent)?;
    if parent == id {
        return invalid("A task cannot be its own subtask.");
    }
    if cx.one("SELECT parent_id IS NOT NULL FROM task WHERE id = ?1", &[&parent])? {
        return invalid("Subtasks cannot have subtasks of their own.");
    }
    if cx.one("SELECT EXISTS(SELECT 1 FROM task WHERE parent_id = ?1)", &[&id])? {
        return invalid("This task has subtasks, so it cannot become a subtask itself.");
    }
    if cx.one("SELECT repeat_id IS NOT NULL FROM task WHERE id = ?1", &[&id])? {
        return invalid("A repeating task cannot become a subtask.");
    }
    cx.run(
        "UPDATE task SET parent_id = ?2, section_id = NULL, backlog = 0,
                project_id = (SELECT project_id FROM task WHERE id = ?2) WHERE id = ?1",
        &[&id, &parent],
    )?;
    Ok(())
}

fn set_section(cx: &Cx, id: &str, section: Option<&str>) -> Result<()> {
    let Some(section) = section.filter(|s| !s.is_empty()) else {
        return set(cx, id, "section_id", &None::<String>);
    };
    let project: Option<String> = cx.one("SELECT project_id FROM task WHERE id = ?1", &[&id])?;
    let Some(project) = project else {
        return invalid("Only a project has sections.");
    };
    let rows = cx
        .db
        .prepare_cached("SELECT id, title FROM section WHERE project_id = ?1 ORDER BY pos")?
        .query_map([project], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    set(cx, id, "section_id", &cx.pick("section", section, rows)?)
}

/// Finds a tag, or creates it: tags are cheap, and a missing one is no error.
pub fn tag_id(cx: &Cx, name: &str) -> Result<String> {
    match cx.find("tag", name) {
        Err(Error::Api(e)) if e.code == "not_found" => {
            let title = name.trim().trim_start_matches('#').trim();
            if title.is_empty() {
                return invalid("A tag needs a name.");
            }
            let id = cx.id()?;
            cx.run(
                "INSERT INTO tag(id, title, pos, created_at)
                 VALUES (?1, ?2, (SELECT coalesce(max(pos), 0) + 1 FROM tag), ?3)",
                &[&id, &title, &cx.now.ms],
            )?;
            Ok(id)
        }
        other => other,
    }
}

fn set_tags(cx: &Cx, id: &str, t: &TaskInput) -> Result<()> {
    if t.tags.is_none() && t.add_tags.is_empty() && t.remove_tags.is_empty() {
        return Ok(());
    }
    let old: Vec<String> =
        cx.column("SELECT tag_id FROM task_tag WHERE task_id = ?1 ORDER BY pos", &[&id])?;
    let mut new = match &t.tags {
        Some(names) => names.iter().map(|n| tag_id(cx, n)).collect::<Result<_>>()?,
        None => old.clone(),
    };
    for name in &t.add_tags {
        new.push(tag_id(cx, name)?);
    }
    for name in &t.remove_tags {
        let gone = cx.find("tag", name)?;
        new.retain(|t| *t != gone);
    }
    for gone in old.iter().filter(|t| !new.contains(t)) {
        cx.run("DELETE FROM task_tag WHERE task_id = ?1 AND tag_id = ?2", &[&id, gone])?;
    }
    for (i, tag) in new.iter().enumerate() {
        cx.run(
            "INSERT INTO task_tag VALUES (?1, ?2, ?3)
             ON CONFLICT DO UPDATE SET pos = ?3 WHERE pos != ?3",
            &[&id, tag, &(i as i64)],
        )?;
    }
    Ok(())
}

pub fn set_due(cx: &Cx, id: &str, due: Option<&str>) -> Result<()> {
    let m = due.filter(|d| !d.is_empty()).map(|d| cx.moment(d)).transpose()?;
    let time = m.and_then(|m| m.time).map(time_text);
    // A timed task reminds at its time, unless told otherwise or set not to.
    cx.run(
        "UPDATE task SET today_pos = CASE WHEN due_day IS ?2 THEN today_pos END,
                remind_min = CASE WHEN ?3 IS NULL THEN NULL ELSE coalesce(remind_min, ?4) END,
                due_day = ?2, due_time = ?3
         WHERE id = ?1",
        &[&id, &m.map(|m| day_text(m.date)), &time, &cx.settings.remind_at_start.then_some(0)],
    )?;
    Ok(())
}

fn set_attachments(cx: &Cx, id: &str, files: &[Attachment]) -> Result<()> {
    cx.run("DELETE FROM attachment WHERE task_id = ?1", &[&id])?;
    for (i, file) in files.iter().enumerate() {
        if file.path.trim().is_empty() {
            return invalid("An attachment needs a path or an address.");
        }
        let name = file.path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next();
        let title = file.title.as_deref().or(name).unwrap_or_default();
        cx.run(
            "INSERT INTO attachment VALUES (?1, ?2, ?3, ?4, ?5)",
            &[&cx.id()?, &id, &title, &file.path.trim(), &(i as f64)],
        )?;
    }
    Ok(())
}

fn set_done(cx: &Cx, id: &str, done: bool) -> Result<()> {
    if !done {
        cx.run(
            "UPDATE task SET done_at = NULL, done_day = NULL WHERE id = ?1 AND done_at IS NOT NULL",
            &[&id],
        )?;
        return Ok(());
    }
    // Finishing a task finishes what is left of its subtasks.
    let finished = cx.column::<String>(
        "SELECT id FROM task WHERE (id = ?1 OR parent_id = ?1) AND done_at IS NULL
         AND deleted_at IS NULL",
        &[&id],
    )?;
    timer::stop_if_on(cx, &finished)?;
    for task in &finished {
        cx.run(
            "UPDATE task SET done_at = ?2, done_day = ?3, updated_at = ?2 WHERE id = ?1",
            &[task, &cx.now.ms, &day_text(cx.today)],
        )?;
    }
    if finished.iter().any(|t| t == id) {
        repeat::completed(cx, id)?;
    }
    Ok(())
}

/// Moves a task between its neighbours by giving it a position in between.
fn place(cx: &Cx, id: &str, p: &Position) -> Result<()> {
    let (column, ids) = match p.list {
        List::Today => ("today_pos", views::day_ids(cx, &day_text(cx.today))?),
        List::Day => {
            let day: Option<String> = cx.one("SELECT due_day FROM task WHERE id = ?1", &[&id])?;
            ("today_pos", day.map(|d| views::day_ids(cx, &d)).transpose()?.unwrap_or_default())
        }
        List::Project => (
            "pos",
            cx.column(
                "SELECT t.id FROM task t, task me WHERE me.id = ?1 AND t.parent_id IS me.parent_id
                 AND (t.parent_id IS NOT NULL OR t.project_id IS me.project_id)
                 AND t.deleted_at IS NULL AND t.archived_at IS NULL ORDER BY t.pos",
                &[&id],
            )?,
        ),
    };
    if !ids.iter().any(|i| i == id) {
        return invalid("This task is not in that list.");
    }
    let others: Vec<&String> = ids.iter().filter(|i| *i != id).collect();
    let index = |other: &str| match others.iter().position(|i| *i == other) {
        Some(i) => Ok(i),
        None => invalid(format!("Task {other} is not in the same list.")),
    };
    let at = match (&p.before, &p.after, p.to) {
        (Some(b), None, None) => index(b)?,
        (None, Some(a), None) => index(a)? + 1,
        (None, None, Some(Edge::Top)) => 0,
        (None, None, Some(Edge::Bottom)) => others.len(),
        _ => return invalid("'position' takes exactly one of 'before', 'after' or 'to'."),
    };
    let pos_of = |i: Option<usize>| -> Result<Option<f64>> {
        match i.and_then(|i| others.get(i)) {
            Some(o) => Ok(cx.one(&format!("SELECT {column} FROM task WHERE id = ?1"), &[o])?),
            None => Ok(None),
        }
    };
    let between = || -> Result<Option<f64>> {
        let (low, high) = (pos_of(at.checked_sub(1))?, pos_of(Some(at))?);
        Ok(match (low, high) {
            (Some(a), Some(b)) if b - a > 1e-6 => Some((a + b) / 2.0),
            (Some(a), None) if at == others.len() => Some(a + 1.0),
            (None, Some(b)) if at == 0 => Some(b - 1.0),
            (None, None) if others.is_empty() => Some(1.0),
            _ => None,
        })
    };
    let pos = match between()? {
        Some(pos) => pos,
        // Positions are missing or used up: number the list afresh first.
        None => {
            cx.unlogged(|| {
                for (i, other) in ids.iter().enumerate() {
                    set(cx, other, column, &(i as f64 + 1.0))?;
                }
                Ok(())
            })?;
            between()?.unwrap_or(at as f64 + 0.5)
        }
    };
    set(cx, id, column, &pos)
}

pub fn delete(cx: &Cx, params: Value) -> Result<Value> {
    let p: IdsParams = input(params)?;
    check_batch(p.ids.len())?;
    let mut deleted = Vec::new();
    for id in &p.ids {
        let id = existing(cx, id)?;
        let gone: Vec<String> = cx.column(
            "SELECT id FROM task WHERE (id = ?1 OR parent_id = ?1) AND deleted_at IS NULL",
            &[&id],
        )?;
        timer::stop_if_on(cx, &gone)?;
        for task in &gone {
            set(cx, task, "deleted_at", &cx.now.ms)?;
        }
        repeat::deleted(cx, &id)?;
        let title: String = cx.one("SELECT title FROM task WHERE id = ?1", &[&id])?;
        deleted.push(json!({ "id": id, "title": title }));
    }
    Ok(json!({ "moved_to_trash": deleted }))
}

pub fn restore(cx: &Cx, params: Value) -> Result<Value> {
    let p: IdsParams = input(params)?;
    check_batch(p.ids.len())?;
    for id in &p.ids {
        let Some(at) = cx.maybe::<Option<i64>>("SELECT deleted_at FROM task WHERE id = ?1", &[id])? else {
            return invalid(format!("No task with id '{id}'."));
        };
        let Some(at) = at else { return invalid(format!("Task {id} is not in the trash.")) };
        // Subtasks that went to the trash together with it come back as well.
        cx.run(
            "UPDATE task SET deleted_at = NULL WHERE id = ?1 OR (parent_id = ?1 AND deleted_at = ?2)",
            &[id, &at],
        )?;
        // Without its parent, a subtask can only come back on its own.
        cx.run(
            "UPDATE task SET parent_id = NULL WHERE id = ?1 AND parent_id IN
             (SELECT id FROM task WHERE deleted_at IS NOT NULL)",
            &[id],
        )?;
        cx.run(
            "UPDATE task SET project_id = NULL, section_id = NULL WHERE (id = ?1 OR parent_id = ?1)
             AND project_id IN (SELECT id FROM project WHERE deleted_at IS NOT NULL)",
            &[id],
        )?;
    }
    Ok(json!({ "tasks": views::by_ids(cx, &p.ids)? }))
}

/// Irreversible, so only the person at the screen may do it.
pub fn empty_trash(cx: &Cx) -> Result<Value> {
    cx.unlogged(|| {
        let n = cx.run("DELETE FROM task WHERE deleted_at IS NOT NULL", &[])?;
        for table in ["task_tag", "attachment", "time_spent"] {
            cx.run(&format!("DELETE FROM {table} WHERE task_id NOT IN (SELECT id FROM task)"), &[])?;
        }
        for table in ["project", "tag", "note", "habit", "board"] {
            cx.run(&format!("DELETE FROM {table} WHERE deleted_at IS NOT NULL"), &[])?;
        }
        cx.run("DELETE FROM habit_day WHERE habit_id NOT IN (SELECT id FROM habit)", &[])?;
        cx.run("DELETE FROM task_tag WHERE tag_id NOT IN (SELECT id FROM tag)", &[])?;
        Ok(json!({ "removed": n }))
    })
}

/// Moves finished tasks, with their subtasks, to the archive.
pub fn archive_done(cx: &Cx) -> Result<Value> {
    let n = cx.run(
        "UPDATE task SET archived_at = ?1 WHERE archived_at IS NULL AND deleted_at IS NULL AND
         (CASE WHEN parent_id IS NULL THEN done_at
               ELSE (SELECT p.done_at FROM task p WHERE p.id = task.parent_id) END) IS NOT NULL",
        &[&cx.now.ms],
    )?;
    Ok(json!({ "archived": n }))
}
