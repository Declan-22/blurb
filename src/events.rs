//! First-class offline Events & Scheduled Todos for komma.
//!
//! Events live either:
//! 1. Directly inside a note (as `@event [schedule] Title` or `- [ ] Task @{schedule}`),
//!    so editing or checking them from Home or the Calendar popup stays 100% in sync with the note.
//! 2. As standalone events in SQLite (`standalone_events`), created via `+ New` on Home.

use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveTime, Timelike};

use crate::persist::{FolderRecord, MeetingRecord, SpaceRecord, StandaloneEventRecord};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventSchedule {
    pub start_date: NaiveDate,
    pub start_time: Option<NaiveTime>,
    pub end_date: Option<NaiveDate>,
    pub end_time: Option<NaiveTime>,
}

impl EventSchedule {
    pub fn on_date(date: NaiveDate) -> Self {
        Self {
            start_date: date,
            start_time: None,
            end_date: None,
            end_time: None,
        }
    }

    /// Effective inclusive end date (equals `start_date` when single-day).
    pub fn effective_end_date(&self) -> NaiveDate {
        self.end_date
            .filter(|&d| d >= self.start_date)
            .unwrap_or(self.start_date)
    }

    pub fn is_multi_day(&self) -> bool {
        self.effective_end_date() > self.start_date
    }

    pub fn occurs_on(&self, date: NaiveDate) -> bool {
        date >= self.start_date && date <= self.effective_end_date()
    }

    pub fn is_on_or_after(&self, date: NaiveDate) -> bool {
        self.effective_end_date() >= date
    }

    pub fn sort_key(&self) -> (NaiveDate, u32) {
        let mins = self
            .start_time
            .map(|t| t.hour() * 60 + t.minute())
            .unwrap_or(u32::MAX);
        (self.start_date, mins)
    }

    /// Canonical compact serialization used inside `@{...}` and `@event [...]`:
    /// - `2026-12-21`
    /// - `2026-12-21 16:00`
    /// - `2026-12-21 16:00-17:15`
    /// - `2026-12-21..2026-12-25`
    /// - `2026-12-21..2026-12-25 09:00-17:00`
    pub fn to_tag_string(&self) -> String {
        let mut s = self.start_date.format("%Y-%m-%d").to_string();
        if let Some(ed) = self.end_date.filter(|&d| d > self.start_date) {
            s.push_str("..");
            s.push_str(&ed.format("%Y-%m-%d").to_string());
        }
        if let Some(st) = self.start_time {
            s.push(' ');
            s.push_str(&st.format("%H:%M").to_string());
            if let Some(et) = self.end_time {
                s.push('-');
                s.push_str(&et.format("%H:%M").to_string());
            }
        }
        s
    }

    /// Parse canonical or forgiving schedule strings:
    /// `2026-12-21`, `2026-12-21 16:00`, `2026-12-21 16:00-17:15`,
    /// `2026-12-21 4:00pm-5:15pm`, `2026-12-21..2026-12-25`,
    /// `2026-12-21..2026-12-25 09:00-17:00`.
    pub fn parse(raw: &str) -> Option<Self> {
        let s = raw.trim();
        if s.is_empty() {
            return None;
        }
        // Support ISO-8601 timestamps like `2026-12-21T09:35:00+00:00` or `2026-12-21T09:35Z`
        let (date_part, time_part): (&str, Option<&str>) =
            if let Some((d, t)) = split_iso_datetime(s) {
                (d, Some(t))
            } else {
                let mut parts = s.splitn(2, char::is_whitespace);
                let dp = parts.next()?.trim();
                let tp = parts.next().map(str::trim).filter(|t| !t.is_empty());
                (dp, tp)
            };

        let (start_date, end_date) = if let Some((a, b)) = date_part.split_once("..") {
            let sd = NaiveDate::parse_from_str(a.trim(), "%Y-%m-%d").ok()?;
            let ed = NaiveDate::parse_from_str(b.trim(), "%Y-%m-%d").ok()?;
            (sd, if ed > sd { Some(ed) } else { None })
        } else {
            let sd = NaiveDate::parse_from_str(date_part, "%Y-%m-%d").ok()?;
            (sd, None)
        };

        let (start_time, end_time) = if let Some(tp) = time_part {
            let tp = strip_iso_tz_and_seconds(tp);
            // Split on `-`, `–`, or `—`
            let sep = tp
                .find('–')
                .or_else(|| tp.find('—'))
                .or_else(|| tp.find('-'));
            if let Some(idx) = sep {
                let left = tp[..idx].trim();
                let right = tp[idx + tp[idx..].chars().next()?.len_utf8()..].trim();
                let et = parse_flexible_time(right, None);
                // If left has no am/pm but right does, inherit right's meridiem when sensible.
                let right_is_pm = right.to_ascii_lowercase().contains("pm");
                let right_is_am = right.to_ascii_lowercase().contains("am");
                let hint_pm = if !left.to_ascii_lowercase().contains("am")
                    && !left.to_ascii_lowercase().contains("pm")
                {
                    if right_is_pm {
                        Some(true)
                    } else if right_is_am {
                        Some(false)
                    } else {
                        None
                    }
                } else {
                    None
                };
                let st = parse_flexible_time(left, hint_pm);
                (st, et)
            } else {
                (parse_flexible_time(tp, None), None)
            }
        } else {
            (None, None)
        };

        Some(Self {
            start_date,
            start_time,
            end_date,
            end_time,
        })
    }

    /// Compact chip label shown inline on a note block (e.g. `Today · 4:00 – 5:15 PM`, `Dec 24`, `Dec 24 – 28`).
    pub fn format_chip(&self, today: NaiveDate) -> String {
        let date_str = format_short_date_span(self.start_date, self.end_date, today);
        if let Some(time_str) = self.format_time_range() {
            format!("{date_str} · {time_str}")
        } else {
            date_str
        }
    }

    /// Subtitle shown under the event title in the Home "Coming up" card (Image 1 style).
    pub fn format_subtitle(&self, now: DateTime<Local>) -> String {
        let today = now.date_naive();
        let time_range = self.format_time_range();

        if self.occurs_on(today) {
            if let Some(st) = self.start_time {
                let now_mins = now.hour() as i32 * 60 + now.minute() as i32;
                let st_mins = st.hour() as i32 * 60 + st.minute() as i32;
                let et_mins = self
                    .end_time
                    .map(|et| et.hour() as i32 * 60 + et.minute() as i32)
                    .unwrap_or(st_mins + 30);
                let tr = time_range.unwrap_or_default();
                if now_mins >= st_mins && now_mins < et_mins {
                    return format!("In progress · {tr}");
                }
                if st_mins > now_mins && st_mins - now_mins <= 60 {
                    return format!("Starting soon · {tr}");
                }
                return tr;
            }
            if self.is_multi_day() {
                return format!(
                    "All day · {}",
                    format_short_date_span(self.start_date, self.end_date, today)
                );
            }
            return "All day".to_string();
        }

        let date_str = format_short_date_span(self.start_date, self.end_date, today);
        if let Some(tr) = time_range {
            format!("{date_str} · {tr}")
        } else {
            date_str
        }
    }

