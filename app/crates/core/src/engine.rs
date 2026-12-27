//! Applying and undoing. Each change first stores the exact state, so there is always a way back.
//! It does not know which areas exist: it works with whatever they propose.

use crate::area::{Mode, Proposal, ReversibleArea};
use crate::change::{Action, Backup, KeyNode, RegValue, Root, Step};
use crate::message::Message;
use crate::ports::{Cause, HistoryStore, SysResult, System, SystemError};
use std::time::{SystemTime, UNIX_EPOCH};

type TextResult<T> = Result<T, Message>;
/// Remark that goes with a successful change: a translation key.
type Note = Option<&'static str>;

/// Start types of a service, with the Windows numbers.
pub const START_AUTOMATIC: u32 = 2;
pub const START_MANUAL: u32 = 3;
pub const START_DISABLED: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situation {
    /// The backup was stored, but the change was never confirmed. It can be undone.
    Pending,
    Applied,
    Undone,
    /// It could not be applied and was left as it was.
    Failed,
}

impl Situation {
    /// Stored on the user's machine: these words cannot be translated.
    const ALL: [(Self, &str); 4] = [
        (Self::Pending, "pendiente"),
        (Self::Applied, "aplicado"),
        (Self::Undone, "deshecho"),
        (Self::Failed, "fallido"),
    ];

    pub fn to_text(self) -> &'static str {
        Self::ALL.iter().find(|(s, _)| *s == self).map_or("pendiente", |(_, t)| t)
    }

    /// Whatever is not understood is treated as pending, which can be undone.
    pub fn from_text(text: &str) -> Self {
        Self::ALL.iter().find(|(_, t)| *t == text).map_or(Self::Pending, |(s, _)| *s)
    }
}

/// A change in the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub operation: String,
    pub id: String,
    /// Name stored for what is not in the catalog.
    pub name: String,
    /// What was done to it.
    pub mode: Mode,
    pub situation: Situation,
    /// Seconds since 1970, in UTC.
    pub date: u64,
    /// User who owns what was changed.
    pub sid: String,
    pub backups: Vec<String>,
    pub note: Message,
    pub error: Message,
}

impl Entry {
    pub fn can_undo(&self) -> bool {
        matches!(self.situation, Situation::Applied | Situation::Pending)
    }

    pub fn reference(&self) -> String {
        format!("{}/{}", self.operation, self.id)
    }
}

/// What changes in an entry when it ends. Whatever is not given stays as it was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub situation: Option<Situation>,
    pub note: Option<Message>,
    pub error: Option<Message>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Identifier that sorts operations by date.
pub fn new_operation() -> String {
    format!("{:015}", SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis()))
}

// ---- Apply ---------------------------------------------------------------------------------

/// Applies what the area proposes. The result of each item is recorded in the history; it only
/// returns an error if the backup cannot be stored, and in that case nothing else is changed.
pub fn apply(
    area: &dyn ReversibleArea,
    mode: Mode,
    operation: &str,
    sid: &str,
    ids: &[String],
    system: &System,
    store: &dyn HistoryStore,
) -> TextResult<()> {
    for proposal in area.propose(mode, ids, sid, system) {
        execute(proposal, mode, operation, sid, system, store)?;
    }
    Ok(())
}

