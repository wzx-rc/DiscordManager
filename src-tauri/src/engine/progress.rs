//! Unlock roles by message count ("5 messages: images, 15 messages: links").
//!
//! Discord can't count messages by itself, so the engine does it: each message a
//! member writes in the server counts once (too-short messages and rapid-fire
//! bursts don't), and when a member reaches a step the bot gives them the step's
//! role. Only counts are kept, never message text.
//!
//! The bot only sees messages while the app is open. When it was closed, the
//! catch-up read at start counts what was missed, so nobody loses progress;
//! members simply get their role a little later. Locked stays locked.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// messages needed
    pub messages: u32,
    /// role given at this step
    pub add_role: u64,
    /// role taken away at this step (e.g. the newcomer role)
    #[serde(default)]
    pub remove_role: Option<u64>,
    /// what the step unlocks, for the log ("images", "links")
    #[serde(default)]
    pub label: String,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Counter {
    pub count: u32,
    /// unix seconds of the last counted message
    pub last: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Progression {
    pub enabled: bool,
    /// only messages written after this time count (RFC 3339)
    pub since: Option<String>,
    pub steps: Vec<Step>,
    /// messages shorter than this (in characters, trimmed) don't count
    pub min_chars: usize,
    /// at most one counted message per member in this many seconds
    pub cooldown_secs: i64,
    /// members with any of these roles are never counted nor promoted (staff, veterans)
    pub skip_roles: Vec<u64>,
    pub counts: HashMap<u64, Counter>,
}

impl Default for Progression {
    fn default() -> Self {
        Progression { enabled: false, since: None, steps: vec![], min_chars: 3, cooldown_secs: 60, skip_roles: vec![], counts: HashMap::new() }
    }
}

impl Progression {
    /// Counts a message if it qualifies. Returns the member's new count when it did.
    pub fn count(&mut self, user: u64, roles: &[u64], at: DateTime<Utc>, chars: usize) -> Option<u32> {
        if !self.enabled || self.steps.is_empty() || roles.iter().any(|r| self.skip_roles.contains(r)) {
            return None;
        }
        if let Some(since) = self.since.as_deref().and_then(|s| DateTime::parse_from_rfc3339(s).ok()) {
            if at < since {
                return None;
            }
        }
        if chars < self.min_chars {
            return None;
        }
        let c = self.counts.entry(user).or_default();
        let t = at.timestamp();
        if c.count > 0 && (t - c.last).abs() < self.cooldown_secs {
            return None;
        }
        c.count += 1;
        c.last = t;
        Some(c.count)
    }

    /// Steps the member has reached but whose role they don't have yet.
    pub fn due(&self, user: u64, roles: &[u64]) -> Vec<Step> {
        let n = self.counts.get(&user).map(|c| c.count).unwrap_or(0);
        self.steps.iter().filter(|s| n >= s.messages && !roles.contains(&s.add_role)).cloned().collect()
    }

    /// Members who reached a step without its role (to retry after a failure or a restart).
    pub fn all_due(&self, members: &HashMap<u64, Vec<u64>>) -> Vec<(u64, Step)> {
        let mut out = vec![];
        for user in self.counts.keys() {
            if let Some(roles) = members.get(user) {
                for s in self.due(*user, roles) {
                    out.push((*user, s));
                }
            }
        }
        out
    }

    pub fn summary(&self) -> serde_json::Value {
        let mut per_step = vec![];
        for s in &self.steps {
            let reached = self.counts.values().filter(|c| c.count >= s.messages).count();
            per_step.push(serde_json::json!({ "messages": s.messages, "addRole": s.add_role.to_string(), "removeRole": s.remove_role.map(|r| r.to_string()), "label": s.label, "membersReached": reached }));
        }
        serde_json::json!({
            "enabled": self.enabled,
            "since": self.since,
            "minChars": self.min_chars,
            "cooldownSecs": self.cooldown_secs,
            "skipRoles": self.skip_roles.iter().map(|r| r.to_string()).collect::<Vec<_>>(),
            "steps": per_step,
            "membersCounting": self.counts.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p() -> Progression {
        Progression {
            enabled: true,
            since: Some("2026-01-01T00:00:00Z".into()),
            steps: vec![Step { messages: 5, add_role: 50, remove_role: None, label: "images".into() }, Step { messages: 15, add_role: 150, remove_role: Some(9), label: "links".into() }],
            skip_roles: vec![1],
            ..Default::default()
        }
    }

    #[test]
    fn counts_and_unlocks() {
        let mut p = p();
        let t0 = DateTime::parse_from_rfc3339("2026-12-18T10:00:00Z").unwrap().with_timezone(&Utc);
        for i in 0..5 {
            assert_eq!(p.count(7, &[9], t0 + chrono::Duration::seconds(90 * i), 10), Some(i as u32 + 1));
        }
        let due = p.due(7, &[9]);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].add_role, 50);
        assert!(p.due(7, &[9, 50]).is_empty());
        for i in 5..15 {
            p.count(7, &[9, 50], t0 + chrono::Duration::seconds(90 * i), 10);
        }
        assert_eq!(p.due(7, &[9, 50])[0].add_role, 150);
    }

    #[test]
    fn ignores_short_bursts_old_and_staff() {
        let mut p = p();
        let t0 = DateTime::parse_from_rfc3339("2026-12-18T10:00:00Z").unwrap().with_timezone(&Utc);
        assert_eq!(p.count(7, &[], t0, 2), None, "too short");
        assert_eq!(p.count(7, &[], t0, 10), Some(1));
        assert_eq!(p.count(7, &[], t0 + chrono::Duration::seconds(5), 10), None, "too fast");
        assert_eq!(p.count(8, &[1], t0, 10), None, "staff role");
        let old = DateTime::parse_from_rfc3339("2025-06-01T10:00:00Z").unwrap().with_timezone(&Utc);
        assert_eq!(p.count(9, &[], old, 10), None, "before start");
        p.enabled = false;
        assert_eq!(p.count(7, &[], t0 + chrono::Duration::seconds(60), 10), None, "off");
    }
}