    pub fn format_time_range(&self) -> Option<String> {
        let st = self.start_time?;
        if let Some(et) = self.end_time {
            let st_pm = st.hour() >= 12;
            let et_pm = et.hour() >= 12;
            if st_pm == et_pm {
                Some(format!(
                    "{} – {} {}",
                    format_12h_no_ampm(st),
                    format_12h_no_ampm(et),
                    if et_pm { "PM" } else { "AM" }
                ))
            } else {
                Some(format!("{} – {}", format_12h(st), format_12h(et)))
            }
        } else {
            Some(format_12h(st))
        }
    }

    /// True if the event is starting within 60 minutes or currently in progress on `now`.
    pub fn is_imminent_or_live(&self, now: DateTime<Local>) -> bool {
        let today = now.date_naive();
        if !self.occurs_on(today) {
            return false;
        }
        let Some(st) = self.start_time else {
            return false;
        };
        let now_mins = now.hour() as i32 * 60 + now.minute() as i32;
        let st_mins = st.hour() as i32 * 60 + st.minute() as i32;
        let et_mins = self
            .end_time
            .map(|et| et.hour() as i32 * 60 + et.minute() as i32)
            .unwrap_or(st_mins + 30);
        (now_mins >= st_mins && now_mins < et_mins) || (st_mins > now_mins && st_mins - now_mins <= 60)
    }
}

pub fn format_12h(t: NaiveTime) -> String {
    let h12 = match t.hour() % 12 {
        0 => 12,
        h => h,
    };
    let ampm = if t.hour() >= 12 { "PM" } else { "AM" };
    format!("{h12}:{:02} {ampm}", t.minute())
}

fn format_12h_no_ampm(t: NaiveTime) -> String {
    let h12 = match t.hour() % 12 {
        0 => 12,
        h => h,
    };
    format!("{h12}:{:02}", t.minute())
}

fn format_short_date_span(start: NaiveDate, end: Option<NaiveDate>, today: NaiveDate) -> String {
    let fmt_single = |d: NaiveDate| -> String {
        if d == today {
            "Today".to_string()
        } else if d == today + chrono::Duration::days(1) {
            "Tomorrow".to_string()
        } else if d == today - chrono::Duration::days(1) {
            "Yesterday".to_string()
        } else if d.year() == today.year() {
            d.format("%b %-d").to_string()
        } else {
            d.format("%b %-d, %Y").to_string()
        }
    };

    if let Some(ed) = end.filter(|&d| d > start) {
        if start.year() == ed.year() && start.month() == ed.month() {
            format!("{} – {}", start.format("%b %-d"), ed.day())
        } else {
            format!("{} – {}", start.format("%b %-d"), ed.format("%b %-d"))
        }
    } else {
        fmt_single(start)
    }
}

/// Parse `"16:00"`, `"4:00pm"`, `"4pm"`, `"4:30 PM"`, `"9:15"`.
pub fn parse_flexible_time(raw: &str, hint_pm: Option<bool>) -> Option<NaiveTime> {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    let (core, is_pm, is_am) = if let Some(r) = s.strip_suffix("pm") {
        (r.trim(), true, false)
    } else if let Some(r) = s.strip_suffix("p.m.") {
        (r.trim(), true, false)
    } else if let Some(r) = s.strip_suffix("am") {
        (r.trim(), false, true)
    } else if let Some(r) = s.strip_suffix("a.m.") {
        (r.trim(), false, true)
    } else {
        (s.as_str(), false, false)
    };

    let (mut h, m): (u32, u32) = if let Some((hs, ms)) = core.split_once(':') {
        (hs.trim().parse().ok()?, ms.trim().parse().ok()?)
    } else {
        (core.parse().ok()?, 0)
    };
    if m >= 60 {
        return None;
    }
    if is_pm {
        if h == 0 || h > 12 {
            return None;
        }
        if h < 12 {
            h += 12;
        }
    } else if is_am {
        if h == 0 || h > 12 {
            return None;
        }
        if h == 12 {
            h = 0;
        }
    } else if let Some(pm) = hint_pm {
        if h >= 1 && h <= 12 {
            if pm && h < 12 {
                h += 12;
            } else if !pm && h == 12 {
                h = 0;
            }
        }
    }
    NaiveTime::from_hms_opt(h, m, 0)
}

/// Strip a trailing `@{...}` schedule tag from a note block's text.
/// Returns `(cleaned_text, Option<EventSchedule>)`.
pub fn strip_trailing_schedule(raw: &str) -> (String, Option<EventSchedule>) {
    let trimmed = raw.trim_end();
    if let Some(close) = trimmed.strip_suffix('}') {
        if let Some(open_idx) = close.rfind("@{") {
            let inner = &close[open_idx + 2..];
            if let Some(sched) = EventSchedule::parse(inner) {
                let text = close[..open_idx].trim_end().to_string();
                return (text, Some(sched));
            }
        }
    }
    (raw.to_string(), None)
}

/// Parse an `@event ...` line into `(Option<bool> checked, title, Option<EventSchedule>, trailing_text)`.
/// Accepts:
/// - `@event [2026-12-21 16:00-17:15] Launch Window`
/// - `@event [2026-12-21] Launch Window || bring slides`
/// - `@event [ ] [2026-12-21] Submit draft`
/// - `@event Launch Window @{2026-12-21 16:00-17:15}`
pub fn parse_event_line(rest: &str) -> (Option<bool>, String, Option<EventSchedule>, String) {
    let mut trimmed = rest.trim_start();
    let checked = if let Some(r) = trimmed
        .strip_prefix("[x] ")
        .or_else(|| trimmed.strip_prefix("[X] "))
    {
        trimmed = r.trim_start();
        Some(true)
    } else if let Some(r) = trimmed.strip_prefix("[ ] ") {
        trimmed = r.trim_start();
        Some(false)
    } else {
        None
    };
    let (main_part, trailing) = if let Some((before, after)) = trimmed.split_once(" || ") {
        (before, after.to_string())
    } else {
        (trimmed, String::new())
    };
    if let Some(after_br) = main_part.strip_prefix('[') {
        if let Some(end_br) = after_br.find(']') {
            let inside = &after_br[..end_br];
            if let Some(sched) = EventSchedule::parse(inside) {
                let title = clean_event_title(after_br[end_br + 1..].trim_start());
                return (checked, title, Some(sched), trailing);
            }
        }
    }
    // Forgiving fallback for unbracketed LLM event lines:
    // `@event 2026-12-21T09:35:00+00:00 "Team Sync" ...`
    // `@event 2026-12-21 09:35 Team Sync`
    // `@event 2026-12-21 Team Sync`
    if let Some((sched, title_rest)) = parse_leading_unbracketed_schedule(main_part) {
        return (checked, clean_event_title(title_rest), Some(sched), trailing);
    }
    let (title, sched) = strip_trailing_schedule(main_part);
    (checked, title, sched, trailing)
}

