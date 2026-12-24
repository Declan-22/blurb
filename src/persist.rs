//! Local SQLite persistence for komma (`komma.db` under platform data dir).
//! Owns spaces, folders, meetings, transcript segments, open tabs, and settings.

use std::path::PathBuf;
use chrono::{Duration, Local};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeakerChannel {
    /// Desktop / system loopback audio (rendered on the left).
    Desktop,
    /// User microphone audio (rendered on the right, accent-tinted).
    Mic,
}

impl SpeakerChannel {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Desktop => "desktop",
            Self::Mic => "mic",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Mic => "Me",
            Self::Desktop => "Unknown speaker",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "mic" => Self::Mic,
            _ => Self::Desktop,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SpaceRecord {
    pub id: i64,
    pub name: String,
    pub icon: String,
    pub color: u32,
    pub description: String,
    pub default_template: String,
}

#[derive(Clone, Debug)]
pub struct FolderRecord {
    pub id: i64,
    pub space_id: i64,
    pub name: String,
    pub icon: String,
    pub color: u32,
    pub description: String,
    pub default_template: String,
}

#[derive(Clone, Debug)]
pub struct MeetingRecord {
    pub id: i64,
    pub space_id: i64,
    pub folder_id: Option<i64>,
    pub title: String,
    /// Unix timestamp (seconds).
    pub created_at: i64,
    pub participants: String,
    pub participant_count: i64,
    pub raw_notes: String,
    pub enhanced_notes: String,
    /// Explicit per-note template ID, or empty string `""` to inherit from folder/space/Enhanced.
    pub template_id: String,
    /// Optional closed-set speaker restriction for diarization (empty = Any speaker / auto-detect).
    pub restricted_speaker_ids: Vec<i64>,
    /// Deduplicated recognized speaker names from this meeting's transcript, in order of appearance.
    pub speaker_names: Vec<String>,
    /// First non-empty transcript bubble text for snippet fallback.
    pub first_transcript_text: String,
}

#[derive(Clone, Debug)]
pub struct SpeakerProfileRecord {
    pub id: i64,
    pub name: String,
    pub icon: String,
    pub color_idx: u32,
    /// Multi-centroid L2-normalized speaker embeddings (typically 256-d each) for robust matching.
    pub embeddings: Vec<Vec<f32>>,
    pub sample_count: i64,
    pub created_at: i64,
}

#[derive(Clone, Debug)]
pub struct TranscriptSegment {
    pub id: i64,
    pub meeting_id: i64,
    pub channel: SpeakerChannel,
    pub speaker_id: Option<i64>,
    pub speaker_label: String,
    pub speaker_color: Option<u32>,
    pub start_ms: i64,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct StandaloneEventRecord {
    pub id: i64,
    pub title: String,
    /// Canonical `EventSchedule::to_tag_string()` (or empty string if undated todo).
    pub schedule_tag: String,
    pub checkable: bool,
    pub checked: bool,
    pub created_at: i64,
}

#[derive(Clone, Debug)]
pub struct DictionaryEntry {
    pub id: i64,
    /// Canonical spelling (e.g. `Komma`, `Supabase`, `GPUI`).
    pub term: String,
    /// Optional 2-5 word context hint for the LLM (e.g. `local note app`).
    pub hint: String,
    /// Optional comma-separated "sounds like" ASR mishearings (e.g. `comma, coma`).
    pub aliases: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TabTarget {
    Home,
    Models,
    Speakers,
    Space(i64),
    Folder(i64),
    Meeting(i64),
}

impl TabTarget {
    pub fn encode(&self) -> (String, i64) {
        match *self {
            Self::Home => ("home".into(), 0),
            Self::Models => ("models".into(), 0),
            Self::Speakers => ("speakers".into(), 0),
            Self::Space(id) => ("space".into(), id),
            Self::Folder(id) => ("folder".into(), id),
            Self::Meeting(id) => ("meeting".into(), id),
        }
    }