fn execute(
    proposal: Proposal,
    mode: Mode,
    operation: &str,
    sid: &str,
    system: &System,
    store: &dyn HistoryStore,
) -> TextResult<()> {
    // A backup that cannot be read back is useless: better not to change anything. Windows stores the
    // backups one after another, separated by null characters, so none can have one inside.
    let exact = |p: &Step| {
        let text = p.backup.to_text();
        !text.contains('\0') && Backup::from_text(&text).as_ref() == Some(&p.backup)
    };
    let steps = match proposal.steps {
        Ok(p) if p.is_empty() => return Ok(()),
        Ok(p) if p.iter().all(exact) => Ok(p),
        Ok(_) => Err(Message::new("errors.noExactCopy")),
        Err(m) => Err(m),
    };
    // The backup that is already there may be the only way back.
    if store.open(operation, &proposal.id).is_ok() {
        return Err(Message::new("errors.copyNotSaved"));
    }
    let backups: Vec<Backup> = steps.iter().flatten().map(|p| p.backup.clone()).collect();
    store.save(&Entry {
        operation: operation.into(),
        id: proposal.id.clone(),
        name: proposal.name,
        mode,
        situation: Situation::Pending,
        date: now(),
        sid: sid.into(),
        backups: backups.iter().map(Backup::to_text).collect(),
        note: Message::default(),
        error: Message::default(),
    })?;
    let outcome = match steps {
        Ok(p) => apply_steps(&p, &backups, system),
        Err(m) => Outcome { situation: Some(Situation::Failed), error: Some(m), note: None },
    };
    store.close(operation, &proposal.id, &outcome)
}

/// All or nothing: if a step fails, what was already changed in the item is undone.
fn apply_steps(steps: &[Step], backups: &[Backup], system: &System) -> Outcome {
    let mut note = None;
    for (i, step) in steps.iter().enumerate() {
        match perform(step, system) {
            Ok(n) => note = note.or(n),
            Err(e) => {
                // The failed step is restored too, in case something was left halfway. Only a key can lose
                // data that way: with the rest, failing again just means that nothing was changed.
                let failed_step = restore(&backups[i..=i], Existing::Complete, system);
                let is_key = matches!(backups[i], Backup::RegKey { .. });
                let previous_steps = restore(&backups[..i], Existing::Complete, system);
                let (situation, error) = match previous_steps.and(if is_key { failed_step } else { Ok(None) }) {
                    Ok(_) => (Situation::Failed, e.reason()),
                    // It stays pending, which can be undone: the backup is still needed.
                    Err(m) => (Situation::Pending, e.reason().then(Message::new("errors.notFullyRestored")).then(m)),
                };
                return Outcome { situation: Some(situation), error: Some(error), note: None };
            }
        }
    }
    Outcome { situation: Some(Situation::Applied), note: note.map(Message::new), error: None }
}

fn perform(step: &Step, s: &System) -> SysResult<Note> {
    match (&step.backup, &step.action) {
        (Backup::Service { name, .. }, Action::Disable) => {
            s.services.set_start_type(name, START_DISABLED)?;
            // Stopping it is a bonus: with its start disabled, the service will not run again.
            return Ok((!s.services.stop(name)).then_some("notes.stopsOnRestart"));
        }
        (Backup::Task { path }, Action::Disable) => s.tasks.set_enabled(path, false),
        (Backup::RegValue { root, key, value, .. }, Action::Write(data)) => s.registry.write(*root, key, value, data),
        (Backup::RegValue { root, key, value, .. }, Action::Remove) => s.registry.remove_value(*root, key, value),
        (Backup::RegKey { root, key, .. }, Action::Remove) => s.registry.delete(*root, key),
        (Backup::WholeService { name, .. }, Action::Remove) => s.services.delete_service(name),
        (Backup::Shortcut { path, bytes }, Action::Remove) => s.files.remove_shortcut(path, bytes),
        _ => Err(SystemError::new("errors.notSupported")),
    }
    .map(|()| None)
}

// ---- Undo ----------------------------------------------------------------------------------

