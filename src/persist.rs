//! Local SQLite persistence for komma (`komma.db` under platform data dir).
//! Owns spaces, folders, meetings, transcript segments, open tabs, and settings.

use std::path::{Path, PathBuf};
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
    /// Optional expected speaker count hint for open-set (`Any speaker`) diarization (1..=12).
    pub expected_speakers: Option<u8>,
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

const STARTUP_VACUUM_PAGES: usize = 200;
const SHUTDOWN_VACUUM_PAGES: usize = 200;

#[cfg(unix)]
pub(crate) fn harden_dir_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
pub(crate) fn harden_dir_permissions(_path: &Path) {}

#[cfg(unix)]
pub(crate) fn harden_file_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
pub(crate) fn harden_file_permissions(_path: &Path) {}

/// Creates `path` (and any missing parents) with owner-only `0o700` permissions on Unix,
/// and tightens permissions on `path` if it already exists.
pub(crate) fn ensure_private_dir(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)?;
        harden_dir_permissions(path);
        Ok(())
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(path)
    }
}

/// Pre-creates `path` with owner-only `0o600` permissions on Unix when absent,
/// and tightens permissions if it already exists.
pub(crate) fn ensure_private_file_exists(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let _ = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path);
        harden_file_permissions(path);
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

/// Writes `contents` to `path` with owner-only `0o600` permissions on Unix.
pub(crate) fn write_private_file(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(contents)?;
        harden_file_permissions(path);
        Ok(())
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, contents)
    }
}

/// Copies `src` to `dst` with owner-only `0o600` permissions on Unix.
pub(crate) fn copy_private_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut reader = std::fs::File::open(src)?;
        let mut writer = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(dst)?;
        if let Err(err) = std::io::copy(&mut reader, &mut writer) {
            drop(writer);
            let _ = std::fs::remove_file(dst);
            return Err(err);
        }
        harden_file_permissions(dst);
        Ok(())
    }
    #[cfg(not(unix))]
    {
        std::fs::copy(src, dst).map(|_| ())
    }
}

fn harden_db_file_permissions(db_path: &Path) {
    harden_file_permissions(db_path);
    for suffix in ["-wal", "-shm"] {
        let mut sidecar = db_path.as_os_str().to_os_string();
        sidecar.push(suffix);
        let sidecar_path = Path::new(&sidecar);
        if sidecar_path.exists() {
            harden_file_permissions(sidecar_path);
        }
    }
}

/// Moves legacy `blurb.db` (plus any `-wal`/`-shm` sidecars) to `komma.db` when upgrading.
fn migrate_legacy_db_files(dir: &Path) {
    let db_path = dir.join("komma.db");
    let old_db = dir.join("blurb.db");
    if !db_path.exists() && old_db.exists() {
        let _ = std::fs::rename(&old_db, &db_path);
        for suffix in ["-wal", "-shm"] {
            let old_sidecar = dir.join(format!("blurb.db{suffix}"));
            let new_sidecar = dir.join(format!("komma.db{suffix}"));
            if old_sidecar.exists() && !new_sidecar.exists() {
                let _ = std::fs::rename(&old_sidecar, &new_sidecar);
            }
        }
    }
}

pub struct Store {
    conn: rusqlite::Connection,
}

impl Drop for Store {
    fn drop(&mut self) {
        self.reclaim_space_bounded(SHUTDOWN_VACUUM_PAGES);
    }
}

impl Store {
    pub fn open_default() -> Self {
        let dir = if let Some(d) = dirs::data_dir() {
            let new_dir = d.join("komma");
            let old_dir = d.join("blurb");
            if !new_dir.exists() && old_dir.exists() {
                let _ = std::fs::rename(&old_dir, &new_dir);
            }
            let _ = ensure_private_dir(&new_dir);
            new_dir
        } else {
            PathBuf::from(".")
        };
        migrate_legacy_db_files(&dir);
        let db_path = dir.join("komma.db");
        Self::open_at(&db_path)
    }

    pub(crate) fn open_at(db_path: impl AsRef<Path>) -> Self {
        let db_path = db_path.as_ref();
        ensure_private_file_exists(db_path);
        harden_db_file_permissions(db_path);
        let conn = rusqlite::Connection::open(db_path).expect("open komma db");
        let store = Self::from_connection(conn);
        harden_db_file_permissions(db_path);
        store
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Self {
        let conn = rusqlite::Connection::open_in_memory().expect("open in-memory komma db");
        Self::from_connection(conn)
    }

    fn from_connection(conn: rusqlite::Connection) -> Self {
        // Enable incremental auto-vacuum so deleted rows can shrink `komma.db` on disk.
        // For existing databases created with auto_vacuum = 0 (NONE), a one-time VACUUM is
        // required by SQLite BEFORE switching to WAL mode for auto_vacuum to take effect.
        let cur_av: i64 = conn
            .query_row("PRAGMA auto_vacuum;", [], |r| r.get(0))
            .unwrap_or(0);
        if cur_av != 2 {
            let _ = conn.execute_batch("PRAGMA auto_vacuum = INCREMENTAL; VACUUM;");
        }
        conn.execute_batch(&format!(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA incremental_vacuum({STARTUP_VACUUM_PAGES});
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
                 restricted_speakers TEXT NOT NULL DEFAULT '',
                 expected_speakers INTEGER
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
             );"
        ))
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
        let _ = conn.execute(
            "ALTER TABLE meetings ADD COLUMN expected_speakers INTEGER",
            [],
        );

        // Idempotent secondary and partial indexes for hot read, sort, and FK cascade paths.
        // Created after ALTER TABLE migrations so legacy databases have all referenced columns.
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_transcript_segments_meeting_start_id
                 ON transcript_segments(meeting_id, start_ms, id);
             CREATE INDEX IF NOT EXISTS idx_transcript_segments_speaker_id
                 ON transcript_segments(speaker_id, meeting_id, start_ms, id)
                 WHERE speaker_id IS NOT NULL;
             CREATE INDEX IF NOT EXISTS idx_transcript_segments_meeting_nonempty_id
                 ON transcript_segments(meeting_id, id)
                 WHERE TRIM(text) != '';
             CREATE INDEX IF NOT EXISTS idx_meetings_created_at
                 ON meetings(created_at DESC);
             CREATE INDEX IF NOT EXISTS idx_meetings_space_id
                 ON meetings(space_id);
             CREATE INDEX IF NOT EXISTS idx_meetings_folder_id
                 ON meetings(folder_id);
             CREATE INDEX IF NOT EXISTS idx_folders_space_id
                 ON folders(space_id);",
        )
        .expect("init komma db indexes");