    pub fn decode(kind: &str, ref_id: i64) -> Self {
        match kind {
            "home" => Self::Home,
            "models" => Self::Models,
            "speakers" => Self::Speakers,
            "space" => Self::Space(ref_id),
            "folder" => Self::Folder(ref_id),
            _ => Self::Meeting(ref_id),
        }
    }
}

#[derive(Clone, Debug)]
pub struct TabRecord {
    pub target: TabTarget,
    pub pinned: bool,
}

pub struct Store {
    conn: rusqlite::Connection,
}

impl Store {
    pub fn open_default() -> Self {
        let dir = dirs::data_dir()
            .map(|d| {
                let new_dir = d.join("komma");
                let old_dir = d.join("blurb");
                if !new_dir.exists() && old_dir.exists() {
                    let _ = std::fs::rename(&old_dir, &new_dir);
                }
                new_dir
            })
            .unwrap_or_else(|| PathBuf::from("."));
        let _ = std::fs::create_dir_all(&dir);
        let db_path = dir.join("komma.db");
        let old_db = dir.join("blurb.db");
        if !db_path.exists() && old_db.exists() {
            let _ = std::fs::rename(&old_db, &db_path);
        }
        let conn = rusqlite::Connection::open(&db_path).expect("open komma db");
        Self::from_connection(conn)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Self {
        let conn = rusqlite::Connection::open_in_memory().expect("open in-memory komma db");
        Self::from_connection(conn)
    }

    fn from_connection(conn: rusqlite::Connection) -> Self {
        // Enable incremental auto-vacuum so deleted rows actually shrink `komma.db` on disk.
        // For existing databases created with auto_vacuum = 0 (NONE), a one-time VACUUM is
        // required by SQLite for the new auto_vacuum mode to take effect.
        let cur_av: i64 = conn
            .query_row("PRAGMA auto_vacuum;", [], |r| r.get(0))
            .unwrap_or(0);
        if cur_av != 2 {
            let _ = conn.execute_batch("PRAGMA auto_vacuum = INCREMENTAL; VACUUM;");
        }
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA incremental_vacuum;
             CREATE TABLE IF NOT EXISTS settings (
                 key   TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS spaces (
                 id               INTEGER PRIMARY KEY AUTOINCREMENT,
                 name             TEXT NOT NULL,
                 icon             TEXT NOT NULL DEFAULT 'lock',
                 color            INTEGER NOT NULL DEFAULT 0,
                 description      TEXT NOT NULL DEFAULT '',
                 default_template TEXT NOT NULL DEFAULT 'enhanced'
             );
             CREATE TABLE IF NOT EXISTS folders (
                 id               INTEGER PRIMARY KEY AUTOINCREMENT,
                 space_id         INTEGER NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
                 name             TEXT NOT NULL,
                 icon             TEXT NOT NULL DEFAULT 'folder',
                 color            INTEGER NOT NULL DEFAULT 0,
                 description      TEXT NOT NULL DEFAULT '',
                 default_template TEXT NOT NULL DEFAULT 'enhanced'
             );
             CREATE TABLE IF NOT EXISTS meetings (
                 id                INTEGER PRIMARY KEY AUTOINCREMENT,
                 space_id          INTEGER NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
                 folder_id         INTEGER REFERENCES folders(id) ON DELETE SET NULL,
                 title             TEXT NOT NULL,
                 created_at        INTEGER NOT NULL,
                 participants      TEXT NOT NULL DEFAULT 'Me',
                 participant_count INTEGER NOT NULL DEFAULT 1,
                 raw_notes         TEXT NOT NULL DEFAULT '',
                 enhanced_notes    TEXT NOT NULL DEFAULT '',
                 template_id       TEXT NOT NULL DEFAULT '',
                 restricted_speakers TEXT NOT NULL DEFAULT ''
             );
             CREATE TABLE IF NOT EXISTS speaker_profiles (
                 id           INTEGER PRIMARY KEY AUTOINCREMENT,
                 name         TEXT NOT NULL,
                 icon         TEXT NOT NULL DEFAULT '',
                 color_idx    INTEGER NOT NULL DEFAULT 0,
                 embeddings   BLOB NOT NULL DEFAULT X'',
                 sample_count INTEGER NOT NULL DEFAULT 0,
                 created_at   INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS transcript_segments (
                 id            INTEGER PRIMARY KEY AUTOINCREMENT,
                 meeting_id    INTEGER NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
                 channel       TEXT NOT NULL,
                 speaker_id    INTEGER REFERENCES speaker_profiles(id) ON DELETE SET NULL,
                 speaker_label TEXT NOT NULL DEFAULT '',
                 speaker_color INTEGER,
                 start_ms      INTEGER NOT NULL DEFAULT 0,
                 text          TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS tabs (
                 position INTEGER PRIMARY KEY,
                 kind     TEXT NOT NULL,
                 ref_id   INTEGER NOT NULL DEFAULT 0,
                 pinned   INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS standalone_events (
                 id           INTEGER PRIMARY KEY AUTOINCREMENT,
                 title        TEXT NOT NULL,
                 schedule_tag TEXT NOT NULL DEFAULT '',
                 checkable    INTEGER NOT NULL DEFAULT 0,
                 checked      INTEGER NOT NULL DEFAULT 0,
                 created_at   INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS dictionary_entries (
                 id      INTEGER PRIMARY KEY AUTOINCREMENT,
                 term    TEXT NOT NULL,
                 hint    TEXT NOT NULL DEFAULT '',
                 aliases TEXT NOT NULL DEFAULT ''
             );",
        )
        .expect("init komma db");

        // Idempotent migrations for existing databases.
        let _ = conn.execute(
            "ALTER TABLE folders ADD COLUMN description TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE transcript_segments ADD COLUMN speaker_id INTEGER REFERENCES speaker_profiles(id) ON DELETE SET NULL",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE transcript_segments ADD COLUMN speaker_color INTEGER",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE speaker_profiles ADD COLUMN icon TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE spaces ADD COLUMN default_template TEXT NOT NULL DEFAULT 'enhanced'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE folders ADD COLUMN default_template TEXT NOT NULL DEFAULT 'enhanced'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE meetings ADD COLUMN template_id TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE meetings ADD COLUMN restricted_speakers TEXT NOT NULL DEFAULT ''",
            [],
        );

        let store = Self { conn };
        store.seed_if_empty();
        store
    }

    fn seed_if_empty(&self) {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM spaces", [], |r| r.get(0))
            .unwrap_or(0);
        if count > 0 {
            return;
        }

        let now = Local::now();
        let my_notes_id = self.create_space(
            "My notes",
            "lock",
            0x686764ff,
            "Notes from all of your private folders.",
            "enhanced",
        );
        let hq_id = self.create_space(
            "komma HQ",
            "spark",
            0x8fa300ff,
            "Local AI architecture, audio capture, and release planning.",
            "enhanced",
        );

        let physics_id =
            self.create_folder(my_notes_id, "AP Physics", "flask", 0x5d8758ff, "", "enhanced");
        let work_id =
            self.create_folder(my_notes_id, "Work", "briefcase", 0xc87a28ff, "", "enhanced");
        let _eng_id =
            self.create_folder(hq_id, "Engineering", "code", 0x5377a6ff, "", "enhanced");

        let demo_raw = "granola ai\n\n# Tutorial\nthese are my jot down notes:\n[x] need to get start with work\n[ ] finish komma\n[ ] go to school";
        let demo_enhanced = "# Tutorial\n- komma listens locally to desktop audio and your microphone without sending data to the cloud.\n- Jot short bullet points or `# Headers` during the call — komma keeps your headers and fleshes them out using the transcript.\n- Action items: start work tasks, finish komma Phase 1, and head to school.";

        let demo_id = self.create_meeting(
            my_notes_id,
            None,
            "Demo meeting",
            (now - Duration::minutes(12)).timestamp(),
            "Sam Stephenson",
            2,
            demo_raw,
            demo_enhanced,
        );

        let demo_segments: &[(&str, &str, i64, &str)] = &[
            ("desktop", "Sam", 0, "Hey, my name's Sam, and in the next 2 minutes, I'm going to show you how to use komma to transcribe your meetings locally and turn your short, scrappy notes into something much more useful."),
            ("desktop", "Sam", 12_000, "The notepad behaves like a clean block editor, with a few clever tricks built in for meetings."),
            ("desktop", "Sam", 24_000, "At the bottom of your screen you can minimize the transcript into a compact waveform pill, or expand it anytime to search what was said."),
            ("desktop", "Sam", 38_000, "Instead of transcribing everything manually, just jot down # Headers and quick thoughts that matter to you. At the end of the meeting, komma expands each header using only the transcript."),
            ("mic", "Me", 52_000, "Yeah."),
            ("mic", "Me", 56_000, "Um, no, I agree with this workflow for sure."),
            ("mic", "Me", 62_000, "But yeah, staying completely offline under 100 MB idle is huge."),
        ];
        for (ch, label, ms, text) in demo_segments {
            let _ = self.add_segment(demo_id, SpeakerChannel::from_str(ch), label, *ms, text);
        }

        let short_id = self.create_meeting(
            my_notes_id,
            None,
            "Short recording",
            (now - Duration::minutes(3)).timestamp(),
            "Me",
            1,
            "# Quick thoughts\n- Check transcribe-rs DirectML feature flag on Windows\n- Keep idle RSS below 100 MB",
            "",
        );
        let _ = self.add_segment(
            short_id,
            SpeakerChannel::Mic,
            "Me",
            0,
            "Testing microphone capture and checking how fast the block editor feels.",
        );

        let arch_id = self.create_meeting(
            my_notes_id,
            Some(work_id),
            "Q2 Architecture Review",
            (now - Duration::days(1)).timestamp(),
            "Alex, Maya",
            3,
            "# Memory Budget\n- Drop ASR before loading Qwen3-0.6B\n\n# Next Steps\n[ ] Benchmark DirectML vs Vulkan",
            "# Memory Budget\n- Confirmed sequential lifecycle: GPUI stays under 100 MB idle, ASR uses ~200 MB during calls, and Qwen3-0.6B bursts under 800 MB before unloading.\n\n# Next Steps\n- Benchmark `ort-directml` vs `whisper-vulkan` on integrated GPUs.",
        );

        let _lab_id = self.create_meeting(
            my_notes_id,
            Some(physics_id),
            "Lab 4 — Harmonic Motion",
            (now - Duration::days(6)).timestamp(),
            "Dr. Chen",
            2,
            "# Formulas\n- Period depends on mass and spring constant\n[ ] Plot damping curve before Friday",
            "",
        );

        self.set_tabs(&[
            TabRecord {
                target: TabTarget::Meeting(demo_id),
                pinned: false,
            },
            TabRecord {
                target: TabTarget::Meeting(short_id),
                pinned: false,
            },
            TabRecord {
                target: TabTarget::Meeting(arch_id),
                pinned: false,
            },
        ]);
    }

    // ---------- Settings ----------

    pub fn get(&self, key: &str) -> Option<String> {
        self.conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
            .ok()
    }

    pub fn set(&self, key: &str, value: &str) {
        let _ = self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            (key, value),
        );
    }

    // ---------- Spaces ----------

    pub fn spaces(&self) -> Vec<SpaceRecord> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT id, name, icon, color, description, default_template FROM spaces ORDER BY id",
        ) else {
            return Vec::new();
        };
        let rows = stmt.query_map([], |r| {
            let color: i64 = r.get(3)?;
            let tpl: String = r.get::<_, String>(5).unwrap_or_default();
            Ok(SpaceRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                icon: r.get(2)?,
                color: color as u32,
                description: r.get(4)?,
                default_template: if tpl.is_empty() {
                    "enhanced".into()
                } else {
                    tpl
                },
            })
        });
        match rows {
            Ok(rows) => rows.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn create_space(
        &self,
        name: &str,
        icon: &str,
        color: u32,
        description: &str,
        default_template: &str,
    ) -> i64 {
        let tpl = if default_template.is_empty() {
            "enhanced"
        } else {
            default_template
        };
        let _ = self.conn.execute(
            "INSERT INTO spaces (name, icon, color, description, default_template) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![name, icon, color as i64, description, tpl],
        );
        self.conn.last_insert_rowid()
    }

    pub fn update_space_icon(&self, id: i64, icon: &str, color: u32) {
        let _ = self.conn.execute(
            "UPDATE spaces SET icon = ?1, color = ?2 WHERE id = ?3",
            rusqlite::params![icon, color as i64, id],
        );
    }

    pub fn update_space(
        &self,
        id: i64,
        name: &str,
        icon: &str,
        color: u32,
        description: &str,
        default_template: &str,
    ) {
        let tpl = if default_template.is_empty() {
            "enhanced"
        } else {
            default_template
        };
        let _ = self.conn.execute(
            "UPDATE spaces SET name = ?1, icon = ?2, color = ?3, description = ?4, default_template = ?5 WHERE id = ?6",
            rusqlite::params![name, icon, color as i64, description, tpl, id],
        );
    }

    /// Reclaims freed SQLite pages back to the OS immediately after deletions.
    fn reclaim_space(&self) {
        let _ = self.conn.execute_batch("PRAGMA incremental_vacuum;");
    }

    pub fn delete_space(&self, id: i64) {
        let _ = self
            .conn
            .execute("DELETE FROM spaces WHERE id = ?1", rusqlite::params![id]);
        self.reclaim_space();
    }

    // ---------- Folders ----------

    pub fn folders(&self) -> Vec<FolderRecord> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT id, space_id, name, icon, color, description, default_template FROM folders ORDER BY id",
        ) else {
            return Vec::new();
        };
        let rows = stmt.query_map([], |r| {
            let color: i64 = r.get(4)?;
            let tpl: String = r.get::<_, String>(6).unwrap_or_default();
            Ok(FolderRecord {
                id: r.get(0)?,
                space_id: r.get(1)?,
                name: r.get(2)?,
                icon: r.get(3)?,
                color: color as u32,
                description: r.get(5)?,
                default_template: if tpl.is_empty() {
                    "enhanced".into()
                } else {
                    tpl
                },
            })
        });
        match rows {
            Ok(rows) => rows.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn create_folder(
        &self,
        space_id: i64,
        name: &str,
        icon: &str,
        color: u32,
        description: &str,
        default_template: &str,
    ) -> i64 {
        let tpl = if default_template.is_empty() {
            "enhanced"
        } else {
            default_template
        };
        let _ = self.conn.execute(
            "INSERT INTO folders (space_id, name, icon, color, description, default_template) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![space_id, name, icon, color as i64, description, tpl],
        );
        self.conn.last_insert_rowid()
    }

    pub fn update_folder_icon(&self, id: i64, icon: &str, color: u32) {
        let _ = self.conn.execute(
            "UPDATE folders SET icon = ?1, color = ?2 WHERE id = ?3",
            rusqlite::params![icon, color as i64, id],
        );
    }

    pub fn update_folder(
        &self,
        id: i64,
        space_id: i64,
        name: &str,
        icon: &str,
        color: u32,
        description: &str,
        default_template: &str,
    ) {
        let tpl = if default_template.is_empty() {
            "enhanced"
        } else {
            default_template
        };
        let _ = self.conn.execute(
            "UPDATE folders SET space_id = ?1, name = ?2, icon = ?3, color = ?4, description = ?5, default_template = ?6 WHERE id = ?7",
            rusqlite::params![space_id, name, icon, color as i64, description, tpl, id],
        );
    }

    pub fn delete_folder(&self, id: i64) {
        let _ = self
            .conn
            .execute("DELETE FROM folders WHERE id = ?1", rusqlite::params![id]);
        self.reclaim_space();
    }

    pub fn delete_meeting(&self, id: i64) {
        let _ = self.conn.execute(
            "DELETE FROM transcript_segments WHERE meeting_id = ?1",
            rusqlite::params![id],
        );
        let _ = self
            .conn
            .execute("DELETE FROM meetings WHERE id = ?1", rusqlite::params![id]);
        self.reclaim_space();
    }

    // ---------- Meetings ----------

    pub fn meetings(&self) -> Vec<MeetingRecord> {
        let mut speakers_by_meeting: std::collections::HashMap<i64, Vec<String>> =
            std::collections::HashMap::new();
        if let Ok(mut sp_stmt) = self.conn.prepare(
            "SELECT ts.meeting_id, sp.name
             FROM transcript_segments ts
             JOIN speaker_profiles sp ON sp.id = ts.speaker_id
             WHERE TRIM(sp.name) != ''
             ORDER BY ts.meeting_id, ts.start_ms ASC, ts.id ASC",
        ) {
            if let Ok(rows) = sp_stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
                for row in rows.flatten() {
                    let (mid, name) = row;
                    let trimmed = name.trim().to_string();
                    if !trimmed.is_empty() {
                        let entry = speakers_by_meeting.entry(mid).or_default();
                        if !entry.iter().any(|existing| existing == &trimmed) {
                            entry.push(trimmed);
                        }
                    }
                }
            }
        }

        let mut first_bubble_by_meeting: std::collections::HashMap<i64, String> =
            std::collections::HashMap::new();
        if let Ok(mut tb_stmt) = self.conn.prepare(
            "SELECT ts.meeting_id, ts.text
             FROM transcript_segments ts
             JOIN (
                 SELECT meeting_id, MIN(id) AS first_id
                 FROM transcript_segments
                 WHERE TRIM(text) != ''
                 GROUP BY meeting_id
             ) first_seg ON first_seg.first_id = ts.id",
        ) {
            if let Ok(rows) = tb_stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
                for (mid, text) in rows.flatten() {
                    first_bubble_by_meeting.insert(mid, text);
                }
            }
        }

        let Ok(mut stmt) = self.conn.prepare(
            "SELECT id, space_id, folder_id, title, created_at, participants, participant_count, raw_notes, enhanced_notes, template_id, restricted_speakers
             FROM meetings ORDER BY created_at DESC",
        ) else {
            return Vec::new();
        };
        let rows = stmt.query_map([], |r| {
            let id: i64 = r.get(0)?;
            let restricted_raw: String = r.get::<_, String>(10).unwrap_or_default();
            let restricted_speaker_ids: Vec<i64> = restricted_raw
                .split(',')
                .filter_map(|s| s.trim().parse::<i64>().ok())
                .collect();
            Ok(MeetingRecord {
                id,
                space_id: r.get(1)?,
                folder_id: r.get(2)?,
                title: r.get(3)?,
                created_at: r.get(4)?,
                participants: r.get(5)?,
                participant_count: r.get(6)?,
                raw_notes: r.get(7)?,
                enhanced_notes: r.get(8)?,
                template_id: r.get::<_, String>(9).unwrap_or_default(),
                restricted_speaker_ids,
                speaker_names: Vec::new(),
                first_transcript_text: String::new(),
            })
        });
        match rows {
            Ok(rows) => rows
                .filter_map(Result::ok)
                .map(|mut m| {
                    if let Some(names) = speakers_by_meeting.remove(&m.id) {
                        m.speaker_names = names;
                    }
                    if let Some(bubble) = first_bubble_by_meeting.remove(&m.id) {
                        m.first_transcript_text = bubble;
                    }
                    m
                })
                .collect(),
            Err(_) => Vec::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_meeting(
        &self,
        space_id: i64,
        folder_id: Option<i64>,
        title: &str,
        created_at: i64,
        participants: &str,
        participant_count: i64,
        raw_notes: &str,
        enhanced_notes: &str,
    ) -> i64 {
        let _ = self.conn.execute(
            "INSERT INTO meetings (space_id, folder_id, title, created_at, participants, participant_count, raw_notes, enhanced_notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                space_id,
                folder_id,
                title,
                created_at,
                participants,
                participant_count,
                raw_notes,
                enhanced_notes
            ],
        );
        self.conn.last_insert_rowid()
    }

    pub fn update_meeting_title(&self, id: i64, title: &str) {
        let _ = self.conn.execute(
            "UPDATE meetings SET title = ?1 WHERE id = ?2",
            rusqlite::params![title, id],
        );
    }

    pub fn update_meeting_raw_notes(&self, id: i64, raw_notes: &str) {
        let _ = self.conn.execute(
            "UPDATE meetings SET raw_notes = ?1 WHERE id = ?2",
            rusqlite::params![raw_notes, id],
        );
    }

    pub fn update_meeting_enhanced_notes(&self, id: i64, enhanced_notes: &str) {
        let _ = self.conn.execute(
            "UPDATE meetings SET enhanced_notes = ?1 WHERE id = ?2",
            rusqlite::params![enhanced_notes, id],
        );
    }

    pub fn update_meeting_folder(&self, id: i64, space_id: i64, folder_id: Option<i64>) {
        let _ = self.conn.execute(
            "UPDATE meetings SET space_id = ?1, folder_id = ?2 WHERE id = ?3",
            rusqlite::params![space_id, folder_id, id],
        );
    }

    pub fn update_meeting_template(&self, id: i64, template_id: &str) {
        let _ = self.conn.execute(
            "UPDATE meetings SET template_id = ?1 WHERE id = ?2",
            rusqlite::params![template_id, id],
        );
    }

    pub fn update_meeting_restricted_speakers(&self, id: i64, speaker_ids: &[i64]) {
        let encoded = speaker_ids
            .iter()
            .map(|sid| sid.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let _ = self.conn.execute(
            "UPDATE meetings SET restricted_speakers = ?1 WHERE id = ?2",
            rusqlite::params![encoded, id],
        );
    }

    // ---------- Speaker Profiles ----------

    pub fn speakers(&self) -> Vec<SpeakerProfileRecord> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT id, name, icon, color_idx, embeddings, sample_count, created_at
             FROM speaker_profiles ORDER BY id ASC",
        ) else {
            return Vec::new();
        };
        let rows = stmt.query_map([], |r| {
            let blob: Vec<u8> = r.get(4)?;
            Ok(SpeakerProfileRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                icon: r.get::<_, String>(2).unwrap_or_default(),
                color_idx: r.get::<_, i64>(3)?.max(0) as u32,
                embeddings: decode_embeddings_blob(&blob),
                sample_count: r.get(5)?,
                created_at: r.get(6)?,
            })
        });
        match rows {
            Ok(rows) => rows.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn create_speaker(
        &self,
        name: &str,
        color_idx: u32,
        embeddings: &[Vec<f32>],
        sample_count: i64,
    ) -> i64 {
        self.create_speaker_with_icon(name, "", color_idx, embeddings, sample_count)
    }

    pub fn create_speaker_with_icon(
        &self,
        name: &str,
        icon: &str,
        color_idx: u32,
        embeddings: &[Vec<f32>],
        sample_count: i64,
    ) -> i64 {
        let blob = encode_embeddings_blob(embeddings);
        let now = Local::now().timestamp();
        let _ = self.conn.execute(
            "INSERT INTO speaker_profiles (name, icon, color_idx, embeddings, sample_count, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![name, icon, color_idx as i64, blob, sample_count, now],
        );
        self.conn.last_insert_rowid()
    }

    pub fn update_speaker_profile(&self, id: i64, name: &str, icon: &str, color_idx: u32) {
        let _ = self.conn.execute(
            "UPDATE speaker_profiles SET name = ?1, icon = ?2, color_idx = ?3 WHERE id = ?4",
            rusqlite::params![name, icon, color_idx as i64, id],
        );
        let _ = self.conn.execute(
            "UPDATE transcript_segments SET speaker_label = ?1, speaker_color = ?2 WHERE speaker_id = ?3",
            rusqlite::params![name, color_idx as i64, id],
        );
    }

    pub fn update_speaker_embeddings(&self, id: i64, embeddings: &[Vec<f32>], sample_count: i64) {
        let blob = encode_embeddings_blob(embeddings);
        let _ = self.conn.execute(
            "UPDATE speaker_profiles SET embeddings = ?1, sample_count = ?2 WHERE id = ?3",
            rusqlite::params![blob, sample_count, id],
        );
    }

    pub fn delete_speaker(&self, id: i64) {
        let _ = self.conn.execute(
            "UPDATE transcript_segments
             SET speaker_id = NULL, speaker_label = 'Unknown speaker', speaker_color = NULL
             WHERE speaker_id = ?1",
            rusqlite::params![id],
        );
        let _ = self.conn.execute(
            "DELETE FROM speaker_profiles WHERE id = ?1",
            rusqlite::params![id],
        );
        self.reclaim_space();
    }

    // ---------- Transcript Segments ----------

    pub fn segments_for_meeting(&self, meeting_id: i64) -> Vec<TranscriptSegment> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT id, meeting_id, channel, speaker_id, speaker_label, speaker_color, start_ms, text
             FROM transcript_segments WHERE meeting_id = ?1 ORDER BY start_ms ASC, id ASC",
        ) else {
            return Vec::new();
        };
        let rows = stmt.query_map([meeting_id], |r| {
            let ch: String = r.get(2)?;
            let color_opt: Option<i64> = r.get(5)?;
            Ok(TranscriptSegment {
                id: r.get(0)?,
                meeting_id: r.get(1)?,
                channel: SpeakerChannel::from_str(&ch),
                speaker_id: r.get(3)?,
                speaker_label: r.get(4)?,
                speaker_color: color_opt.map(|c| c.max(0) as u32),
                start_ms: r.get(6)?,
                text: r.get(7)?,
            })
        });
        match rows {
            Ok(rows) => rows.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn add_segment(
        &self,
        meeting_id: i64,
        channel: SpeakerChannel,
        speaker_label: &str,
        start_ms: i64,
        text: &str,
    ) -> i64 {
        self.add_segment_with_speaker(meeting_id, channel, None, speaker_label, None, start_ms, text)
    }

    pub fn add_segment_with_speaker(
        &self,
        meeting_id: i64,
        channel: SpeakerChannel,
        speaker_id: Option<i64>,
        speaker_label: &str,
        speaker_color: Option<u32>,
        start_ms: i64,
        text: &str,
    ) -> i64 {
        let _ = self.conn.execute(
            "INSERT INTO transcript_segments (meeting_id, channel, speaker_id, speaker_label, speaker_color, start_ms, text)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                meeting_id,
                channel.as_str(),
                speaker_id,
                speaker_label,
                speaker_color.map(|c| c as i64),
                start_ms,
                text
            ],
        );
        self.conn.last_insert_rowid()
    }

    pub fn update_segment_speaker(
        &self,
        seg_id: i64,
        speaker_id: Option<i64>,
        speaker_label: &str,
        speaker_color: Option<u32>,
    ) {
        let _ = self.conn.execute(
            "UPDATE transcript_segments
             SET speaker_id = ?1, speaker_label = ?2, speaker_color = ?3
             WHERE id = ?4",
            rusqlite::params![
                speaker_id,
                speaker_label,
                speaker_color.map(|c| c as i64),
                seg_id
            ],
        );
    }

    pub fn link_meeting_speaker_label(
        &self,
        meeting_id: i64,
        label: &str,
        speaker_id: i64,
        color_idx: u32,
    ) {
        let _ = self.conn.execute(
            "UPDATE transcript_segments
             SET speaker_id = ?1, speaker_color = ?2
             WHERE meeting_id = ?3 AND speaker_label = ?4 AND speaker_id IS NULL",
            rusqlite::params![speaker_id, color_idx as i64, meeting_id, label],
        );
    }

    pub fn delete_segments(&self, ids: &[i64]) {
        for &id in ids {
            let _ = self.conn.execute(
                "DELETE FROM transcript_segments WHERE id = ?1",
                rusqlite::params![id],
            );
        }
        self.reclaim_space();
    }

    pub fn reassign_segments_by_ids(
        &self,
        ids: &[i64],
        speaker_id: Option<i64>,
        speaker_label: &str,
        speaker_color: Option<u32>,
    ) {
        let color_i64 = speaker_color.map(|c| c as i64);
        for &id in ids {
            let _ = self.conn.execute(
                "UPDATE transcript_segments
                 SET speaker_id = ?1, speaker_label = ?2, speaker_color = ?3
                 WHERE id = ?4 AND channel = 'desktop'",
                rusqlite::params![speaker_id, speaker_label, color_i64, id],
            );
        }
    }

    pub fn reassign_speaker_in_meeting(
        &self,
        meeting_id: i64,
        from_speaker_id: Option<i64>,
        from_label: &str,
        from_is_unknown: bool,
        to_speaker_id: Option<i64>,
        to_label: &str,
        to_color: Option<u32>,
    ) {
        let color_i64 = to_color.map(|c| c as i64);
        if let Some(fid) = from_speaker_id {
            let _ = self.conn.execute(
                "UPDATE transcript_segments
                 SET speaker_id = ?1, speaker_label = ?2, speaker_color = ?3
                 WHERE meeting_id = ?4 AND channel = 'desktop' AND speaker_id = ?5",
                rusqlite::params![to_speaker_id, to_label, color_i64, meeting_id, fid],
            );
        } else if from_is_unknown {
            let _ = self.conn.execute(
                "UPDATE transcript_segments
                 SET speaker_id = ?1, speaker_label = ?2, speaker_color = ?3
                 WHERE meeting_id = ?4 AND channel = 'desktop' AND speaker_id IS NULL AND speaker_color IS NULL",
                rusqlite::params![to_speaker_id, to_label, color_i64, meeting_id],
            );
        } else {
            let _ = self.conn.execute(
                "UPDATE transcript_segments
                 SET speaker_id = ?1, speaker_label = ?2, speaker_color = ?3
                 WHERE meeting_id = ?4 AND channel = 'desktop' AND speaker_id IS NULL AND speaker_label = ?5",
                rusqlite::params![to_speaker_id, to_label, color_i64, meeting_id, from_label],
            );
        }
    }

    pub fn reassign_speaker_everywhere(
        &self,
        from_speaker_id: i64,
        to_speaker_id: Option<i64>,
        to_label: &str,
        to_color: Option<u32>,
    ) {
        let color_i64 = to_color.map(|c| c as i64);
        let _ = self.conn.execute(
            "UPDATE transcript_segments
             SET speaker_id = ?1, speaker_label = ?2, speaker_color = ?3
             WHERE channel = 'desktop' AND speaker_id = ?4",
            rusqlite::params![to_speaker_id, to_label, color_i64, from_speaker_id],
        );
    }

    // ---------- Tabs ----------

    pub fn tabs(&self) -> Vec<TabRecord> {
        let Ok(mut stmt) = self
            .conn
            .prepare("SELECT kind, ref_id, pinned FROM tabs ORDER BY position")
        else {
            return Vec::new();
        };
        let rows = stmt.query_map([], |r| {
            let kind: String = r.get(0)?;
            let ref_id: i64 = r.get(1)?;
            let pinned: i64 = r.get(2).unwrap_or(0);
            Ok(TabRecord {
                target: TabTarget::decode(&kind, ref_id),
                pinned: pinned != 0,
            })
        });
        match rows {
            Ok(rows) => rows.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn set_tabs(&self, tabs: &[TabRecord]) {
        let _ = self.conn.execute("DELETE FROM tabs", []);
        let Ok(mut stmt) = self
            .conn
            .prepare("INSERT INTO tabs (position, kind, ref_id, pinned) VALUES (?1, ?2, ?3, ?4)")
        else {
            return;
        };
        for (pos, tab) in tabs.iter().enumerate() {
            let (kind, ref_id) = tab.target.encode();
            let _ = stmt.execute(rusqlite::params![
                pos as i64,
                kind,
                ref_id,
                if tab.pinned { 1i64 } else { 0i64 },
            ]);
        }
    }

    pub fn list_standalone_events(&self) -> Vec<StandaloneEventRecord> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT id, title, schedule_tag, checkable, checked, created_at
             FROM standalone_events
             ORDER BY created_at DESC, id DESC",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |r| {
            Ok(StandaloneEventRecord {
                id: r.get(0)?,
                title: r.get(1)?,
                schedule_tag: r.get(2)?,
                checkable: r.get::<_, i64>(3)? != 0,
                checked: r.get::<_, i64>(4)? != 0,
                created_at: r.get(5)?,
            })
        }) else {
            return Vec::new();
        };
        rows.filter_map(Result::ok).collect()
    }

