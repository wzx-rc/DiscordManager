//! Spam guard: the same message (text, link or picture) posted by one member in
//! several channels within a short time.
//!
//! - in `timeout_channels` channels (default 2): those messages are deleted and the
//!   member is timed out (it can be a clumsy member),
//! - in `ban_channels` channels or more (default 3), or `link_ban_channels` (default 2)
//!   when the message holds a link or a picture: the member is banned and their
//!   last 24 h of messages are deleted.
//! Members with an `exempt_roles` role are never touched; members with a
//! `no_ban_roles` role are only timed out (an old account that starts spamming is
//! usually hacked). Only a hash of each message is kept, in memory, for the window.
//!
//! The guard runs only after the owner turns it on in the app (Settings). Claude can
//! tune it through a plan but cannot switch it on.

use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct GuardConfig {
    pub enabled: bool,
    /// when it was turned on (RFC 3339): older messages are never judged
    pub since: Option<String>,
    pub window_secs: i64,
    pub timeout_channels: usize,
    pub ban_channels: usize,
    /// when the message holds a link or a picture (spam's usual payload)
    pub link_ban_channels: usize,
    pub timeout_minutes: u32,
    /// text-only messages shorter than this are ignored ("hi", "gg")
    pub min_chars: usize,
    pub exempt_roles: Vec<u64>,
    pub no_ban_roles: Vec<u64>,
}

impl Default for GuardConfig {
    fn default() -> Self {
        GuardConfig { enabled: false, since: None, window_secs: 60, timeout_channels: 2, ban_channels: 3, link_ban_channels: 2, timeout_minutes: 60, min_chars: 10, exempt_roles: vec![], no_ban_roles: vec![] }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub enum Verdict {
    /// delete these (channel, message) and time the member out
    Timeout { messages: Vec<(u64, u64)>, channels: usize },
    /// ban and delete the last 24 h of messages
    Ban { channels: usize },
}

#[derive(Clone)]
struct Seen {
    hash: u64,
    channel: u64,
    message: u64,
    at: i64,
}

#[derive(Default)]
pub struct Guard {
    recent: HashMap<u64, Vec<Seen>>,
    /// members already acted on for a hash (no double timeout / ban)
    handled: HashSet<(u64, u64, bool)>,
}

/// What a message looks like for comparison: text in lower case with spaces folded,
/// plus attachment names and sizes.
pub fn fingerprint(content: &str, attachments: &[(String, u32)]) -> Option<(u64, usize)> {
    let text = content.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    if text.is_empty() && attachments.is_empty() {
        return None;
    }
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    for (name, size) in attachments {
        name.to_lowercase().hash(&mut h);
        size.hash(&mut h);
    }
    let weight = if attachments.is_empty() && !text.contains("http") { text.chars().count() } else { usize::MAX };
    Some((h.finish(), weight))
}

impl Guard {
    #[allow(clippy::too_many_arguments)]
    pub fn check(&mut self, cfg: &GuardConfig, user: u64, roles: &[u64], channel: u64, message: u64, at: i64, fp: Option<(u64, usize)>) -> Option<Verdict> {
        if !cfg.enabled || roles.iter().any(|r| cfg.exempt_roles.contains(r)) {
            return None;
        }
        let (hash, weight) = fp?;
        if weight < cfg.min_chars {
            return None;
        }
        let list = self.recent.entry(user).or_default();
        let newest = list.iter().map(|s| s.at).max().unwrap_or(at).max(at);
        list.retain(|s| newest - s.at <= cfg.window_secs * 10);
        if list.iter().any(|s| s.message == message) {
            return None;
        }
        list.push(Seen { hash, channel, message, at });
        if list.len() > 50 {
            list.remove(0);
        }
        let same: Vec<&Seen> = list.iter().filter(|s| s.hash == hash && (s.at - at).abs() <= cfg.window_secs).collect();
        let channels: HashSet<u64> = same.iter().map(|s| s.channel).collect();
        let n = channels.len();
        let can_ban = !roles.iter().any(|r| cfg.no_ban_roles.contains(r));
        let ban_at = if weight == usize::MAX { cfg.link_ban_channels } else { cfg.ban_channels };
        if n >= ban_at.max(2) && can_ban {
            if self.handled.insert((user, hash, true)) {
                return Some(Verdict::Ban { channels: n });
            }
            return None;
        }
        if n >= cfg.timeout_channels.max(2) {
            let messages: Vec<(u64, u64)> = same.iter().map(|s| (s.channel, s.message)).collect();
            // First time: delete all and time out. Later copies: delete them too.
            self.handled.insert((user, hash, false));
            return Some(Verdict::Timeout { messages, channels: n });
        }
        None
    }

    /// Forget a member's recent messages (after a ban).
    pub fn forget(&mut self, user: u64) {
        self.recent.remove(&user);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> GuardConfig {
        GuardConfig { enabled: true, exempt_roles: vec![1], no_ban_roles: vec![2], ..Default::default() }
    }

    #[test]
    fn spam_in_three_channels_is_banned() {
        let (c, mut g) = (cfg(), Guard::default());
        let fp = fingerprint("Check out my new video today, it is great", &[]);
        assert_eq!(g.check(&c, 7, &[], 10, 100, 0, fp), None);
        assert!(matches!(g.check(&c, 7, &[], 11, 101, 2, fp), Some(Verdict::Timeout { channels: 2, .. })));
        assert_eq!(g.check(&c, 7, &[], 12, 102, 4, fp), Some(Verdict::Ban { channels: 3 }));
        assert_eq!(g.check(&c, 7, &[], 13, 103, 5, fp), None, "banned once");
        let link = fingerprint("Check my channel https://youtube.com/@x", &[]);
        assert_eq!(g.check(&c, 8, &[], 10, 200, 0, link), None);
        assert_eq!(g.check(&c, 8, &[], 11, 201, 1, link), Some(Verdict::Ban { channels: 2 }), "link in 2 channels");
    }

    #[test]
    fn trusted_and_slow_and_short() {
        let (c, mut g) = (cfg(), Guard::default());
        let fp = fingerprint("https://example.com", &[]);
        let c = GuardConfig { link_ban_channels: 3, ..c };
        assert_eq!(g.check(&c, 1, &[1], 10, 1, 0, fp), None);
        assert_eq!(g.check(&c, 1, &[1], 11, 2, 1, fp), None, "exempt");
        g.check(&c, 2, &[2], 10, 3, 0, fp);
        g.check(&c, 2, &[2], 11, 4, 1, fp);
        assert!(matches!(g.check(&c, 2, &[2], 12, 5, 2, fp), Some(Verdict::Timeout { .. })), "veteran: timeout, not ban");
        g.check(&c, 3, &[], 10, 6, 0, fp);
        assert_eq!(g.check(&c, 3, &[], 11, 7, 200, fp), None, "minutes apart");
        let hi = fingerprint("hello all", &[]);
        g.check(&c, 4, &[], 10, 8, 0, hi);
        assert_eq!(g.check(&c, 4, &[], 11, 9, 1, hi), None, "short text");
        assert_eq!(fingerprint("  Hello   World ", &[]), fingerprint("hello world", &[]));
    }
}