        let store = Self { conn };
        store.seed_if_empty();
        store
    }

    fn with_transaction<T>(
        &self,
        f: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<T> {
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let result = f(&tx)?;
        tx.commit()?;
        Ok(result)
    }

    /// Reclaims up to `pages` freed SQLite pages back to the OS.
    /// Bounded and invoked only at startup / graceful shutdown, never on interactive UI deletes.
    fn reclaim_space_bounded(&self, pages: usize) {
        let _ = self
            .conn
            .execute_batch(&format!("PRAGMA incremental_vacuum({pages});"));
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

    pub fn delete_space(&self, id: i64) {
        let _ = self
            .conn
            .execute("DELETE FROM spaces WHERE id = ?1", rusqlite::params![id]);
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
    }

    pub fn delete_meeting(&self, id: i64) {
        let _ = self.with_transaction(|tx| {
            tx.execute(
                "DELETE FROM transcript_segments WHERE meeting_id = ?1",
                rusqlite::params![id],
            )?;
            tx.execute("DELETE FROM meetings WHERE id = ?1", rusqlite::params![id])?;
            Ok(())
        });
    }

    // ---------- Meetings ----------

    pub fn meetings(&self) -> Vec<MeetingRecord> {
        let mut speakers_by_meeting: std::collections::HashMap<i64, Vec<String>> =
            std::collections::HashMap::new();
        if let Ok(mut sp_stmt) = self.conn.prepare(
            "WITH meeting_speakers AS (
                 SELECT ts.speaker_id,
                        ts.meeting_id,
                        MIN(ts.start_ms) AS first_start_ms,
                        ts.id AS first_id
                 FROM transcript_segments ts
                 WHERE ts.speaker_id IS NOT NULL
                 GROUP BY ts.speaker_id, ts.meeting_id
             )
             SELECT ms.meeting_id, sp.name
             FROM meeting_speakers ms
             JOIN speaker_profiles sp ON sp.id = ms.speaker_id
             WHERE TRIM(sp.name) != ''
             ORDER BY ms.meeting_id, ms.first_start_ms ASC, ms.first_id ASC",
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
            "SELECT m.id, (
                 SELECT ts.text
                 FROM transcript_segments ts
                 WHERE ts.meeting_id = m.id AND TRIM(ts.text) != ''
                 ORDER BY ts.id ASC
                 LIMIT 1
             ) AS first_text
             FROM meetings m",
        ) {
            if let Ok(rows) =
                tb_stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?)))
            {
                for (mid, text) in rows.flatten() {
                    if let Some(text) = text {
                        first_bubble_by_meeting.insert(mid, text);
                    }
                }
            }
        }

        let Ok(mut stmt) = self.conn.prepare(
            "SELECT id, space_id, folder_id, title, created_at, participants, participant_count, raw_notes, enhanced_notes, template_id, restricted_speakers, expected_speakers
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
            let expected_speakers: Option<u8> = r
                .get::<_, Option<i64>>(11)
                .ok()
                .flatten()
                .and_then(|v| if (1..=12).contains(&v) { Some(v as u8) } else { None });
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
                expected_speakers,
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

    pub fn update_meeting_expected_speakers(&self, id: i64, count: Option<u8>) {
        let val: Option<i64> = count.map(|c| c.clamp(1, 12) as i64);
        let _ = self.conn.execute(
            "UPDATE meetings SET expected_speakers = ?1 WHERE id = ?2",
            rusqlite::params![val, id],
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
        let _ = self.with_transaction(|tx| {
            tx.execute(
                "UPDATE speaker_profiles SET name = ?1, icon = ?2, color_idx = ?3 WHERE id = ?4",
                rusqlite::params![name, icon, color_idx as i64, id],
            )?;
            tx.execute(
                "UPDATE transcript_segments SET speaker_label = ?1, speaker_color = ?2 WHERE speaker_id = ?3",
                rusqlite::params![name, color_idx as i64, id],
            )?;
            Ok(())
        });
    }

    pub fn update_speaker_embeddings(&self, id: i64, embeddings: &[Vec<f32>], sample_count: i64) {
        let blob = encode_embeddings_blob(embeddings);
        let _ = self.conn.execute(
            "UPDATE speaker_profiles SET embeddings = ?1, sample_count = ?2 WHERE id = ?3",
            rusqlite::params![blob, sample_count, id],
        );
    }

    pub fn delete_speaker(&self, id: i64) {
        let _ = self.with_transaction(|tx| {
            tx.execute(
                "UPDATE transcript_segments
                 SET speaker_id = NULL, speaker_label = 'Unknown speaker', speaker_color = NULL
                 WHERE speaker_id = ?1",
                rusqlite::params![id],
            )?;
            tx.execute(
                "DELETE FROM speaker_profiles WHERE id = ?1",
                rusqlite::params![id],
            )?;
            Ok(())
        });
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
        if ids.is_empty() {
            return;
        }
        let _ = self.with_transaction(|tx| {
            let mut stmt = tx.prepare("DELETE FROM transcript_segments WHERE id = ?1")?;
            for &id in ids {
                stmt.execute(rusqlite::params![id])?;
            }
            Ok(())
        });
    }

    pub fn reassign_segments_by_ids(
        &self,
        ids: &[i64],
        speaker_id: Option<i64>,
        speaker_label: &str,
        speaker_color: Option<u32>,
    ) {
        if ids.is_empty() {
            return;
        }
        let color_i64 = speaker_color.map(|c| c as i64);
        let _ = self.with_transaction(|tx| {
            let mut stmt = tx.prepare(
                "UPDATE transcript_segments
                 SET speaker_id = ?1, speaker_label = ?2, speaker_color = ?3
                 WHERE id = ?4 AND channel = 'desktop'",
            )?;
            for &id in ids {
                stmt.execute(rusqlite::params![speaker_id, speaker_label, color_i64, id])?;
            }
            Ok(())
        });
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
        let _ = self.with_transaction(|tx| {
            tx.execute("DELETE FROM tabs", [])?;
            let mut stmt = tx.prepare(
                "INSERT INTO tabs (position, kind, ref_id, pinned) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (pos, tab) in tabs.iter().enumerate() {
                let (kind, ref_id) = tab.target.encode();
                stmt.execute(rusqlite::params![
                    pos as i64,
                    kind,
                    ref_id,
                    if tab.pinned { 1i64 } else { 0i64 },
                ])?;
            }
            Ok(())
        });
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDb {
        dir: PathBuf,
        path: PathBuf,
    }

    impl TempDb {
        fn new(label: &str) -> Self {
            let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "komma_persist_test_{}_{}_{}",
                label,
                std::process::id(),
                n
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("create temp test dir");
            let path = dir.join("komma.db");
            Self { dir, path }
        }
    }

    impl Drop for TempDb {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn explain_plan(conn: &rusqlite::Connection, sql: &str) -> Vec<String> {
        let mut stmt = conn
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .expect("prepare EXPLAIN QUERY PLAN");
        stmt.query_map([], |r| r.get::<_, String>(3))
            .expect("query EXPLAIN QUERY PLAN")
            .map(|r| r.expect("read plan detail"))
            .collect()
    }

    #[test]
    fn wal_mode_pragmas_and_indexes_initialized() {
        let tmp = TempDb::new("wal_init");
        {
            let store = Store::open_at(&tmp.path);

            let journal_mode: String = store
                .conn
                .query_row("PRAGMA journal_mode;", [], |r| r.get(0))
                .expect("read journal_mode");
            assert_eq!(journal_mode.to_lowercase(), "wal");

            let synchronous: i64 = store
                .conn
                .query_row("PRAGMA synchronous;", [], |r| r.get(0))
                .expect("read synchronous");
            assert_eq!(synchronous, 1, "expected synchronous = NORMAL (1)");

            let foreign_keys: i64 = store
                .conn
                .query_row("PRAGMA foreign_keys;", [], |r| r.get(0))
                .expect("read foreign_keys");
            assert_eq!(foreign_keys, 1, "expected foreign_keys = ON (1)");

            let auto_vacuum: i64 = store
                .conn
                .query_row("PRAGMA auto_vacuum;", [], |r| r.get(0))
                .expect("read auto_vacuum");
            assert_eq!(auto_vacuum, 2, "expected auto_vacuum = INCREMENTAL (2)");

            let expected_indexes = [
                "idx_transcript_segments_meeting_start_id",
                "idx_transcript_segments_speaker_id",
                "idx_transcript_segments_meeting_nonempty_id",
                "idx_meetings_created_at",
                "idx_meetings_space_id",
                "idx_meetings_folder_id",
                "idx_folders_space_id",
            ];
            let mut stmt = store
                .conn
                .prepare("SELECT name FROM sqlite_master WHERE type = 'index'")
                .expect("query sqlite_master");
            let existing: Vec<String> = stmt
                .query_map([], |r| r.get(0))
                .expect("map indexes")
                .map(|r| r.expect("index name"))
                .collect();

            for idx in expected_indexes {
                assert!(
                    existing.iter().any(|name| name == idx),
                    "missing expected index {idx}; found: {existing:?}"
                );
            }
        }

        // Re-opening an existing DB must be idempotent and preserve data.
        let store = Store::open_at(&tmp.path);
        assert!(!store.spaces().is_empty());
        assert!(!store.meetings().is_empty());
    }

    #[test]
    fn legacy_database_upgrades_in_place_without_data_loss() {
        let tmp = TempDb::new("legacy_upgrade");
        {
            let conn = rusqlite::Connection::open(&tmp.path).expect("create legacy db");
            conn.execute_batch(
                "PRAGMA auto_vacuum = NONE;
                 PRAGMA journal_mode = DELETE;
                 CREATE TABLE spaces (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     name TEXT NOT NULL,
                     icon TEXT NOT NULL DEFAULT 'lock',
                     color INTEGER NOT NULL DEFAULT 0,
                     description TEXT NOT NULL DEFAULT ''
                 );
                 CREATE TABLE folders (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     space_id INTEGER NOT NULL,
                     name TEXT NOT NULL,
                     icon TEXT NOT NULL DEFAULT 'folder',
                     color INTEGER NOT NULL DEFAULT 0
                 );
                 CREATE TABLE meetings (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     space_id INTEGER NOT NULL,
                     folder_id INTEGER,
                     title TEXT NOT NULL,
                     created_at INTEGER NOT NULL,
                     participants TEXT NOT NULL DEFAULT 'Me',
                     participant_count INTEGER NOT NULL DEFAULT 1,
                     raw_notes TEXT NOT NULL DEFAULT '',
                     enhanced_notes TEXT NOT NULL DEFAULT ''
                 );
                 CREATE TABLE speaker_profiles (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     name TEXT NOT NULL,
                     color_idx INTEGER NOT NULL DEFAULT 0,
                     embeddings BLOB NOT NULL DEFAULT X'',
                     sample_count INTEGER NOT NULL DEFAULT 0,
                     created_at INTEGER NOT NULL DEFAULT 0
                 );
                 CREATE TABLE transcript_segments (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     meeting_id INTEGER NOT NULL,
                     channel TEXT NOT NULL,
                     speaker_label TEXT NOT NULL DEFAULT '',
                     start_ms INTEGER NOT NULL DEFAULT 0,
                     text TEXT NOT NULL
                 );
                 INSERT INTO spaces (id, name) VALUES (1, 'Legacy Space');
                 INSERT INTO folders (id, space_id, name) VALUES (1, 1, 'Legacy Folder');
                 INSERT INTO meetings (id, space_id, folder_id, title, created_at)
                     VALUES (1, 1, 1, 'Legacy Meeting', 1700000000);
                 INSERT INTO transcript_segments (id, meeting_id, channel, speaker_label, start_ms, text)
                     VALUES (1, 1, 'desktop', 'Sam', 1000, 'Legacy transcript line');",
            )
            .expect("seed legacy db");
        }

        let store = Store::open_at(&tmp.path);
        let auto_vacuum: i64 = store
            .conn
            .query_row("PRAGMA auto_vacuum;", [], |r| r.get(0))
            .unwrap();
        let journal_mode: String = store
            .conn
            .query_row("PRAGMA journal_mode;", [], |r| r.get(0))
            .unwrap();
        assert_eq!(auto_vacuum, 2);
        assert_eq!(journal_mode.to_lowercase(), "wal");

        let spaces = store.spaces();
        assert_eq!(spaces.len(), 1);
        assert_eq!(spaces[0].name, "Legacy Space");

        let meetings = store.meetings();
        assert_eq!(meetings.len(), 1);
        assert_eq!(meetings[0].title, "Legacy Meeting");
        assert_eq!(meetings[0].first_transcript_text, "Legacy transcript line");

        let segs = store.segments_for_meeting(1);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].text, "Legacy transcript line");
    }

    #[test]
    fn legacy_blurb_db_migration_moves_sidecars() {
        let tmp = TempDb::new("blurb_migrate");
        std::fs::write(tmp.dir.join("blurb.db"), b"db").unwrap();
        std::fs::write(tmp.dir.join("blurb.db-wal"), b"wal").unwrap();
        std::fs::write(tmp.dir.join("blurb.db-shm"), b"shm").unwrap();

        migrate_legacy_db_files(&tmp.dir);

        assert!(tmp.dir.join("komma.db").exists());
        assert!(tmp.dir.join("komma.db-wal").exists());
        assert!(tmp.dir.join("komma.db-shm").exists());
        assert!(!tmp.dir.join("blurb.db").exists());
        assert!(!tmp.dir.join("blurb.db-wal").exists());
        assert!(!tmp.dir.join("blurb.db-shm").exists());
    }

    #[test]
    fn explain_query_plan_uses_indexes_for_hot_queries() {
        let tmp = TempDb::new("eqp");
        let store = Store::open_at(&tmp.path);

        let space_id = store.spaces()[0].id;
        let sp_alice = store.create_speaker("Alice", 1, &[], 1);
        let sp_bob = store.create_speaker("Bob", 2, &[], 1);

        // Seed enough meetings and segments so SQLite's planner reflects realistic table sizes.
        let mut target_meeting_id = 0;
        store
            .with_transaction(|tx| {
                let mut m_stmt = tx.prepare(
                    "INSERT INTO meetings (space_id, title, created_at) VALUES (?1, ?2, ?3)",
                )?;
                let mut s_stmt = tx.prepare(
                    "INSERT INTO transcript_segments (meeting_id, channel, speaker_id, speaker_label, start_ms, text)
                     VALUES (?1, 'desktop', ?2, ?3, ?4, ?5)",
                )?;
                for m in 0..25i64 {
                    m_stmt.execute(rusqlite::params![space_id, format!("Meeting {m}"), 1700000000 + m])?;
                    let mid = tx.last_insert_rowid();
                    target_meeting_id = mid;
                    for s in 0..100i64 {
                        let (sid, label) = if s % 20 == 0 {
                            (Some(sp_alice), "Alice")
                        } else if s % 20 == 1 {
                            (Some(sp_bob), "Bob")
                        } else {
                            (None, "Unknown speaker")
                        };
                        s_stmt.execute(rusqlite::params![mid, sid, label, s * 1000, format!("seg {s}")])?;
                    }
                }
                Ok(())
            })
            .expect("seed eqp data");

        // 1. Store::segments_for_meeting
        let seg_plan = explain_plan(
            &store.conn,
            &format!(
                "SELECT id, meeting_id, channel, speaker_id, speaker_label, speaker_color, start_ms, text
                 FROM transcript_segments WHERE meeting_id = {target_meeting_id} ORDER BY start_ms ASC, id ASC"
            ),
        );
        let seg_plan_str = seg_plan.join("\n");
        assert!(
            seg_plan_str.contains("idx_transcript_segments_meeting_start_id"),
            "segments_for_meeting must use idx_transcript_segments_meeting_start_id; got:\n{seg_plan_str}"
        );
        assert!(
            !seg_plan_str.contains("SCAN transcript_segments"),
            "segments_for_meeting must not full-scan transcript_segments; got:\n{seg_plan_str}"
        );
        assert!(
            !seg_plan_str.contains("USE TEMP B-TREE FOR ORDER BY"),
            "segments_for_meeting must not use a temp B-tree for ORDER BY; got:\n{seg_plan_str}"
        );

        // 2. Store::meetings speaker lookup
        let speaker_plan = explain_plan(
            &store.conn,
            "WITH meeting_speakers AS (
                 SELECT ts.speaker_id,
                        ts.meeting_id,
                        MIN(ts.start_ms) AS first_start_ms,
                        ts.id AS first_id
                 FROM transcript_segments ts
                 WHERE ts.speaker_id IS NOT NULL
                 GROUP BY ts.speaker_id, ts.meeting_id
             )
             SELECT ms.meeting_id, sp.name
             FROM meeting_speakers ms
             JOIN speaker_profiles sp ON sp.id = ms.speaker_id
             WHERE TRIM(sp.name) != ''
             ORDER BY ms.meeting_id, ms.first_start_ms ASC, ms.first_id ASC",
        );
        let speaker_plan_str = speaker_plan.join("\n");
        assert!(
            speaker_plan_str.contains("COVERING INDEX idx_transcript_segments_speaker_id"),
            "meetings speaker lookup must use covering index idx_transcript_segments_speaker_id; got:\n{speaker_plan_str}"
        );
        assert!(
            !speaker_plan_str.contains("USE TEMP B-TREE FOR GROUP BY"),
            "meetings speaker lookup must not use a temp B-tree for GROUP BY; got:\n{speaker_plan_str}"
        );
        assert!(
            !speaker_plan_str.contains("SCAN transcript_segments"),
            "meetings speaker lookup must not full-scan transcript_segments; got:\n{speaker_plan_str}"
        );

        // 3. Store::meetings first non-empty transcript bubble lookup
        let first_seg_plan = explain_plan(
            &store.conn,
            "SELECT m.id, (
                 SELECT ts.text
                 FROM transcript_segments ts
                 WHERE ts.meeting_id = m.id AND TRIM(ts.text) != ''
                 ORDER BY ts.id ASC
                 LIMIT 1
             ) AS first_text
             FROM meetings m",
        );
        let first_seg_plan_str = first_seg_plan.join("\n");
        assert!(
            first_seg_plan_str.contains("SEARCH ts USING INDEX idx_transcript_segments_meeting_nonempty_id"),
            "meetings first-segment lookup must search idx_transcript_segments_meeting_nonempty_id; got:\n{first_seg_plan_str}"
        );
        assert!(
            !first_seg_plan_str.contains("SCAN ts") && !first_seg_plan_str.contains("SCAN transcript_segments"),
            "meetings first-segment lookup must not scan transcript_segments; got:\n{first_seg_plan_str}"
        );

        // 4. Store::meetings main listing ordered by created_at DESC
        let meetings_plan = explain_plan(
            &store.conn,
            "SELECT id, space_id, folder_id, title, created_at, participants, participant_count, raw_notes, enhanced_notes, template_id, restricted_speakers, expected_speakers
             FROM meetings ORDER BY created_at DESC",
        );
        let meetings_plan_str = meetings_plan.join("\n");
        assert!(
            meetings_plan_str.contains("idx_meetings_created_at"),
            "meetings listing must use idx_meetings_created_at; got:\n{meetings_plan_str}"
        );
        assert!(
            !meetings_plan_str.contains("USE TEMP B-TREE FOR ORDER BY"),
            "meetings listing must not use a temp B-tree for ORDER BY; got:\n{meetings_plan_str}"
        );
    }

    #[test]
    fn transactional_atomicity_rolls_back_on_failure() {
        let tmp = TempDb::new("tx_atomicity");
        let store = Store::open_at(&tmp.path);
        let space_id = store.spaces()[0].id;
        let meeting_id = store.create_meeting(space_id, None, "Tx Test", 1700000100, "Me", 1, "", "");
        let sp_id = store.create_speaker_with_icon("Alice", "mic", 3, &[], 1);
        let seg1 = store.add_segment_with_speaker(
            meeting_id,
            SpeakerChannel::Desktop,
            Some(sp_id),
            "Alice",
            Some(3),
            1000,
            "First",
        );
        let seg2 = store.add_segment_with_speaker(
            meeting_id,
            SpeakerChannel::Desktop,
            Some(sp_id),
            "Alice",
            Some(3),
            2000,
            "Second",
        );

        // 1. set_tabs: abort on second inserted tab -> prior tabs must remain intact.
        store.set_tabs(&[
            TabRecord {
                target: TabTarget::Home,
                pinned: true,
            },
            TabRecord {
                target: TabTarget::Meeting(meeting_id),
                pinned: false,
            },
        ]);
        store
            .conn
            .execute_batch(
                "CREATE TEMP TRIGGER fail_tabs_insert BEFORE INSERT ON tabs
                 WHEN NEW.position = 1
                 BEGIN SELECT RAISE(ABORT, 'simulated tab insert failure'); END;",
            )
            .unwrap();
        store.set_tabs(&[
            TabRecord {
                target: TabTarget::Speakers,
                pinned: false,
            },
            TabRecord {
                target: TabTarget::Models,
                pinned: false,
            },
        ]);
        store
            .conn
            .execute_batch("DROP TRIGGER temp.fail_tabs_insert;")
            .unwrap();
        let tabs = store.tabs();
        assert_eq!(tabs.len(), 2);
        assert_eq!(tabs[0].target, TabTarget::Home);
        assert!(tabs[0].pinned);
        assert_eq!(tabs[1].target, TabTarget::Meeting(meeting_id));

        // 2. delete_segments: abort on seg2 -> seg1 must NOT be deleted.
        store
            .conn
            .execute_batch(&format!(
                "CREATE TEMP TRIGGER fail_seg_delete BEFORE DELETE ON transcript_segments
                 WHEN OLD.id = {seg2}
                 BEGIN SELECT RAISE(ABORT, 'simulated segment delete failure'); END;"
            ))
            .unwrap();
        store.delete_segments(&[seg1, seg2]);
        store
            .conn
            .execute_batch("DROP TRIGGER temp.fail_seg_delete;")
            .unwrap();
        assert_eq!(store.segments_for_meeting(meeting_id).len(), 2);

        // 3. reassign_segments_by_ids: abort on seg2 -> seg1 must keep original label.
        store
            .conn
            .execute_batch(&format!(
                "CREATE TEMP TRIGGER fail_seg_reassign BEFORE UPDATE ON transcript_segments
                 WHEN OLD.id = {seg2}
                 BEGIN SELECT RAISE(ABORT, 'simulated reassign failure'); END;"
            ))
            .unwrap();
        store.reassign_segments_by_ids(&[seg1, seg2], None, "Bob", Some(5));
        store
            .conn
            .execute_batch("DROP TRIGGER temp.fail_seg_reassign;")
            .unwrap();
        let segs = store.segments_for_meeting(meeting_id);
        assert_eq!(segs[0].speaker_label, "Alice");
        assert_eq!(segs[0].speaker_id, Some(sp_id));

        // 4. update_speaker_profile: abort on segment update -> speaker_profiles must roll back.
        store
            .conn
            .execute_batch(
                "CREATE TEMP TRIGGER fail_sp_seg_update BEFORE UPDATE ON transcript_segments
                 BEGIN SELECT RAISE(ABORT, 'simulated speaker segment update failure'); END;",
            )
            .unwrap();
        store.update_speaker_profile(sp_id, "Alice Renamed", "star", 7);
        store
            .conn
            .execute_batch("DROP TRIGGER temp.fail_sp_seg_update;")
            .unwrap();
        let sp = store
            .speakers()
            .into_iter()
            .find(|s| s.id == sp_id)
            .expect("speaker exists");
        assert_eq!(sp.name, "Alice");
        assert_eq!(sp.icon, "mic");
        assert_eq!(sp.color_idx, 3);

        // 5. delete_speaker: abort on speaker_profiles delete -> segments must keep speaker_id.
        store
            .conn
            .execute_batch(
                "CREATE TEMP TRIGGER fail_sp_delete BEFORE DELETE ON speaker_profiles
                 BEGIN SELECT RAISE(ABORT, 'simulated speaker delete failure'); END;",
            )
            .unwrap();
        store.delete_speaker(sp_id);
        store
            .conn
            .execute_batch("DROP TRIGGER temp.fail_sp_delete;")
            .unwrap();
        assert!(store.speakers().iter().any(|s| s.id == sp_id));
        let segs = store.segments_for_meeting(meeting_id);
        assert_eq!(segs[0].speaker_id, Some(sp_id));
        assert_eq!(segs[0].speaker_label, "Alice");

        // 6. delete_meeting: abort on meetings delete -> transcript_segments must roll back.
        store
            .conn
            .execute_batch(
                "CREATE TEMP TRIGGER fail_meeting_delete BEFORE DELETE ON meetings
                 BEGIN SELECT RAISE(ABORT, 'simulated meeting delete failure'); END;",
            )
            .unwrap();
        store.delete_meeting(meeting_id);
        store
            .conn
            .execute_batch("DROP TRIGGER temp.fail_meeting_delete;")
            .unwrap();
        assert_eq!(store.segments_for_meeting(meeting_id).len(), 2);
        assert!(store.meetings().iter().any(|m| m.id == meeting_id));
    }

    #[test]
    fn store_crud_and_ordering_behavior() {
        let tmp = TempDb::new("crud_order");
        let store = Store::open_at(&tmp.path);
        let space_id = store.spaces()[0].id;

        let sp_a = store.create_speaker("Charlie", 1, &[], 1);
        let sp_b = store.create_speaker("Dana", 2, &[], 1);

        let m_old = store.create_meeting(space_id, None, "Older", 1_000, "Me", 1, "", "");
        let m_new = store.create_meeting(space_id, None, "Newer", 2_000_000_000, "Me", 1, "", "");

        // Blank segment first, then real segments out of start_ms order.
        let _blank = store.add_segment(m_new, SpeakerChannel::Desktop, "", 100, "   ");
        let s_late = store.add_segment_with_speaker(
            m_new,
            SpeakerChannel::Desktop,
            Some(sp_b),
            "Dana",
            Some(2),
            5000,
            "Later segment",
        );
        let s_early = store.add_segment_with_speaker(
            m_new,
            SpeakerChannel::Desktop,
            Some(sp_a),
            "Charlie",
            Some(1),
            1000,
            "Earlier segment",
        );
        let s_dup = store.add_segment_with_speaker(
            m_new,
            SpeakerChannel::Desktop,
            Some(sp_a),
            "Charlie",
            Some(1),
            6000,
            "Duplicate speaker",
        );

        let segs = store.segments_for_meeting(m_new);
        assert_eq!(segs.len(), 4);
        assert_eq!(segs[0].start_ms, 100);
        assert_eq!(segs[1].id, s_early);
        assert_eq!(segs[2].id, s_late);
        assert_eq!(segs[3].id, s_dup);

        let meetings = store.meetings();
        // Ordered by created_at DESC -> m_new must be first.
        assert_eq!(meetings[0].id, m_new);
        // Speaker names deduplicated in order of appearance by (start_ms, id).
        assert_eq!(meetings[0].speaker_names, vec!["Charlie", "Dana"]);
        // First non-empty transcript bubble by MIN(id).
        assert_eq!(meetings[0].first_transcript_text, "Later segment");

        // Update speaker profile propagates to segments.
        store.update_speaker_profile(sp_a, "Charles", "user", 9);
        let segs = store.segments_for_meeting(m_new);
        assert_eq!(segs[1].speaker_label, "Charles");
        assert_eq!(segs[1].speaker_color, Some(9));

        // Reassign segments by ids.
        store.reassign_segments_by_ids(&[s_late], Some(sp_a), "Charles", Some(9));
        let segs = store.segments_for_meeting(m_new);
        assert_eq!(segs[2].speaker_id, Some(sp_a));
        assert_eq!(segs[2].speaker_label, "Charles");

        // Delete speaker resets segments to Unknown speaker.
        store.delete_speaker(sp_a);
        let segs = store.segments_for_meeting(m_new);
        assert_eq!(segs[1].speaker_id, None);
        assert_eq!(segs[1].speaker_label, "Unknown speaker");

        // Delete segments removes specified ids.
        store.delete_segments(&[s_early, s_dup]);
        assert_eq!(store.segments_for_meeting(m_new).len(), 2);

        // Delete meeting removes meeting and its segments.
        store.delete_meeting(m_new);
        assert!(store.segments_for_meeting(m_new).is_empty());
        assert!(!store.meetings().iter().any(|m| m.id == m_new));
        assert!(store.meetings().iter().any(|m| m.id == m_old));
    }

    #[test]
    fn meetings_speaker_cte_ordering_and_dedup_parity() {
        let tmp = TempDb::new("speaker_cte_parity");
        let store = Store::open_at(&tmp.path);
        let space_id = store.spaces()[0].id;

        let m1 = store.create_meeting(space_id, None, "M1", 1700001000, "", 0, "", "");
        let m2 = store.create_meeting(space_id, None, "M2", 1700002000, "", 0, "", "");

        // Distinct speaker profiles including whitespace padding, blank name, and duplicate trimmed name.
        let sp_alice = store.create_speaker("  Alice  ", 1, &[], 1);
        let sp_bob = store.create_speaker("Bob", 2, &[], 1);
        let sp_alice_dup = store.create_speaker("Alice", 3, &[], 1);
        let sp_carol = store.create_speaker("Carol", 4, &[], 1);
        let sp_blank = store.create_speaker("   ", 5, &[], 1);

        // Meeting 1:
        // - Blank speaker appears earliest -> must be ignored.
        // - Untagged segment (speaker_id = None) -> must be ignored.
        // - Bob and Alice share start_ms = 2000; Bob has a lower segment id -> Bob before Alice.
        // - Alice also has a later segment at start_ms = 5000 (inserted earlier with lower id)
        //   to verify tie-breaking uses the id at MIN(start_ms), not MIN(id) across all timestamps.
        // - Duplicate "Alice" profile appears at start_ms = 2500 -> must be deduplicated.
        // - Carol appears earliest at start_ms = 1000 -> Carol first.
        store.add_segment_with_speaker(m1, SpeakerChannel::Desktop, Some(sp_blank), "   ", Some(5), 100, "blank");
        store.add_segment_with_speaker(m1, SpeakerChannel::Desktop, None, "Unknown speaker", None, 200, "untagged");
        store.add_segment_with_speaker(m1, SpeakerChannel::Desktop, Some(sp_alice), "  Alice  ", Some(1), 5000, "alice late");
        store.add_segment_with_speaker(m1, SpeakerChannel::Desktop, Some(sp_bob), "Bob", Some(2), 2000, "bob tie");
        store.add_segment_with_speaker(m1, SpeakerChannel::Desktop, Some(sp_alice), "  Alice  ", Some(1), 2000, "alice tie");
        store.add_segment_with_speaker(m1, SpeakerChannel::Desktop, Some(sp_alice_dup), "Alice", Some(3), 2500, "alice dup");
        store.add_segment_with_speaker(m1, SpeakerChannel::Desktop, Some(sp_carol), "Carol", Some(4), 1000, "carol first");

        // Meeting 2: reversed order (Alice before Bob) to verify per-meeting grouping.
        store.add_segment_with_speaker(m2, SpeakerChannel::Desktop, Some(sp_alice), "  Alice  ", Some(1), 500, "alice m2");
        store.add_segment_with_speaker(m2, SpeakerChannel::Desktop, Some(sp_bob), "Bob", Some(2), 1500, "bob m2");

        let meetings = store.meetings();
        let rec1 = meetings.iter().find(|m| m.id == m1).expect("m1");
        let rec2 = meetings.iter().find(|m| m.id == m2).expect("m2");

        assert_eq!(rec1.speaker_names, vec!["Carol", "Bob", "Alice"]);
        assert_eq!(rec2.speaker_names, vec!["Alice", "Bob"]);
    }

    #[cfg(unix)]
    fn with_temp_xdg_data_home<F: FnOnce(&Path)>(label: &str, f: F) {
        let _guard = crate::models::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let prev_xdg = std::env::var_os("XDG_DATA_HOME");
        let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp_root = std::env::temp_dir().join(format!(
            "komma_persist_perm_test_{}_{}_{}",
            label,
            std::process::id(),
            n
        ));
        let _ = std::fs::remove_dir_all(&tmp_root);
        std::fs::create_dir_all(&tmp_root).expect("create temp XDG_DATA_HOME");
        // SAFETY: serialized by TEST_ENV_LOCK across all tests modifying XDG_DATA_HOME.
        unsafe {
            std::env::set_var("XDG_DATA_HOME", &tmp_root);
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&tmp_root)));
        unsafe {
            match prev_xdg {
                Some(v) => std::env::set_var("XDG_DATA_HOME", v),
                None => std::env::remove_var("XDG_DATA_HOME"),
            }
        }
        let _ = std::fs::remove_dir_all(&tmp_root);
        if let Err(payload) = result {
            std::panic::resume_unwind(payload);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn open_default_creates_owner_only_dir_and_db_permissions() {
        use std::os::unix::fs::PermissionsExt;

        with_temp_xdg_data_home("fresh", |xdg_root| {
            let store = Store::open_default();
            let komma_dir = xdg_root.join("komma");
            let db_path = komma_dir.join("komma.db");

            let dir_mode = std::fs::metadata(&komma_dir)
                .expect("stat komma dir")
                .permissions()
                .mode()
                & 0o777;
            let db_mode = std::fs::metadata(&db_path)
                .expect("stat komma.db")
                .permissions()
                .mode()
                & 0o777;

            assert_eq!(dir_mode, 0o700, "komma dir should be 0700, got {dir_mode:o}");
            assert_eq!(db_mode, 0o600, "komma.db should be 0600, got {db_mode:o}");

            // Trigger a write so WAL/SHM sidecars are active and check their permissions if present.
            let _ = store.create_speaker("PermCheck", 0, &[], 1);
            for suffix in ["-wal", "-shm"] {
                let sidecar = komma_dir.join(format!("komma.db{suffix}"));
                if sidecar.exists() {
                    let sidecar_mode = std::fs::metadata(&sidecar)
                        .expect("stat sidecar")
                        .permissions()
                        .mode()
                        & 0o777;
                    assert_eq!(
                        sidecar_mode & 0o077,
                        0,
                        "{sidecar:?} should have no group/other bits, got {sidecar_mode:o}"
                    );
                }
            }
        });
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn open_default_tightens_existing_and_migrated_legacy_permissions() {
        use std::os::unix::fs::PermissionsExt;

        with_temp_xdg_data_home("legacy_tighten", |xdg_root| {
            // Simulate an older `blurb/` installation with world-readable 0755/0644 modes.
            let legacy_dir = xdg_root.join("blurb");
            std::fs::create_dir_all(&legacy_dir).expect("create legacy blurb dir");
            std::fs::set_permissions(&legacy_dir, std::fs::Permissions::from_mode(0o755))
                .expect("set legacy dir 0755");
            let legacy_db = legacy_dir.join("blurb.db");
            {
                let conn = rusqlite::Connection::open(&legacy_db).expect("create legacy db");
                conn.execute_batch("CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);")
                    .expect("init legacy db");
            }
            std::fs::set_permissions(&legacy_db, std::fs::Permissions::from_mode(0o644))
                .expect("set legacy db 0644");

            let _store = Store::open_default();

            let komma_dir = xdg_root.join("komma");
            let db_path = komma_dir.join("komma.db");
            let dir_mode = std::fs::metadata(&komma_dir)
                .expect("stat komma dir")
                .permissions()
                .mode()
                & 0o777;
            let db_mode = std::fs::metadata(&db_path)
                .expect("stat komma.db")
                .permissions()
                .mode()
                & 0o777;

            assert_eq!(dir_mode, 0o700, "migrated komma dir should be tightened to 0700");
            assert_eq!(db_mode, 0o600, "migrated komma.db should be tightened to 0600");
            for suffix in ["-wal", "-shm"] {
                let sidecar = komma_dir.join(format!("komma.db{suffix}"));
                if sidecar.exists() {
                    let mode = std::fs::metadata(&sidecar)
                        .expect("stat sidecar")
                        .permissions()
                        .mode()
                        & 0o777;
                    assert_eq!(mode, 0o600, "sidecar {sidecar:?} should be 0600");
                }
            }
        });
    }

    #[cfg(unix)]
    #[test]
    fn open_at_tightens_existing_db_and_sidecars_to_0600() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = TempDb::new("tighten_open_at");
        {
            let conn = rusqlite::Connection::open(&tmp.path).expect("create db");
            conn.execute_batch("PRAGMA journal_mode = WAL; CREATE TABLE t (x INT); INSERT INTO t VALUES (1);")
                .expect("seed db");
        }
        std::fs::set_permissions(&tmp.path, std::fs::Permissions::from_mode(0o644))
            .expect("set db 0644");
        for suffix in ["-wal", "-shm"] {
            let p = tmp.dir.join(format!("komma.db{suffix}"));
            if p.exists() {
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644))
                    .expect("set sidecar 0644");
            }
        }

        let _store = Store::open_at(&tmp.path);
        let db_mode = std::fs::metadata(&tmp.path)
            .expect("stat db")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(db_mode, 0o600);
        for suffix in ["-wal", "-shm"] {
            let p = tmp.dir.join(format!("komma.db{suffix}"));
            if p.exists() {
                let mode = std::fs::metadata(&p)
                    .expect("stat sidecar")
                    .permissions()
                    .mode()
                    & 0o777;
                assert_eq!(mode, 0o600);
            }
        }
    }
}