    pub fn create_standalone_event(
        &self,
        title: &str,
        schedule_tag: &str,
        checkable: bool,
        checked: bool,
    ) -> i64 {
        let now = Local::now().timestamp();
        let _ = self.conn.execute(
            "INSERT INTO standalone_events (title, schedule_tag, checkable, checked, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![
                title,
                schedule_tag,
                if checkable { 1i64 } else { 0i64 },
                if checked { 1i64 } else { 0i64 },
                now
            ],
        );
        self.conn.last_insert_rowid()
    }

    pub fn update_standalone_event(
        &self,
        id: i64,
        title: &str,
        schedule_tag: &str,
        checkable: bool,
        checked: bool,
    ) {
        let _ = self.conn.execute(
            "UPDATE standalone_events
             SET title = ?1, schedule_tag = ?2, checkable = ?3, checked = ?4
             WHERE id = ?5",
            rusqlite::params![
                title,
                schedule_tag,
                if checkable { 1i64 } else { 0i64 },
                if checked { 1i64 } else { 0i64 },
                id
            ],
        );
    }

    pub fn delete_standalone_event(&self, id: i64) {
        let _ = self
            .conn
            .execute("DELETE FROM standalone_events WHERE id = ?1", [id]);
        self.reclaim_space();
    }

    // ---------- Personal Dictionary ----------