/// Split `YYYY-MM-DDTHH:MM...` (no spaces) into `(date, time_and_tz)`.
fn split_iso_datetime(s: &str) -> Option<(&str, &str)> {
    let b = s.as_bytes();
    if b.len() >= 16
        && b[4] == b'-'
        && b[7] == b'-'
        && (b[10] == b'T' || b[10] == b't')
        && !s.contains(char::is_whitespace)
    {
        Some((&s[..10], &s[11..]))
    } else {
        None
    }
}

/// Strip trailing ISO-8601 timezone (`Z`, `+00:00`, `-05:00`) and `:SS` seconds from a single time token.
fn strip_iso_tz_and_seconds(tp: &str) -> &str {
    let mut s = tp.trim();
    if let Some(stripped) = s.strip_suffix('Z').or_else(|| s.strip_suffix('z')) {
        s = stripped;
    } else {
        let sb = s.as_bytes();
        if sb.len() >= 6 {
            let tb = &sb[sb.len() - 6..];
            if (tb[0] == b'+' || tb[0] == b'-')
                && tb[1].is_ascii_digit()
                && tb[2].is_ascii_digit()
                && tb[3] == b':'
                && tb[4].is_ascii_digit()
                && tb[5].is_ascii_digit()
            {
                s = &s[..sb.len() - 6];
            }
        }
    }
    // Strip `.sss` fractional seconds if present
    if let Some(dot) = s.find('.') {
        s = &s[..dot];
    }
    // Strip `:SS` from `HH:MM:SS` (only when it's a single time, not a range `HH:MM-HH:MM`)
    let sb = s.as_bytes();
    if sb.len() == 8 && sb[2] == b':' && sb[5] == b':' && !s.contains('-') {
        s = &s[..5];
    }
    s
}

fn parse_leading_unbracketed_schedule(s: &str) -> Option<(EventSchedule, &str)> {
    let s = s.trim_start();
    let b = s.as_bytes();
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let first_end = s.find(char::is_whitespace).unwrap_or(s.len());
    let first_tok = &s[..first_end];
    let after_first = s[first_end..].trim_start();
    // Case 1: ISO-8601 token like `2026-12-21T09:35:00+00:00`
    if split_iso_datetime(first_tok).is_some() {
        let sched = EventSchedule::parse(first_tok)?;
        return Some((sched, after_first));
    }
    // Case 2: `YYYY-MM-DD HH:MM[-HH:MM] Title`
    if !after_first.is_empty() {
        let second_end = after_first.find(char::is_whitespace).unwrap_or(after_first.len());
        let second_tok = &after_first[..second_end];
        if second_tok.as_bytes().first().is_some_and(|c| c.is_ascii_digit())
            && (second_tok.contains(':') || second_tok.to_ascii_lowercase().ends_with("am") || second_tok.to_ascii_lowercase().ends_with("pm"))
        {
            let combined = format!("{first_tok} {second_tok}");
            if let Some(sched) = EventSchedule::parse(&combined) {
                return Some((sched, after_first[second_end..].trim_start()));
            }
        }
    }
    // Case 3: `YYYY-MM-DD[..YYYY-MM-DD] Title`
    let sched = EventSchedule::parse(first_tok)?;
    Some((sched, after_first))
}

fn clean_event_title(raw: &str) -> String {
    let s = raw.trim();
    if let Some(rest) = s.strip_prefix('"') {
        if let Some(close) = rest.find('"') {
            let quoted = rest[..close].trim();
            let after = rest[close + 1..].trim();
            if after.is_empty() {
                return quoted.to_string();
            }
            return format!("{quoted} {after}");
        }
    }
    s.to_string()
}

/// Format an `@event` line back to Markdown.
pub fn format_event_markdown(
    checked: Option<bool>,
    title: &str,
    schedule: Option<&EventSchedule>,
    trailing: &str,
) -> String {
    let chk = match checked {
        Some(true) => "[x] ",
        Some(false) => "[ ] ",
        None => "",
    };
    let base = match schedule {
        Some(s) => format!("@event {chk}[{}] {}", s.to_tag_string(), title),
        None => format!("@event {chk}{title}"),
    };
    if trailing.is_empty() {
        base
    } else {
        format!("{base} || {trailing}")
    }
}

