//! Message statistics, built from the bot's gateway events plus a one-time
//! read of recent history. Only counts are kept, never message content.

use chrono::{DateTime, Datelike, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct ChannelCursor {
    /// newest message id counted in this channel
    pub newest: u64,
    /// oldest message id counted (history read goes backwards from here)
    pub oldest: u64,
    /// history read finished (reached the window or the cap)
    pub history_done: bool,
    pub history_count: u32,
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Stats {
    /// date (YYYY-MM-DD, UTC) -> messages per hour of day
    pub hours: BTreeMap<String, [u32; 24]>,
    /// date -> channel id -> messages
    pub channels: BTreeMap<String, HashMap<u64, u32>>,
    /// user id -> dates they wrote on (sorted, deduplicated, last 120)
    pub authors: HashMap<u64, Vec<String>>,
    /// user id -> last message time (RFC 3339)
    pub last_seen: HashMap<u64, String>,
    /// date -> joins / leaves seen live
    pub joins: BTreeMap<String, u32>,
    pub leaves: BTreeMap<String, u32>,
    pub cursors: HashMap<u64, ChannelCursor>,
}

pub const HISTORY_DAYS: i64 = 90;
pub const HISTORY_CAP: u32 = 3000;

impl Stats {
    pub fn record(&mut self, channel: u64, author: u64, at: DateTime<Utc>) {
        let date = at.format("%Y-%m-%d").to_string();
        self.hours.entry(date.clone()).or_insert([0; 24])[at.hour() as usize] += 1;
        *self.channels.entry(date.clone()).or_default().entry(channel).or_insert(0) += 1;
        let days = self.authors.entry(author).or_default();
        if !days.contains(&date) {
            days.push(date);
            days.sort();
            if days.len() > 120 {
                days.remove(0);
            }
        }
        let iso = at.to_rfc3339();
        let e = self.last_seen.entry(author).or_insert_with(|| iso.clone());
        if *e < iso {
            *e = iso;
        }
    }

    pub fn day_total(&self, date: &str) -> u32 {
        self.hours.get(date).map(|h| h.iter().sum()).unwrap_or(0)
    }

    pub fn coverage_since(&self) -> Option<String> {
        self.hours.keys().next().cloned()
    }

    /// 7 rows (Mon..Sun) x 24 hours over the given dates.
    pub fn heatmap(&self, dates: &[String]) -> Vec<Vec<u32>> {
        let mut out = vec![vec![0u32; 24]; 7];
        for d in dates {
            if let (Some(h), Ok(day)) = (self.hours.get(d), chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d")) {
                let wd = day.weekday().num_days_from_monday() as usize;
                for (i, v) in h.iter().enumerate() {
                    out[wd][i] += v;
                }
            }
        }
        out
    }

    pub fn channel_totals(&self, dates: &[String]) -> HashMap<u64, u32> {
        let mut out = HashMap::new();
        for d in dates {
            if let Some(m) = self.channels.get(d) {
                for (c, n) in m {
                    *out.entry(*c).or_insert(0) += n;
                }
            }
        }
        out
    }

    pub fn active_authors(&self, from: &str) -> usize {
        self.authors.values().filter(|d| d.last().map(|x| x.as_str() >= from).unwrap_or(false)).count()
    }
}

/// The last `n` dates up to today (UTC), oldest first.
pub fn last_dates(n: i64) -> Vec<String> {
    let today = Utc::now().date_naive();
    (0..n).rev().map(|i| (today - chrono::Duration::days(i)).format("%Y-%m-%d").to_string()).collect()
}