/// Leaves each item as it was. References are `(operation, item)`. `system_for` creates the system
/// of the user named by each entry.
pub fn undo(
    references: &[(String, String)],
    system_for: &dyn Fn(&str) -> System,
    store: &dyn HistoryStore,
) -> TextResult<()> {
    let mut open_system: Option<(String, System)> = None;
    for (operation, id) in references {
        let entry = store.open(operation, id)?;
        if !entry.can_undo() {
            continue;
        }
        let (sid, system) = match open_system.take() {
            Some(a) if a.0 == entry.sid => a,
            other => {
                // The previous one is closed before opening another on the same thread.
                drop(other);
                (entry.sid.clone(), system_for(&entry.sid))
            }
        };
        let backups: Option<Vec<Backup>> = entry.backups.iter().map(|l| Backup::from_text(l)).collect();
        let done = backups.filter(|c| !c.is_empty()).ok_or_else(|| Message::new("errors.damagedCopy")).and_then(|c| {
            // The change, or a previous attempt to undo it, may have been left halfway.
            let halfway = entry.situation == Situation::Pending || !entry.error.is_empty();
            restore(&c, if halfway { Existing::Complete } else { Existing::Respect }, &system)
        });
        let outcome = match done {
            Ok(note) => Outcome {
                situation: Some(Situation::Undone),
                note: Some(note.map(Message::new).unwrap_or_default()),
                error: Some(Message::default()),
            },
            Err(m) => Outcome { error: Some(m), ..Default::default() },
        };
        store.close(operation, id, &outcome)?;
        open_system = Some((sid, system));
    }
    Ok(())
}

/// What to do with a deleted key that is there again.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Existing {
    /// If a program created it again, its own copy is respected.
    Respect,
    /// It may have been deleted only in part: what is missing is added, and nothing is overwritten.
    Complete,
}

/// Restores every part, even if one fails, and reports what happened.
fn restore(backups: &[Backup], existing: Existing, s: &System) -> TextResult<Note> {
    let (mut errors, mut note) = (Vec::new(), None);
    for backup in backups.iter().rev() {
        let done = match backup {
            Backup::Service { name, start_type, delayed, running } => {
                restore_service(name, *start_type, *delayed, *running, s)
            }
            Backup::WholeService { name, content } => {
                // If a program installed it again, its own copy is respected.
                if s.services.exists(name) { Ok(None) } else { s.services.recreate(name, content).map(|()| None) }
            }
            Backup::RegKey { root, key, content } => {
                if existing == Existing::Respect && s.registry.exists(*root, key) {
                    Ok(None)
                } else {
                    restore_key(*root, key, content, s).map(|()| None)
                }
            }
            Backup::Shortcut { path, bytes } => s.files.restore_shortcut(path, bytes).map(|()| None),
            Backup::Task { path } => match s.tasks.set_enabled(path, true) {
                // If Windows retired the task, there is nothing left to restore.
                Err(e) if e.cause == Cause::NotFound => Ok(Some("notes.taskGone")),
                other => other.map(|()| None),
            },
            Backup::RegValue { root, key, value, existing_segments, previous } => {
                restore_value(*root, key, value, *existing_segments, previous.as_ref(), s).map(|()| None)
            }
        };
        match done {
            Ok(n) => note = note.or(n),
            Err(e) => errors.push(e.reason()),
        }
    }
    if errors.is_empty() { Ok(note) } else { Err(errors.into_iter().fold(Message::default(), Message::then)) }
}

/// Creates what is missing in a key. Whatever is there stays as it is.
fn restore_key(root: Root, key: &str, content: &[KeyNode], s: &System) -> SysResult<()> {
    for node in content {
        let destination = if node.key.is_empty() { key.to_string() } else { format!("{key}\\{}", node.key) };
        if !s.registry.exists(root, &destination) {
            s.registry.create(root, &destination)?;
        }
        for (name, value) in &node.values {
            if s.registry.read(root, &destination, name)?.is_none() {
                s.registry.write(root, &destination, name, value)?;
            }
        }
    }
    Ok(())
}

fn restore_service(name: &str, start_type: u32, delayed: bool, running: bool, s: &System) -> SysResult<Note> {
    s.services.set_start_type(name, start_type)?;
    // Only if needed: always writing it would leave a registry value that was not there before.
    if start_type == START_AUTOMATIC && s.services.status(name)?.delayed != delayed {
        s.services.set_delayed(name, delayed)?;
    }
    let starts = !running || s.services.start(name).is_ok();
    Ok((!starts).then_some("notes.startsWhenNeeded"))
}