    pub fn dictionary_entries(&self) -> Vec<DictionaryEntry> {
        let Ok(mut stmt) = self
            .conn
            .prepare("SELECT id, term, hint, aliases FROM dictionary_entries ORDER BY id DESC")
        else {
            return Vec::new();
        };
        let rows = stmt.query_map([], |r| {
            Ok(DictionaryEntry {
                id: r.get(0)?,
                term: r.get(1)?,
                hint: r.get(2)?,
                aliases: r.get(3)?,
            })
        });
        match rows {
            Ok(rows) => rows.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn add_dictionary_entry(&self, term: &str, hint: &str, aliases: &str) -> i64 {
        let _ = self.conn.execute(
            "INSERT INTO dictionary_entries (term, hint, aliases) VALUES (?1, ?2, ?3)",
            rusqlite::params![term.trim(), hint.trim(), aliases.trim()],
        );
        self.conn.last_insert_rowid()
    }

    pub fn delete_dictionary_entry(&self, id: i64) {
        let _ = self
            .conn
            .execute("DELETE FROM dictionary_entries WHERE id = ?1", [id]);
        self.reclaim_space();
    }
}

/// Compact little-endian binary serialization for multi-centroid speaker embeddings:
/// `[u32 count][u32 dim][f32; count * dim]`.
fn encode_embeddings_blob(embeddings: &[Vec<f32>]) -> Vec<u8> {
    let valid: Vec<&Vec<f32>> = embeddings.iter().filter(|v| !v.is_empty()).collect();
    if valid.is_empty() {
        return Vec::new();
    }
    let dim = valid[0].len();
    let count = valid.iter().filter(|v| v.len() == dim).count();
    let mut out = Vec::with_capacity(8 + count * dim * 4);
    out.extend_from_slice(&(count as u32).to_le_bytes());
    out.extend_from_slice(&(dim as u32).to_le_bytes());
    for v in valid {
        if v.len() == dim {
            for &x in v {
                out.extend_from_slice(&x.to_le_bytes());
            }
        }
    }
    out
}

fn decode_embeddings_blob(blob: &[u8]) -> Vec<Vec<f32>> {
    if blob.len() < 8 {
        return Vec::new();
    }
    let count = u32::from_le_bytes([blob[0], blob[1], blob[2], blob[3]]) as usize;
    let dim = u32::from_le_bytes([blob[4], blob[5], blob[6], blob[7]]) as usize;
    if count == 0 || dim == 0 || count > 64 || dim > 2048 {
        return Vec::new();
    }
    let expected = 8 + count * dim * 4;
    if blob.len() < expected {
        return Vec::new();
    }
    let mut res = Vec::with_capacity(count);
    let mut off = 8;
    for _ in 0..count {
        let mut v = Vec::with_capacity(dim);
        for _ in 0..dim {
            let x = f32::from_le_bytes([blob[off], blob[off + 1], blob[off + 2], blob[off + 3]]);
            v.push(x);
            off += 4;
        }
        res.push(v);
    }
    res
}
