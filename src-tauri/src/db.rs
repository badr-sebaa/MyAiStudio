use crate::error::{AppError, AppResult};
use rusqlite::Connection;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

/// Connexion SQLite partagée (accès court et sérialisé : idéal pour une appli de bureau).
pub struct Db {
    conn: Mutex<Connection>,
}

const MIGRATIONS: &[&str] = &[
    // v1 — schéma initial
    r#"
    CREATE TABLE IF NOT EXISTS settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS secrets (
        name       TEXT PRIMARY KEY,
        nonce      BLOB NOT NULL,
        data       BLOB NOT NULL,
        updated_at INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS prompts (
        kind       TEXT PRIMARY KEY,
        content    TEXT NOT NULL,
        updated_at INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS styles (
        id              TEXT PRIMARY KEY,
        name            TEXT NOT NULL,
        description     TEXT NOT NULL DEFAULT '',
        instructions    TEXT NOT NULL DEFAULT '',
        analysis        TEXT NOT NULL DEFAULT '',
        references_json TEXT NOT NULL DEFAULT '[]',
        overrides_json  TEXT NOT NULL DEFAULT '{}',
        created_at      INTEGER NOT NULL,
        updated_at      INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS projects (
        id             TEXT PRIMARY KEY,
        style_id       TEXT,
        title          TEXT NOT NULL,
        topic          TEXT NOT NULL,
        status         TEXT NOT NULL,
        approved       INTEGER NOT NULL DEFAULT 0,
        config_json    TEXT NOT NULL,
        script_json    TEXT,
        metadata_json  TEXT,
        dir            TEXT NOT NULL,
        output_path    TEXT,
        thumbnail_path TEXT,
        duration       REAL,
        error          TEXT,
        created_at     INTEGER NOT NULL,
        updated_at     INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS project_steps (
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        step       TEXT NOT NULL,
        status     TEXT NOT NULL,
        progress   REAL NOT NULL DEFAULT 0,
        message    TEXT,
        updated_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, step)
    );
    CREATE TABLE IF NOT EXISTS scenes (
        project_id     TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        idx            INTEGER NOT NULL,
        narration      TEXT NOT NULL,
        visual_prompt  TEXT NOT NULL DEFAULT '',
        search_query   TEXT NOT NULL DEFAULT '',
        on_screen_text TEXT NOT NULL DEFAULT '',
        audio_path     TEXT,
        audio_duration REAL,
        alignment_json TEXT,
        visual_path    TEXT,
        visual_kind    TEXT,
        voice_account  TEXT,
        status         TEXT NOT NULL DEFAULT 'pending',
        error          TEXT,
        PRIMARY KEY (project_id, idx)
    );
    CREATE TABLE IF NOT EXISTS project_logs (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        ts         INTEGER NOT NULL,
        level      TEXT NOT NULL,
        message    TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_logs_project ON project_logs(project_id, id);
    CREATE TABLE IF NOT EXISTS eleven_accounts (
        id              TEXT PRIMARY KEY,
        label           TEXT NOT NULL,
        email           TEXT NOT NULL DEFAULT '',
        priority        INTEGER NOT NULL,
        enabled         INTEGER NOT NULL DEFAULT 1,
        status          TEXT NOT NULL DEFAULT 'unknown',
        tier            TEXT,
        character_count INTEGER NOT NULL DEFAULT 0,
        character_limit INTEGER NOT NULL DEFAULT 0,
        reset_at        INTEGER,
        last_error      TEXT,
        last_checked_at INTEGER,
        created_at      INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS social_accounts (
        id               TEXT PRIMARY KEY,
        platform         TEXT NOT NULL,
        display_name     TEXT NOT NULL,
        external_id      TEXT NOT NULL,
        meta_json        TEXT NOT NULL DEFAULT '{}',
        token_expires_at INTEGER,
        status           TEXT NOT NULL DEFAULT 'ok',
        created_at       INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS posts (
        id            TEXT PRIMARY KEY,
        project_id    TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        account_id    TEXT NOT NULL REFERENCES social_accounts(id) ON DELETE CASCADE,
        platform      TEXT NOT NULL,
        title         TEXT NOT NULL,
        caption       TEXT NOT NULL,
        hashtags_json TEXT NOT NULL DEFAULT '[]',
        options_json  TEXT NOT NULL DEFAULT '{}',
        scheduled_at  INTEGER NOT NULL,
        status        TEXT NOT NULL,
        external_id   TEXT,
        external_url  TEXT,
        error         TEXT,
        attempts      INTEGER NOT NULL DEFAULT 0,
        created_at    INTEGER NOT NULL,
        updated_at    INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_posts_status ON posts(status, scheduled_at);
    "#,
    // v2 — Studio : conversation avec l'IA et vidéos approuvées après l'aperçu
    r#"
    ALTER TABLE projects ADD COLUMN video_approved_at INTEGER;
    CREATE TABLE IF NOT EXISTS chat_messages (
        id               INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id       TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        role             TEXT NOT NULL,
        content          TEXT NOT NULL,
        attachments_json TEXT NOT NULL DEFAULT '[]',
        plan_json        TEXT,
        created_at       INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_chat_project ON chat_messages(project_id, id);
    -- Les vidéos terminées avec l'ancienne interface restent accessibles dans le Dashboard.
    UPDATE projects SET video_approved_at = updated_at WHERE status = 'done' AND output_path IS NOT NULL;
    "#,
];

impl Db {
    pub fn open(path: &Path) -> AppResult<Self> {
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    #[cfg(test)]
    pub fn memory() -> AppResult<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> AppResult<Self> {
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA synchronous=NORMAL;")?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        for (i, sql) in MIGRATIONS.iter().enumerate() {
            let target = (i + 1) as i64;
            if version < target {
                conn.execute_batch(sql)?;
                conn.execute_batch(&format!("PRAGMA user_version = {target};"))?;
            }
        }
        Ok(Db { conn: Mutex::new(conn) })
    }

    /// Exécute une closure avec la connexion (verrou relâché à la fin, jamais tenu pendant un `await`).
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> AppResult<T> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| AppError::Msg("Verrou de base de données corrompu".into()))?;
        Ok(f(&guard)?)
    }
}