fn restore_value(
    root: Root,
    key: &str,
    value: &str,
    existing_segments: usize,
    previous: Option<&RegValue>,
    s: &System,
) -> SysResult<()> {
    if let Some(data) = previous {
        return s.registry.write(root, key, value, data);
    }
    match s.registry.remove_value(root, key, value) {
        Err(e) if e.cause != Cause::NotFound => return Err(e),
        _ => {}
    }
    // Removes the keys we created, as long as nobody stored anything in them.
    let parts: Vec<_> = key.split('\\').collect();
    for n in (existing_segments.max(1) + 1..=parts.len()).rev() {
        let segment = parts[..n].join("\\");
        if !s.registry.exists(root, &segment) {
            continue;
        }
        if !s.registry.subkeys(root, &segment)?.is_empty() || !s.registry.values(root, &segment)?.is_empty() {
            break;
        }
        s.registry.delete(root, &segment)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Catalog, CatalogItem, Category, Data, Mechanism, Risk, Rule};
    use crate::memory::Memory;
    use crate::ports::{Registry as _, ServiceState};

    const fn item(id: &'static str, mechanism: Mechanism) -> CatalogItem {
        CatalogItem { id, category: Category::Telemetry, risk: Risk::Low, mechanism }
    }

    const fn rule(key: &'static str) -> Rule {
        Rule { root: Root::Machine, key, value: "V", disabled: Data::Number(0) }
    }

    static ITEMS: &[CatalogItem] = &[
        item("service", Mechanism::Service("S")),
        item("tasks", Mechanism::Tasks(&[r"\One", r"\Missing"])),
        item(
            "settings",
            Mechanism::Settings { groups: &[&[rule(r"A\New")], &[rule(r"A\B")]], absent_means_disabled: false },
        ),
        item(
            "forbidden",
            Mechanism::Settings { groups: &[&[rule(r"A\C")], &[rule("Forbidden")]], absent_means_disabled: false },
        ),
        item("null", Mechanism::Settings { groups: &[&[rule("A\0B")]], absent_means_disabled: false }),
    ];
    const AREA: Catalog = Catalog(ITEMS);

    fn apply_to(area: &dyn ReversibleArea, mode: Mode, m: &Memory, operation: &str, ids: &[&str]) {
        let ids: Vec<String> = ids.iter().map(|i| (*i).into()).collect();
        apply(area, mode, operation, "S-1-0", &ids, &m.system(), m).unwrap();
    }

    fn undo_all(m: &Memory) {
        let refs: Vec<_> = m.history().into_iter().map(|e| (e.operation, e.id)).collect();
        undo(&refs, &|_| m.system(), m).unwrap();
    }

    #[test]
    fn the_machine_goes_back_exactly_to_how_it_was() {
        let m = Memory::default();
        m.add_service("S", ServiceState { start_type: START_AUTOMATIC, delayed: true, running: true });
        m.add_task(r"\One", true);
        m.write(Root::Machine, r"A\B", "V", &RegValue::text("before")).unwrap();
        let before = m.snapshot();
        apply_to(&AREA, Mode::Disable, &m, "1", &["service", "tasks", "settings"]);
        assert!(
            m.history()
                .iter()
                .all(|e| e.situation == Situation::Applied && e.mode == Mode::Disable && e.note.is_empty())
        );
        assert_eq!(m.system().registry.read(Root::Machine, r"A\New", "V").unwrap(), Some(RegValue::number(0)));
        // Repeating it does nothing: it is already disabled.
        apply_to(&AREA, Mode::Disable, &m, "2", &["service", "tasks", "settings"]);
        assert_eq!(m.history().len(), 3);
        undo_all(&m);
        assert!(m.history().iter().all(|e| e.situation == Situation::Undone));
        assert_eq!(m.snapshot(), before);
    }

    #[test]
    fn if_one_step_fails_the_whole_item_is_restored() {
        let m = Memory::default();
        m.write(Root::Machine, "A", "Someone else's", &RegValue::number(1)).unwrap();
        m.protect("Forbidden");
        let before = m.snapshot();
        apply_to(&AREA, Mode::Disable, &m, "1", &["forbidden"]);
        let e = m.history().remove(0);
        assert_eq!((e.situation, e.error.clone()), (Situation::Failed, Message::new("errors.denied")));
        assert!(!e.can_undo());
        assert_eq!(m.snapshot(), before);
    }

    /// A key with a value, a subkey that can be deleted and another that cannot.
    fn half_locked_key() -> (Memory, Backup) {
        let m = Memory::default();
        for key in ["K", r"K\Free\Inside", r"K\Locked"] {
            m.write(Root::User, key, "V", &RegValue::text(key)).unwrap();
        }
        m.protect(r"K\Locked");
        let backup = m.system().back_up_key(Root::User, "K").unwrap();
        (m, backup)
    }

    fn remove(backup: &Backup, stored: &Backup, m: &Memory) -> Outcome {
        let step = Step { backup: backup.clone(), action: Action::Remove };
        apply_steps(&[step], std::slice::from_ref(stored), &m.system())
    }

    #[test]
    fn a_key_deleted_halfway_is_completed_again() {
        let (m, backup) = half_locked_key();
        let before = m.snapshot();
        let outcome = remove(&backup, &backup, &m);
        assert_eq!(m.snapshot(), before);
        assert_eq!(outcome.situation, Some(Situation::Failed));
    }

    /// Otherwise the backup would be there but nobody could use it.
    #[test]
    fn a_key_that_cannot_be_completed_can_still_be_undone() {
        let (m, backup) = half_locked_key();
        let Backup::RegKey { root, key, mut content } = backup.clone() else { unreachable!() };
        // Something else was there, and it cannot be written again.
        content.push(KeyNode { key: r"Locked\Gone".into(), values: vec![] });
        let outcome = remove(&backup, &Backup::RegKey { root, key, content }, &m);
        assert_eq!(outcome.situation, Some(Situation::Pending));
    }

    #[test]
    fn undoing_what_was_left_halfway_fills_in_what_is_missing() {
        // The change stopped halfway, or a previous attempt to undo it did.
        undo_halfway(Situation::Pending, Message::default());
        undo_halfway(Situation::Applied, Message::new("errors.denied"));
    }

    fn undo_halfway(situation: Situation, error: Message) {
        let (m, backup) = half_locked_key();
        assert!(m.system().registry.delete(Root::User, "K").is_err());
        // What another program wrote in the meantime is respected.
        m.write(Root::User, "K", "V", &RegValue::text("newer")).unwrap();
        let entry = Entry {
            operation: "1".into(),
            id: "k".into(),
            name: String::new(),
            mode: Mode::Remove,
            situation,
            date: 0,
            sid: "S-1-0".into(),
            backups: vec![backup.to_text()],
            note: Message::default(),
            error,
        };
        m.save(&entry).unwrap();
        undo_all(&m);
        assert_eq!(m.history()[0].situation, Situation::Undone);
        let read = |key| m.system().registry.read(Root::User, key, "V").unwrap();
        assert_eq!(read(r"K\Free\Inside"), Some(RegValue::text(r"K\Free\Inside")));
        assert_eq!(read("K"), Some(RegValue::text("newer")));
    }

    /// Windows separates the stored backups with null characters: one inside would split it in two.
    #[test]
    fn nothing_changes_if_the_backup_has_a_null_character() {
        let m = Memory::default();
        let before = m.snapshot();
        apply_to(&AREA, Mode::Disable, &m, "1", &["null"]);
        let e = m.history().remove(0);
        assert_eq!((e.situation, e.error.clone()), (Situation::Failed, Message::new("errors.noExactCopy")));
        assert!(e.backups.is_empty());
        assert_eq!(m.snapshot(), before);
    }

    #[test]
    fn a_backup_is_never_replaced() {
        let m = Memory::default();
        apply_to(&AREA, Mode::Disable, &m, "1", &["settings"]);
        m.write(Root::Machine, r"A\B", "V", &RegValue::text("changed later")).unwrap();
        let before = (m.snapshot(), m.history());
        assert!(apply(&AREA, Mode::Disable, "1", "S-1-0", &["settings".into()], &m.system(), &m).is_err());
        assert_eq!((m.snapshot(), m.history()), before);
    }

    #[test]
    fn a_damaged_backup_is_not_partly_restored() {
        let m = Memory::default();
        apply_to(&AREA, Mode::Disable, &m, "1", &["settings"]);
        let mut e = m.history().remove(0);
        e.backups.push("garbage".into());
        m.save(&e).unwrap();
        let before = m.snapshot();
        undo_all(&m);
        assert_eq!(m.history()[0].situation, Situation::Applied);
        assert_eq!(m.history()[0].error, Message::new("errors.damagedCopy"));
        assert_eq!(m.snapshot(), before);
    }

    #[test]
    fn stored_situations_do_not_change() {
        assert_eq!(Situation::ALL.map(|(_, t)| t), ["pendiente", "aplicado", "deshecho", "fallido"]);
        assert!(Situation::ALL.iter().all(|(s, t)| Situation::from_text(t) == *s && s.to_text() == *t));
    }

    /// An area the rest of the core knows nothing about. If making it work required touching the
    /// engine, the commands or another area, the separation would be broken.
    #[test]
    fn a_new_area_needs_no_other_changes() {
        use crate::commands::{Command, parse_command, serve};
        use crate::ports::{Cleaner, Mailbox, Recycler, Stayed};

        struct Menu;
        impl ReversibleArea for Menu {
            fn command(&self) -> &'static str {
                "--menu"
            }
            fn modes(&self) -> &'static [Mode] {
                &[Mode::Remove]
            }
            fn recognizes(&self, id: &str) -> bool {
                id == "menu-open"
            }
            fn propose<'a>(
                &'a self,
                _: Mode,
                ids: &'a [String],
                _: &str,
                s: &'a System,
            ) -> Box<dyn Iterator<Item = Proposal> + 'a> {
                Box::new(ids.iter().map(|id| {
                    Proposal {
                        id: id.clone(),
                        name: "Open with".into(),
                        steps: s
                            .back_up_key(Root::User, r"Menu\Open")
                            .map(|backup| vec![Step { backup, action: Action::Remove }])
                            .map_err(|e| e.reason()),
                    }
                }))
            }
        }
        struct Nothing;
        impl Cleaner for Nothing {
            fn analyze(&self, _: &'static crate::cleanup::Zone, _: &dyn Fn() -> bool) -> crate::cleanup::Finding {
                unreachable!()
            }
            fn delete(&self, _: &[crate::cleanup::Piece], _: &crate::cleanup::Progress) -> crate::cleanup::Balance {
                unreachable!()
            }
        }
        impl Recycler for Nothing {
            fn recycle(&self, _: &[std::path::PathBuf]) -> Vec<Stayed> {
                unreachable!()
            }
            fn is_there(&self, _: &std::path::Path) -> bool {
                unreachable!()
            }
        }
        impl Mailbox for Nothing {
            fn leave(&self, _: &str, _: crate::cleanup::Balance) -> TextResult<()> {
                unreachable!()
            }
            fn collect_balance(&self, _: &str) -> TextResult<crate::cleanup::Balance> {
                unreachable!()
            }
        }

        static AREAS: &crate::commands::Areas = &[&Catalog::WINDOWS, &Menu];
        let m = Memory::default();
        m.write(Root::User, r"Menu\Open\Command", "", &RegValue::text("x.exe")).unwrap();
        let before = m.snapshot();
        let request = |t: &str| {
            let command: Option<Command> = parse_command(&t.split(' ').map(Into::into).collect::<Vec<_>>(), AREAS);
            serve(command.expect(t), &|_| m.system(), &m, &Nothing, &Nothing, &Nothing).unwrap();
        };
        request("--menu 1 S-1-0 menu-open");
        assert!(!m.exists(Root::User, r"Menu\Open") && m.history()[0].mode == Mode::Remove);
        request("--undo 1/menu-open");
        assert_eq!(m.snapshot(), before);
    }
}
