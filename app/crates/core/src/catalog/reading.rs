//! Reads the status of each item. It changes nothing and needs no administrator rights.

use super::{CatalogItem, Data, Mechanism, Rule};
use crate::change::RegValue;
use crate::engine::{START_AUTOMATIC, START_DISABLED, START_MANUAL};
use crate::message::Message;
use crate::ports::System;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Running, scheduled or allowed.
    Active,
    /// Stopped now, but Windows may start it.
    Stopped,
    Disabled,
    /// Windows did not allow reading it.
    NoData,
}

/// What was read about a catalog item.
#[derive(Clone, Debug)]
pub struct Reading {
    pub item: &'static CatalogItem,
    pub status: Status,
    /// Translation key of the status in words.
    pub text: &'static str,
    /// Key of the title and value, for the advanced mode.
    pub technical: Vec<(&'static str, Message)>,
}

pub fn read(items: &'static [CatalogItem], s: &System) -> Result<Vec<Reading>, Message> {
    s.services.check().map_err(|e| Message::new("errors.servicesUnreadable").then(e.message))?;
    Ok(items
        .iter()
        .filter_map(|e| match e.mechanism {
            Mechanism::Service(name) => read_service(e, name, s),
            Mechanism::Tasks(paths) => read_tasks(e, paths, s),
            Mechanism::Settings { groups, absent_means_disabled } => {
                Some(read_settings(e, groups, absent_means_disabled, s))
            }
        })
        .collect())
}

fn read_service(item: &'static CatalogItem, name: &str, s: &System) -> Option<Reading> {
    let d = match s.services.detail(name) {
        Ok(d) => d?,
        Err(e) => {
            return Some(Reading {
                item,
                status: Status::NoData,
                text: "status.noData",
                technical: vec![("technical.name", Message::raw(name)), ("technical.error", e.message)],
            });
        }
    };
    // A disabled service that is still running will not start again.
    let (status, text) = match (d.start_type == START_DISABLED, d.running) {
        (true, true) => (Status::Disabled, "status.stopsOnRestart"),
        (true, false) => (Status::Disabled, "status.disabled"),
        (false, true) => (Status::Active, "status.active"),
        (false, false) => (Status::Stopped, "status.stopped"),
    };
    let start_type = match d.start_type {
        START_AUTOMATIC => "technical.automatic",
        START_MANUAL => "technical.manual",
        START_DISABLED => "technical.disabled",
        _ => "technical.other",
    };
    let dependents = match d.active_dependents {
        Some(d) if d.is_empty() => Message::new("technical.none"),
        Some(d) => Message::raw(d.join(", ")),
        None => Message::new("technical.unknown"),
    };
    let technical = vec![
        ("technical.service", Message::raw(format!("{name} ({})", d.visible))),
        ("technical.startType", Message::new(start_type)),
        ("technical.dependents", dependents),
        ("technical.path", Message::raw(d.path)),
    ];
    Some(Reading { item, status, text, technical })
}

fn read_tasks(item: &'static CatalogItem, paths: &[&str], s: &System) -> Option<Reading> {
    let mut technical = Vec::new();
    let (mut enabled_count, mut total, mut failures) = (0, 0, 0);
    for path in paths {
        let detail = match s.tasks.enabled(path) {
            Ok(None) => continue,
            Ok(Some(on)) => {
                total += 1;
                enabled_count += usize::from(on);
                Message::new(if on { "technical.taskEnabled" } else { "technical.taskDisabled" }).with("path", path)
            }
            Err(e) => {
                failures += 1;
                Message::raw(format!("{path}:")).then(e.message)
            }
        };
        technical.push(("technical.task", detail));
    }
    if total + failures == 0 {
        return None;
    }
    let (status, text) = summarize(
        total - enabled_count,
        total,
        failures,
        ["status.scheduled", "status.taskDisabled", "status.partlyDisabled"],
    );
    Some(Reading { item, status, text, technical })
}

#[derive(Debug, PartialEq, Eq)]
enum RawValue {
    Absent,
    Number(u32),
    Text(String),
    Error(u32),
}

/// Windows code for data of an unexpected type.
const UNEXPECTED_TYPE: u32 = 1630;

fn read_value(rule: &Rule, s: &System) -> RawValue {
    let v = match s.registry.read(rule.root, rule.key, rule.value) {
        Ok(Some(v)) => v,
        Ok(None) => return RawValue::Absent,
        Err(e) => return RawValue::Error(e.code),
    };
    match (v.as_number(), v.as_text()) {
        (Some(n), _) => RawValue::Number(n),
        (_, Some(t)) if v.value_type == RegValue::EXPANDABLE_TEXT => RawValue::Text(s.programs.expand(&t)),
        (_, Some(t)) => RawValue::Text(t),
        _ => RawValue::Error(UNEXPECTED_TYPE),
    }
}

fn satisfied(value: &RawValue, expected: Data, absent_means_disabled: bool) -> bool {
    match (value, expected) {
        (RawValue::Absent, _) => absent_means_disabled,
        (RawValue::Number(n), Data::Number(e)) => *n == e,
        (RawValue::Text(t), Data::Text(e)) => t.eq_ignore_ascii_case(e),
        _ => false,
    }
}

fn read_settings(item: &'static CatalogItem, groups: &[&[Rule]], absent_means_disabled: bool, s: &System) -> Reading {
    let mut technical: Vec<(&'static str, Message)> = Vec::new();
    let (mut blocked_count, mut failures) = (0, 0);
    for group in groups {
        let (mut blocked, mut error) = (false, false);
        for rule in *group {
            let value = read_value(rule, s);
            blocked |= satisfied(&value, rule.disabled, absent_means_disabled);
            error |= matches!(value, RawValue::Error(_));
            let name = format!("{}\\{}\\{}", rule.root.short_name(), rule.key, rule.value);
            let current = match value {
                RawValue::Absent => Message::new("technical.valueAbsent").with("value", name),
                RawValue::Number(n) => Message::raw(format!("{name} = {n}")),
                RawValue::Text(t) => Message::raw(format!("{name} = {t}")),
                RawValue::Error(c) => Message::new("technical.valueError").with("value", name).with("code", c),
            };
            let line = ("technical.registryValue", current);
            // One entry may accept several values; showing it once is enough.
            if !technical.contains(&line) {
                technical.push(line);
            }
        }
        blocked_count += usize::from(blocked);
        failures += usize::from(error && !blocked);
    }
    let (status, text) = summarize(
        blocked_count,
        groups.len() - failures,
        failures,
        ["status.allowed", "status.blocked", "status.partlyBlocked"],
    );
    Reading { item, status, text, technical }
}

/// Sums up several parts into one status. A failed read is never presented as "disabled".
fn summarize(disabled_count: usize, total: usize, failures: usize, texts: [&'static str; 3]) -> (Status, &'static str) {
    let [active, disabled, partly] = texts;
    if disabled_count < total {
        (Status::Active, if disabled_count == 0 { active } else { partly })
    } else if failures > 0 {
        (Status::NoData, "status.noData")
    } else {
        (Status::Disabled, disabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: [&str; 3] = ["status.allowed", "status.blocked", "status.partlyBlocked"];

    #[test]
    fn summarizes_states() {
        assert_eq!(summarize(0, 2, 0, T).1, T[0]);
        assert_eq!(summarize(1, 2, 0, T), (Status::Active, T[2]));
        assert_eq!(summarize(2, 2, 0, T).0, Status::Disabled);
    }

    #[test]
    fn a_failed_read_does_not_count_as_disabled() {
        assert_eq!(summarize(0, 0, 1, T).0, Status::NoData);
        assert_eq!(summarize(1, 1, 1, T).0, Status::NoData);
    }

    #[test]
    fn an_absent_value_depends_on_the_setting() {
        assert!(!satisfied(&RawValue::Absent, Data::Number(0), false));
        assert!(satisfied(&RawValue::Absent, Data::Number(0), true));
        assert!(satisfied(&RawValue::Text("deny".into()), Data::Text("Deny"), false));
        assert!(!satisfied(&RawValue::Number(1), Data::Number(0), false));
        assert!(!satisfied(&RawValue::Error(5), Data::Number(0), true));
    }
}