/// Format a checklist line back to Markdown with optional `@{...}` schedule suffix.
pub fn format_checklist_markdown(
    pad: &str,
    checked: bool,
    text: &str,
    schedule: Option<&EventSchedule>,
) -> String {
    let box_str = if checked { "[x]" } else { "[ ]" };
    match schedule {
        Some(s) => format!("{pad}{box_str} {text} @{{{}}}", s.to_tag_string()),
        None => format!("{pad}{box_str} {text}"),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventSource {
    Standalone(i64),
    NoteBlock {
        meeting_id: i64,
        is_enhanced: bool,
        block_idx: usize,
    },
}

#[derive(Clone, Debug)]
pub struct HomeEventItem {
    pub source: EventSource,
    pub title: String,
    pub schedule: Option<EventSchedule>,
    pub checkable: bool,
    pub checked: bool,
    pub meeting_title: Option<String>,
    /// Folder name (preferred) or Space name where the source note lives.
    pub container_name: Option<String>,
    /// Stored `color` u32 from the owning Folder (preferred) or Space (resolved via `Theme::tag_color`).
    pub container_color: Option<u32>,
}

/// Scan all meetings (`raw_notes` and `enhanced_notes`) plus standalone SQLite events,
/// returning only scheduled events sorted chronologically.
///
/// Skips building and sorting unused `undated_todos` and uses `HashMap` lookups for
/// folders and spaces instead of per-meeting linear scans.
pub fn collect_scheduled_home_items(
    meetings: &[MeetingRecord],
    standalone: &[StandaloneEventRecord],
    spaces: &[SpaceRecord],
    folders: &[FolderRecord],
) -> Vec<HomeEventItem> {
    let mut scheduled = Vec::new();

    for ev in standalone {
        if ev.checkable {
            continue;
        }
        let Some(schedule) = EventSchedule::parse(&ev.schedule_tag) else {
            continue;
        };
        scheduled.push(HomeEventItem {
            source: EventSource::Standalone(ev.id),
            title: ev.title.clone(),
            schedule: Some(schedule),
            checkable: false,
            checked: ev.checked,
            meeting_title: None,
            container_name: Some("Reminders".to_string()),
            container_color: None,
        });
    }

    let folder_map: std::collections::HashMap<i64, (&str, u32)> = folders
        .iter()
        .map(|f| (f.id, (f.name.as_str(), f.color)))
        .collect();
    let space_map: std::collections::HashMap<i64, (&str, u32)> = spaces
        .iter()
        .map(|s| (s.id, (s.name.as_str(), s.color)))
        .collect();

    for m in meetings {
        let mut m_title: Option<String> = None;
        let mut container: Option<(Option<String>, Option<u32>)> = None;
        let mut seen_in_meeting: Option<std::collections::HashSet<(String, String)>> = None;

        for (is_enhanced, src) in [
            (false, m.raw_notes.as_str()),
            (true, m.enhanced_notes.as_str()),
        ] {
            if src.trim().is_empty() {
                continue;
            }
            for (block_idx, line) in src.lines().enumerate() {
                let trimmed = line.trim_start();
                let Some(rest) = trimmed
                    .strip_prefix("@event ")
                    .or_else(|| trimmed.strip_prefix("- @event "))
                else {
                    continue;
                };
                let (ev_checked, title, schedule, _trailing) = parse_event_line(rest);
                let clean_title = strip_markdown_bold(&title);
                if clean_title.trim().is_empty() {
                    continue;
                }
                let Some(sched) = schedule else {
                    continue;
                };
                let key = (clean_title.to_ascii_lowercase(), sched.to_tag_string());
                let seen = seen_in_meeting.get_or_insert_with(std::collections::HashSet::new);
                if !seen.insert(key) {
                    continue;
                }
                let resolved_title = m_title.get_or_insert_with(|| {
                    if m.title.trim().is_empty() {
                        "Untitled note".to_string()
                    } else {
                        m.title.clone()
                    }
                });
                let (container_name, container_color) = container.get_or_insert_with(|| {
                    if let Some(&(name, color)) =
                        m.folder_id.and_then(|fid| folder_map.get(&fid))
                    {
                        (Some(name.to_string()), Some(color))
                    } else if let Some(&(name, color)) = space_map.get(&m.space_id) {
                        (Some(name.to_string()), Some(color))
                    } else {
                        (None, None)
                    }
                });
                scheduled.push(HomeEventItem {
                    source: EventSource::NoteBlock {
                        meeting_id: m.id,
                        is_enhanced,
                        block_idx,
                    },
                    title: clean_title,
                    schedule: Some(sched),
                    checkable: ev_checked.is_some(),
                    checked: ev_checked.unwrap_or(false),
                    meeting_title: Some(resolved_title.clone()),
                    container_name: container_name.clone(),
                    container_color: *container_color,
                });
            }
        }
    }

    sort_scheduled_items(&mut scheduled);
    scheduled
}

fn sort_scheduled_items(scheduled: &mut [HomeEventItem]) {
    scheduled.sort_by(|a, b| {
        let ka = a
            .schedule
            .as_ref()
            .map(|s| s.sort_key())
            .unwrap_or((NaiveDate::MAX, u32::MAX));
        let kb = b
            .schedule
            .as_ref()
            .map(|s| s.sort_key())
            .unwrap_or((NaiveDate::MAX, u32::MAX));
        ka.cmp(&kb).then_with(|| a.title.cmp(&b.title))
    });
}

/// Scan all meetings (preferring `enhanced_notes` when non-empty, otherwise `raw_notes`)
/// plus standalone SQLite events, returning `(scheduled_events, undated_todos)`.
#[allow(dead_code)]
pub fn collect_home_items(
    meetings: &[MeetingRecord],
    standalone: &[StandaloneEventRecord],
    spaces: &[SpaceRecord],
    folders: &[FolderRecord],
) -> (Vec<HomeEventItem>, Vec<HomeEventItem>) {
    let mut scheduled = Vec::new();
    let mut undated_todos = Vec::new();

    for ev in standalone {
        let schedule = EventSchedule::parse(&ev.schedule_tag);
        let item = HomeEventItem {
            source: EventSource::Standalone(ev.id),
            title: ev.title.clone(),
            schedule: schedule.clone(),
            checkable: ev.checkable,
            checked: ev.checked,
            meeting_title: None,
            container_name: Some("Reminders".to_string()),
            container_color: None,
        };
        if ev.checkable {
            undated_todos.push(item);
        } else if schedule.is_some() {
            scheduled.push(item);
        }
    }

    let folder_map: std::collections::HashMap<i64, (&str, u32)> = folders
        .iter()
        .map(|f| (f.id, (f.name.as_str(), f.color)))
        .collect();
    let space_map: std::collections::HashMap<i64, (&str, u32)> = spaces
        .iter()
        .map(|s| (s.id, (s.name.as_str(), s.color)))
        .collect();

    for m in meetings {
        let m_title = if m.title.trim().is_empty() {
            "Untitled note".to_string()
        } else {
            m.title.clone()
        };
        let (container_name, container_color) =
            if let Some(&(name, color)) = m.folder_id.and_then(|fid| folder_map.get(&fid)) {
                (Some(name.to_string()), Some(color))
            } else if let Some(&(name, color)) = space_map.get(&m.space_id) {
                (Some(name.to_string()), Some(color))
            } else {
                (None, None)
            };

        // Scan both `raw_notes` and `enhanced_notes`, deduplicating per meeting by
        // `(lowercase_title, schedule_tag)` so user-created rough-note events always appear
        // even when enhanced notes also exist, without creating duplicates.
        let mut seen_in_meeting: std::collections::HashSet<(String, String)> =
            std::collections::HashSet::new();

        for (is_enhanced, src) in [
            (false, m.raw_notes.as_str()),
            (true, m.enhanced_notes.as_str()),
        ] {
            if src.trim().is_empty() {
                continue;
            }
            for (block_idx, line) in src.lines().enumerate() {
                let trimmed = line.trim_start();
                if let Some(rest) = trimmed
                    .strip_prefix("@event ")
                    .or_else(|| trimmed.strip_prefix("- @event "))
                {
                    let (ev_checked, title, schedule, _trailing) = parse_event_line(rest);
                    let clean_title = strip_markdown_bold(&title);
                    if clean_title.trim().is_empty() {
                        continue;
                    }
                    if let Some(sched) = schedule {
                        let key = (clean_title.to_ascii_lowercase(), sched.to_tag_string());
                        if !seen_in_meeting.insert(key) {
                            continue;
                        }
                        scheduled.push(HomeEventItem {
                            source: EventSource::NoteBlock {
                                meeting_id: m.id,
                                is_enhanced,
                                block_idx,
                            },
                            title: clean_title,
                            schedule: Some(sched),
                            checkable: ev_checked.is_some(),
                            checked: ev_checked.unwrap_or(false),
                            meeting_title: Some(m_title.clone()),
                            container_name: container_name.clone(),
                            container_color,
                        });
                    }
                } else if let Some((checked, rest)) = parse_checklist_prefix(trimmed) {
                    let (text, schedule) = strip_trailing_schedule(rest);
                    let clean_title = strip_markdown_bold(&text);
                    if clean_title.trim().is_empty() {
                        continue;
                    }
                    let tag_key = schedule
                        .as_ref()
                        .map(|s| s.to_tag_string())
                        .unwrap_or_default();
                    let key = (clean_title.to_ascii_lowercase(), tag_key);
                    if !seen_in_meeting.insert(key) {
                        continue;
                    }
                    let item = HomeEventItem {
                        source: EventSource::NoteBlock {
                            meeting_id: m.id,
                            is_enhanced,
                            block_idx,
                        },
                        title: clean_title,
                        schedule: schedule.clone(),
                        checkable: true,
                        checked,
                        meeting_title: Some(m_title.clone()),
                        container_name: container_name.clone(),
                        container_color,
                    };
                    // All checklists (both dated and undated) live in the To-dos column.
                    undated_todos.push(item);
                }
            }
        }
    }

    scheduled.sort_by(|a, b| {
        let ka = a
            .schedule
            .as_ref()
            .map(|s| s.sort_key())
            .unwrap_or((NaiveDate::MAX, u32::MAX));
        let kb = b
            .schedule
            .as_ref()
            .map(|s| s.sort_key())
            .unwrap_or((NaiveDate::MAX, u32::MAX));
        ka.cmp(&kb).then_with(|| a.title.cmp(&b.title))
    });

    // Sort todos: unchecked first, then dated (chronological), then undated.
    undated_todos.sort_by(|a, b| {
        a.checked
            .cmp(&b.checked)
            .then_with(|| {
                let ka = a
                    .schedule
                    .as_ref()
                    .map(|s| s.sort_key())
                    .unwrap_or((NaiveDate::MAX, u32::MAX));
                let kb = b
                    .schedule
                    .as_ref()
                    .map(|s| s.sort_key())
                    .unwrap_or((NaiveDate::MAX, u32::MAX));
                ka.cmp(&kb)
            })
            .then_with(|| a.title.cmp(&b.title))
    });

    (scheduled, undated_todos)
}

fn parse_checklist_prefix(trimmed: &str) -> Option<(bool, &str)> {
    if let Some(r) = trimmed
        .strip_prefix("- [x] ")
        .or_else(|| trimmed.strip_prefix("- [X] "))
        .or_else(|| trimmed.strip_prefix("[x] "))
        .or_else(|| trimmed.strip_prefix("[X] "))
    {
        Some((true, r))
    } else if let Some(r) = trimmed
        .strip_prefix("- [ ] ")
        .or_else(|| trimmed.strip_prefix("[ ] "))
    {
        Some((false, r))
    } else {
        None
    }
}

fn strip_markdown_bold(s: &str) -> String {
    s.replace("**", "").trim().to_string()
}

/// Update a single line in raw/enhanced note Markdown (toggle checkbox, update title/schedule, or convert).
pub fn update_note_markdown_block(
    src: &str,
    block_idx: usize,
    new_title: Option<&str>,
    new_schedule: Option<Option<&EventSchedule>>,
    new_checked: Option<Option<bool>>,
) -> String {
    let mut lines: Vec<String> = src.lines().map(ToString::to_string).collect();
    if let Some(line) = lines.get_mut(block_idx) {
        let leading_spaces = line.bytes().take_while(|&b| b == b' ').count();
        let pad = &line[..leading_spaces];
        let trimmed = &line[leading_spaces..];

        if let Some(rest) = trimmed
            .strip_prefix("@event ")
            .or_else(|| trimmed.strip_prefix("- @event "))
        {
            let (old_checked, old_title, old_sched, old_trailing) = parse_event_line(rest);
            let title = new_title.unwrap_or(&old_title);
            let checked = new_checked.unwrap_or(old_checked);
            let sched_owned = match new_schedule {
                Some(Some(s)) => Some(s.clone()),
                Some(None) => None,
                None => old_sched,
            };
            *line = format!(
                "{pad}{}",
                format_event_markdown(checked, title, sched_owned.as_ref(), &old_trailing)
            );
        } else if let Some((old_checked, rest)) = parse_checklist_prefix(trimmed) {
            let (old_title, old_sched) = strip_trailing_schedule(rest);
            let title = new_title.unwrap_or(&old_title);
            let checked = new_checked.flatten().unwrap_or(old_checked);
            let sched_owned = match new_schedule {
                Some(Some(s)) => Some(s.clone()),
                Some(None) => None,
                None => old_sched,
            };
            *line = format_checklist_markdown(pad, checked, title, sched_owned.as_ref());
        }
    }
    lines.join("\n")
}

/// Conservative post-processor for AI-enhanced notes:
/// If a checklist line (`- [ ] ...`) mentions a clear resolved date like `Dec 24`, `December 24, 2026`,
/// or `2026-12-24` (optionally followed by a time like `at 4:00 PM` or `4:00-5:15 PM`) and does not
/// already have a `@{...}` schedule tag, append `@{YYYY-MM-DD ...}` so it automatically shows up
/// as an interactive event chip and on the Home "Coming up" card.
pub fn annotate_enhanced_markdown_dates(md: &str, ref_date: NaiveDate) -> String {
    md.lines()
        .map(|line| {
            let leading_spaces = line.bytes().take_while(|&b| b == b' ').count();
            let indent = &line[..leading_spaces];
            let trimmed = &line[leading_spaces..];
            // Canonicalize `@event` (and bulleted `- @event` / `- [ ] @event`) lines so malformed
            // ISO-8601 or unbracketed LLM dates render as proper Komma event chips.
            let event_rest: Option<(Option<bool>, &str)> = if let Some(rest) = trimmed.strip_prefix("@event ") {
                Some((None, rest))
            } else if let Some(rest) = trimmed.strip_prefix("- @event ") {
                Some((None, rest))
            } else if let Some(rest) = trimmed.strip_prefix("- [ ] @event ") {
                Some((Some(false), rest))
            } else if let Some(rest) = trimmed
                .strip_prefix("- [x] @event ")
                .or_else(|| trimmed.strip_prefix("- [X] @event "))
            {
                Some((Some(true), rest))
            } else {
                None
            };
            if let Some((forced_checked, rest)) = event_rest {
                let (parsed_checked, title, sched, trailing) = parse_event_line(rest);
                if sched.is_some() {
                    let chk = forced_checked.or(parsed_checked);
                    return format!(
                        "{indent}{}",
                        format_event_markdown(chk, &title, sched.as_ref(), &trailing)
                    );
                }
                return line.to_string();
            }
            // Already tagged? Leave untouched.
            if trimmed.contains("@{") {
                return line.to_string();
            }
            if let Some((_checked, rest)) = parse_checklist_prefix(trimmed) {
                if let Some(sched) = infer_schedule_from_prose(rest, ref_date) {
                    return format!("{} @{{{}}}", line.trim_end(), sched.to_tag_string());
                }
            }
            line.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn month_from_name(s: &str) -> Option<u32> {
    match s.trim_end_matches('.').to_ascii_lowercase().as_str() {
        "jan" | "january" => Some(1),
        "feb" | "february" => Some(2),
        "mar" | "march" => Some(3),
        "apr" | "april" => Some(4),
        "may" => Some(5),
        "jun" | "june" => Some(6),
        "jul" | "july" => Some(7),
        "aug" | "august" => Some(8),
        "sep" | "sept" | "september" => Some(9),
        "oct" | "october" => Some(10),
        "nov" | "november" => Some(11),
        "dec" | "december" => Some(12),
        _ => None,
    }
}

fn infer_schedule_from_prose(text: &str, ref_date: NaiveDate) -> Option<EventSchedule> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut found_date: Option<NaiveDate> = None;

    for i in 0..tokens.len() {
        let tok = tokens[i].trim_matches(|c: char| !c.is_alphanumeric() && c != '-');
        // ISO date: YYYY-MM-DD
        if tok.len() == 10 {
            if let Ok(d) = NaiveDate::parse_from_str(tok, "%Y-%m-%d") {
                found_date = Some(d);
                break;
            }
        }
        // Month Name + Day (+ optional Year): e.g. "Dec 24" or "December 24, 2026"
        if let Some(month) = month_from_name(tok) {
            if let Some(next) = tokens.get(i + 1) {
                let day_clean = next
                    .trim_matches(|c: char| !c.is_ascii_digit())
                    .trim_end_matches("st")
                    .trim_end_matches("nd")
                    .trim_end_matches("rd")
                    .trim_end_matches("th");
                if let Ok(day) = day_clean.parse::<u32>() {
                    if (1..=31).contains(&day) {
                        let year = tokens
                            .get(i + 2)
                            .and_then(|y| {
                                let yc = y.trim_matches(|c: char| !c.is_ascii_digit());
                                if yc.len() == 4 {
                                    yc.parse::<i32>().ok()
                                } else {
                                    None
                                }
                            })
                            .unwrap_or_else(|| {
                                // If month is earlier in the year by >60 days, assume next year.
                                let candidate = NaiveDate::from_ymd_opt(ref_date.year(), month, day);
                                if let Some(c) = candidate {
                                    if c + chrono::Duration::days(60) < ref_date {
                                        ref_date.year() + 1
                                    } else {
                                        ref_date.year()
                                    }
                                } else {
                                    ref_date.year()
                                }
                            });
                        if let Some(d) = NaiveDate::from_ymd_opt(year, month, day) {
                            found_date = Some(d);
                            break;
                        }
                    }
                }
            }
        }
    }

    let start_date = found_date?;
    // Look for an explicit time like `4:00 PM`, `14:00`, `4:00-5:15 PM`
    let (start_time, end_time) = find_time_in_prose(&tokens);
    Some(EventSchedule {
        start_date,
        start_time,
        end_date: None,
        end_time,
    })
}

fn find_time_in_prose(tokens: &[&str]) -> (Option<NaiveTime>, Option<NaiveTime>) {
    for i in 0..tokens.len() {
        let raw = tokens[i].trim_matches(|c: char| matches!(c, ',' | '.' | ')' | '(' | ';'));
        if raw.contains(':') {
            // Check `4:00-5:15pm` or `4:00–5:15` + optional next token `PM`
            if let Some(sep) = raw.find('–').or_else(|| raw.find('-')) {
                let left = &raw[..sep];
                let right_base = &raw[sep + raw[sep..].chars().next().unwrap().len_utf8()..];
                let next_meridiem = tokens
                    .get(i + 1)
                    .map(|t| t.trim_matches(|c: char| !c.is_alphabetic()).to_ascii_lowercase())
                    .filter(|m| m == "am" || m == "pm");
                let right_full = if let Some(ref m) = next_meridiem {
                    format!("{right_base}{m}")
                } else {
                    right_base.to_string()
                };
                let et = parse_flexible_time(&right_full, None);
                let hint_pm = if right_full.to_ascii_lowercase().ends_with("pm") {
                    Some(true)
                } else if right_full.to_ascii_lowercase().ends_with("am") {
                    Some(false)
                } else {
                    None
                };
                let st = parse_flexible_time(left, hint_pm);
                if st.is_some() {
                    return (st, et);
                }
            }
            // Single time `4:00` + optional next token `PM`
            let next_meridiem = tokens
                .get(i + 1)
                .map(|t| t.trim_matches(|c: char| !c.is_alphabetic()).to_ascii_lowercase())
                .filter(|m| m == "am" || m == "pm");
            let full = if let Some(ref m) = next_meridiem {
                format!("{raw}{m}")
            } else {
                raw.to_string()
            };
            if let Some(st) = parse_flexible_time(&full, None) {
                return (Some(st), None);
            }
        }
    }
    (None, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_space(id: i64, name: &str, color: u32) -> SpaceRecord {
        SpaceRecord {
            id,
            name: name.to_string(),
            icon: "folder".to_string(),
            color,
            description: String::new(),
            default_template: String::new(),
        }
    }

    fn sample_folder(id: i64, space_id: i64, name: &str, color: u32) -> FolderRecord {
        FolderRecord {
            id,
            space_id,
            name: name.to_string(),
            icon: "briefcase".to_string(),
            color,
            description: String::new(),
            default_template: String::new(),
        }
    }

    fn sample_meeting(
        id: i64,
        space_id: i64,
        folder_id: Option<i64>,
        title: &str,
        raw_notes: &str,
        enhanced_notes: &str,
    ) -> MeetingRecord {
        MeetingRecord {
            id,
            space_id,
            folder_id,
            title: title.to_string(),
            created_at: 1_766_500_000,
            participants: String::new(),
            participant_count: 1,
            raw_notes: raw_notes.to_string(),
            enhanced_notes: enhanced_notes.to_string(),
            template_id: String::new(),
            restricted_speaker_ids: Vec::new(),
            expected_speakers: None,
            speaker_names: Vec::new(),
            first_transcript_text: String::new(),
        }
    }

    fn assert_items_equal(a: &[HomeEventItem], b: &[HomeEventItem]) {
        assert_eq!(a.len(), b.len(), "scheduled event count mismatch");
        for (x, y) in a.iter().zip(b.iter()) {
            assert_eq!(x.source, y.source);
            assert_eq!(x.title, y.title);
            assert_eq!(x.schedule, y.schedule);
            assert_eq!(x.checkable, y.checkable);
            assert_eq!(x.checked, y.checked);
            assert_eq!(x.meeting_title, y.meeting_title);
            assert_eq!(x.container_name, y.container_name);
            assert_eq!(x.container_color, y.container_color);
        }
    }

    #[test]
    fn collect_scheduled_home_items_matches_collect_home_items() {
        let spaces = vec![
            sample_space(1, "Work", 2),
            sample_space(2, "Personal", 4),
        ];
        let folders = vec![sample_folder(10, 1, "Q4 Planning", 6)];
        let meetings = vec![
            sample_meeting(
                100,
                1,
                Some(10),
                "Roadmap Sync",
                "@event [2026-12-24 10:00-11:00] **Launch Review**\n- [ ] Follow up with design @{2026-12-25}\n- [x] Undated checklist item",
                "- @event [2026-12-24 10:00-11:00] Launch Review\n@event [x] [2026-12-23 09:00] Kickoff",
            ),
            sample_meeting(
                101,
                2,
                None,
                "   ",
                "@event [2026-12-24] Holiday Prep\n@event Missing schedule",
                "- [ ] Buy groceries",
            ),
            sample_meeting(
                102,
                1,
                Some(999), // missing folder falls back to space
                "Fallback Space Note",
                "@event [2026-12-26 14:30] Demo Day",
                "",
            ),
        ];
        let standalone = vec![
            StandaloneEventRecord {
                id: 1,
                title: "Dentist".to_string(),
                schedule_tag: "2026-12-24 08:30".to_string(),
                checkable: false,
                checked: false,
                created_at: 1_766_500_000,
            },
            StandaloneEventRecord {
                id: 2,
                title: "Checkable reminder".to_string(),
                schedule_tag: "2026-12-24 09:00".to_string(),
                checkable: true,
                checked: false,
                created_at: 1_766_500_000,
            },
            StandaloneEventRecord {
                id: 3,
                title: "Unscheduled standalone".to_string(),
                schedule_tag: String::new(),
                checkable: false,
                checked: false,
                created_at: 1_766_500_000,
            },
        ];

        let (expected_scheduled, expected_todos) =
            collect_home_items(&meetings, &standalone, &spaces, &folders);
        let actual_scheduled =
            collect_scheduled_home_items(&meetings, &standalone, &spaces, &folders);

        assert!(
            !expected_todos.is_empty(),
            "test fixture should include undated/checklist todos"
        );
        assert_items_equal(&actual_scheduled, &expected_scheduled);
        assert_eq!(actual_scheduled.len(), 5);
        assert_eq!(actual_scheduled[0].title, "Kickoff");
        assert_eq!(
            actual_scheduled[0].container_name.as_deref(),
            Some("Q4 Planning")
        );
        assert_eq!(actual_scheduled[1].title, "Dentist");
        assert_eq!(
            actual_scheduled[1].container_name.as_deref(),
            Some("Reminders")
        );
        assert_eq!(actual_scheduled[2].title, "Launch Review");
        assert_eq!(actual_scheduled[3].title, "Holiday Prep");
        assert_eq!(
            actual_scheduled[3].meeting_title.as_deref(),
            Some("Untitled note")
        );
        assert_eq!(actual_scheduled[4].title, "Demo Day");
        assert_eq!(actual_scheduled[4].container_name.as_deref(), Some("Work"));
    }

    #[test]
    fn collect_scheduled_home_items_skips_checklist_only_meetings() {
        let spaces = vec![sample_space(1, "Work", 1)];
        let folders = Vec::new();
        let meetings = vec![sample_meeting(
            1,
            1,
            None,
            "Checklist Note",
            "- [ ] Task A @{2026-12-24}\n- [x] Task B\n[ ] Task C @{2026-12-25 10:00}",
            "- [ ] Enhanced task @{2026-12-26}",
        )];
        let scheduled = collect_scheduled_home_items(&meetings, &[], &spaces, &folders);
        assert!(scheduled.is_empty());
    }

    #[test]
    fn collect_scheduled_home_items_reflects_edits_to_note_event_folder_and_space() {
        let mut spaces = vec![sample_space(1, "Work", 1)];
        let mut folders = vec![sample_folder(10, 1, "Initial Folder", 2)];
        let mut meetings = vec![
            sample_meeting(1, 1, Some(10), "Note A", "@event [2026-12-24] Original", ""),
            sample_meeting(2, 1, None, "Note B", "@event [2026-12-25] Space Event", ""),
        ];
        let mut standalone = vec![StandaloneEventRecord {
            id: 1,
            title: "Standup".to_string(),
            schedule_tag: "2026-12-24 09:00".to_string(),
            checkable: false,
            checked: false,
            created_at: 1_766_500_000,
        }];

        meetings[0].raw_notes = "@event [2026-12-24] Updated Note Event".to_string();
        standalone[0].title = "Updated Standup".to_string();
        folders[0].name = "Renamed Folder".to_string();
        folders[0].color = 5;
        spaces[0].name = "Renamed Space".to_string();
        spaces[0].color = 7;

        let scheduled = collect_scheduled_home_items(&meetings, &standalone, &spaces, &folders);
        assert_eq!(scheduled.len(), 3);
        assert_eq!(scheduled[0].title, "Updated Standup");
        assert_eq!(scheduled[1].title, "Updated Note Event");
        assert_eq!(
            scheduled[1].container_name.as_deref(),
            Some("Renamed Folder")
        );
        assert_eq!(scheduled[1].container_color, Some(5));
        assert_eq!(scheduled[2].title, "Space Event");
        assert_eq!(
            scheduled[2].container_name.as_deref(),
            Some("Renamed Space")
        );
        assert_eq!(scheduled[2].container_color, Some(7));
    }

    #[test]
    fn strip_iso_tz_and_seconds_handles_multibyte_utf8_and_ascii_offsets() {
        // Multi-byte UTF-8 characters spanning index `s.len() - 6` must not panic.
        assert_eq!(strip_iso_tz_and_seconds("12:00\u{2013}13:00"), "12:00\u{2013}13:00");
        assert_eq!(strip_iso_tz_and_seconds("12:00\u{2014}13:00"), "12:00\u{2014}13:00");
        assert_eq!(strip_iso_tz_and_seconds("12:00\u{301c}13:00"), "12:00\u{301c}13:00");
        assert_eq!(strip_iso_tz_and_seconds("12:00\u{1f389}abc"), "12:00\u{1f389}abc");
        assert_eq!(strip_iso_tz_and_seconds("12:00\u{65e5}\u{672c}\u{8a9e}"), "12:00\u{65e5}\u{672c}\u{8a9e}");

        // Existing ASCII ISO-8601 timezone offsets, fractional seconds, and `:SS` stripping keep identical behavior.
        assert_eq!(strip_iso_tz_and_seconds("09:35:00Z"), "09:35");
        assert_eq!(strip_iso_tz_and_seconds("09:35z"), "09:35");
        assert_eq!(strip_iso_tz_and_seconds("09:35:00+00:00"), "09:35");
        assert_eq!(strip_iso_tz_and_seconds("09:35:45.123-05:00"), "09:35");
        assert_eq!(strip_iso_tz_and_seconds("09:35:00"), "09:35");
    }

    #[test]
    fn schedule_parsers_do_not_panic_on_multibyte_utf8_time_ranges() {
        let ref_date = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let t12 = NaiveTime::from_hms_opt(12, 0, 0);
        let t13 = NaiveTime::from_hms_opt(13, 0, 0);

        // En-dash range parses cleanly as 12:00 to 13:00.
        let en_dash = EventSchedule::parse("2026-12-21 12:00\u{2013}13:00")
            .expect("en-dash range should parse");
        assert_eq!(en_dash.start_date, ref_date);
        assert_eq!(en_dash.start_time, t12);
        assert_eq!(en_dash.end_time, t13);

        // Em-dash range parses cleanly as 12:00 to 13:00.
        let em_dash = EventSchedule::parse("2026-12-21 12:00\u{2014}13:00")
            .expect("em-dash range should parse");
        assert_eq!(em_dash.start_date, ref_date);
        assert_eq!(em_dash.start_time, t12);
        assert_eq!(em_dash.end_time, t13);

        // Wave-dash and arbitrary multi-byte suffixes do not panic; time safely degrades to None.
        let wave_dash = EventSchedule::parse("2026-12-21 12:00\u{301c}13:00")
            .expect("date part should still parse");
        assert_eq!(wave_dash.start_date, ref_date);
        assert_eq!(wave_dash.start_time, None);
        assert_eq!(wave_dash.end_time, None);

        let suffix = EventSchedule::parse("2026-12-21 12:00\u{1f389}abc")
            .expect("date part should still parse");
        assert_eq!(suffix.start_date, ref_date);
        assert_eq!(suffix.start_time, None);

        // `parse_event_line` handles en-dash, em-dash, and wave-dash without panicking.
        let (_, title, sched, _) = parse_event_line("[2026-12-21 12:00\u{2013}13:00] Sync");
        assert_eq!(title, "Sync");
        assert_eq!(sched, Some(en_dash.clone()));

        let (_, title_em, sched_em, _) = parse_event_line("[2026-12-21 12:00\u{2014}13:00] Review");
        assert_eq!(title_em, "Review");
        assert_eq!(sched_em, Some(em_dash));

        let (_, title_wave, sched_wave, _) =
            parse_event_line("[2026-12-21 12:00\u{301c}13:00] Sync");
        assert_eq!(title_wave, "Sync");
        assert_eq!(sched_wave, Some(wave_dash));

        // `strip_trailing_schedule` handles en-dash and wave-dash without panicking.
        let (clean, trailing_sched) =
            strip_trailing_schedule("Prepare slides @{2026-12-21 12:00\u{2013}13:00}");
        assert_eq!(clean, "Prepare slides");
        assert_eq!(trailing_sched, Some(en_dash));

        // `annotate_enhanced_markdown_dates` canonicalizes without panicking.
        let annotated_wave = annotate_enhanced_markdown_dates(
            "@event [2026-12-21 12:00\u{301c}13:00] Sync",
            ref_date,
        );
        assert_eq!(annotated_wave, "@event [2026-12-21] Sync");

        let annotated_en = annotate_enhanced_markdown_dates(
            "@event [2026-12-21 12:00\u{2013}13:00] Sync",
            ref_date,
        );
        assert_eq!(annotated_en, "@event [2026-12-21 12:00-13:00] Sync");

        // `collect_scheduled_home_items` handles stored notes and standalone events with multi-byte UTF-8.
        let spaces = vec![sample_space(1, "Work", 1)];
        let meetings = vec![sample_meeting(
            1,
            1,
            None,
            "Unicode Note",
            "@event [2026-12-21 12:00\u{2013}13:00] En-dash Sync\n@event [2026-12-21 12:00\u{2014}13:00] Em-dash Review",
            "@event [2026-12-21 12:00\u{301c}13:00] Wave-dash Check\n@event [2026-12-21 12:00\u{1f389}abc] Emoji Suffix",
        )];
        let standalone = vec![StandaloneEventRecord {
            id: 1,
            title: "Standalone En-dash".to_string(),
            schedule_tag: "2026-12-21 12:00\u{2013}13:00".to_string(),
            checkable: false,
            checked: false,
            created_at: 1_766_500_000,
        }];

        let scheduled = collect_scheduled_home_items(&meetings, &standalone, &spaces, &[]);
        assert_eq!(scheduled.len(), 5);
        assert!(scheduled.iter().any(|item| item.title == "En-dash Sync"
            && item.schedule.as_ref().and_then(|s| s.start_time) == t12
            && item.schedule.as_ref().and_then(|s| s.end_time) == t13));
        assert!(scheduled.iter().any(|item| item.title == "Em-dash Review"
            && item.schedule.as_ref().and_then(|s| s.start_time) == t12
            && item.schedule.as_ref().and_then(|s| s.end_time) == t13));
        assert!(scheduled
            .iter()
            .any(|item| item.title == "Wave-dash Check" && item.schedule.as_ref().and_then(|s| s.start_time).is_none()));
        assert!(scheduled
            .iter()
            .any(|item| item.title == "Emoji Suffix" && item.schedule.as_ref().and_then(|s| s.start_time).is_none()));
        assert!(scheduled.iter().any(|item| item.title == "Standalone En-dash"
            && item.schedule.as_ref().and_then(|s| s.start_time) == t12
            && item.schedule.as_ref().and_then(|s| s.end_time) == t13));
    }
}
