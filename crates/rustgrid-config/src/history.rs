//! The query editor's run history: `query-history.jsonl`, one JSON object per line, oldest first.
//!
//! Appending a line keeps a run cheap however long the history is. Unknown or damaged lines are
//! skipped when reading, so the format can grow fields without a migration.

use std::fs;
use std::io::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{ConfigResult, ConfigStore};

const HISTORY_FILE: &str = "query-history.jsonl";
/// The newest runs kept.
const HISTORY_LIMIT: usize = 1000;
/// Past this size the next append drops everything older than [`HISTORY_LIMIT`] runs.
const HISTORY_COMPACT_BYTES: u64 = 4 << 20;
/// A longer script (a pasted dump) is not recorded: half a script must never be offered to run.
const HISTORY_SQL_BYTES: usize = 64 << 10;

/// One run of the query editor.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QueryHistoryEntry {
    /// When the run started, in milliseconds since the Unix epoch.
    pub at: i64,
    /// The connection profile's id; empty for a group query.
    pub connection_id: String,
    /// The connection's (or group's) name at the time.
    pub connection: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub database: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub sql: String,
    pub elapsed_ms: u64,
    /// The first error the run reported.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl ConfigStore {
    pub fn query_history_path(&self) -> PathBuf {
        self.root().join(HISTORY_FILE)
    }

    /// Record one run. Returns `false` when it is deliberately not kept: an oversized script, or
    /// one that carries a password (the history is plain text, unlike `secrets.json`).
    pub fn append_query_history(&self, entry: &QueryHistoryEntry) -> ConfigResult<bool> {
        if entry.sql.trim().is_empty()
            || entry.sql.len() > HISTORY_SQL_BYTES
            || mentions_credentials(&entry.sql)
        {
            return Ok(false);
        }
        fs::create_dir_all(self.root())?;
        let path = self.query_history_path();
        if fs::metadata(&path).is_ok_and(|meta| meta.len() > HISTORY_COMPACT_BYTES) {
            self.compact_query_history()?;
        }
        let mut line = serde_json::to_string(entry)?;
        line.push('\n');
        private_file(fs::OpenOptions::new().create(true).append(true))
            .open(path)?
            .write_all(line.as_bytes())?;
        Ok(true)
    }

    /// The recorded runs, newest first. A run repeated back to back is listed once.
    pub fn load_query_history(&self) -> Vec<QueryHistoryEntry> {
        let Ok(bytes) = fs::read(self.query_history_path()) else {
            return Vec::new();
        };
        let mut entries: Vec<QueryHistoryEntry> = bytes
            .split(|byte| *byte == b'\n')
            .rev()
            .filter_map(|line| serde_json::from_slice(line).ok())
            .take(HISTORY_LIMIT)
            .collect();
        entries.dedup_by(|older, newer| {
            older.sql == newer.sql
                && older.connection_id == newer.connection_id
                && older.group_id == newer.group_id
                && older.database == newer.database
                && older.schema == newer.schema
        });
        entries
    }

    pub fn clear_query_history(&self) -> ConfigResult<()> {
        match fs::remove_file(self.query_history_path()) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }

    fn compact_query_history(&self) -> ConfigResult<()> {
        let mut contents = String::new();
        // The byte cap must also hold for few but large scripts, or every append would compact.
        let mut entries = self.load_query_history();
        let mut bytes = 0;
        entries.retain(|entry| {
            bytes += entry.sql.len() as u64;
            bytes < HISTORY_COMPACT_BYTES / 2
        });
        for entry in entries.iter().rev() {
            contents.push_str(&serde_json::to_string(entry)?);
            contents.push('\n');
        }
        let temporary = self.root().join(format!("{HISTORY_FILE}.tmp"));
        private_file(
            fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true),
        )
        .open(&temporary)?
        .write_all(contents.as_bytes())?;
        fs::rename(&temporary, self.query_history_path())?;
        Ok(())
    }
}

/// Only the user may read the history: statements often hold row data.
fn private_file(options: &mut fs::OpenOptions) -> &mut fs::OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(options, 0o600);
    options
}

/// Whether the statement seems to carry a credential: account DDL, `password = '...'`, a
/// SQLCipher key or a Redis login. Mentioning a column named `password` is not enough.
fn mentions_credentials(sql: &str) -> bool {
    let lower = sql.to_ascii_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let pair = |first: &str, second: &str| {
        words
            .windows(2)
            .any(|pair| pair[0] == first && pair[1].starts_with(second))
    };
    if pair("identified", "by")
        || pair("identified", "with")
        || pair("acl", "setuser")
        || pair("pragma", "key")
        || pair("pragma", "rekey")
        || lower.contains("requirepass")
        || lower.contains("masterauth")
        || lower
            .lines()
            .any(|line| line.trim_start().starts_with("auth "))
    {
        return true;
    }
    // `PASSWORD 'x'`, `password = N'x'`, `"pwd": "x"`, `PASSWORD('x')`.
    ["password", "passwd", "pwd"].iter().any(|word| {
        lower.match_indices(word).any(|(index, _)| {
            let rest = lower[index + word.len()..]
                .trim_start_matches(['"', '`', ']'])
                .trim_start()
                .trim_start_matches(['=', ':', '('])
                .trim_start();
            rest.starts_with(['\'', '"']) || rest.starts_with("n'")
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> ConfigStore {
        let root =
            std::env::temp_dir().join(format!("rustgrid-history-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        ConfigStore::with_root(root)
    }

    fn run(at: i64, sql: &str) -> QueryHistoryEntry {
        QueryHistoryEntry {
            at,
            connection_id: "c1".into(),
            connection: "shop".into(),
            sql: sql.into(),
            ..Default::default()
        }
    }

    #[test]
    fn runs_come_back_newest_first_and_repeats_once() {
        let store = store("order");
        assert!(store.load_query_history().is_empty());
        for (at, sql) in [(1, "SELECT 1"), (2, "SELECT\n'é'"), (3, "SELECT\n'é'")] {
            assert!(store.append_query_history(&run(at, sql)).unwrap());
        }
        // A line cut short by a crash is skipped; the rest still loads.
        fs::OpenOptions::new()
            .append(true)
            .open(store.query_history_path())
            .unwrap()
            .write_all(b"{\"at\":4,\"sq\n")
            .unwrap();
        let entries = store.load_query_history();
        assert_eq!(entries, [run(3, "SELECT\n'é'"), run(1, "SELECT 1")]);

        store.clear_query_history().unwrap();
        store.clear_query_history().unwrap();
        assert!(store.load_query_history().is_empty());
        fs::remove_dir_all(store.root()).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_can_read_it() {
        use std::os::unix::fs::PermissionsExt;
        let store = store("mode");
        store.append_query_history(&run(1, "SELECT 1")).unwrap();
        store.compact_query_history().unwrap();
        let mode = fs::metadata(store.query_history_path())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(store.load_query_history().len(), 1);
        fs::remove_dir_all(store.root()).unwrap();
    }

    #[test]
    fn a_large_history_is_compacted_to_its_newest_runs() {
        let store = store("compact");
        let filler = "x".repeat(HISTORY_SQL_BYTES - 100);
        for at in 0..80 {
            store
                .append_query_history(&run(at, &format!("SELECT {at} -- {filler}")))
                .unwrap();
        }
        let size = fs::metadata(store.query_history_path()).unwrap().len();
        assert!(size <= HISTORY_COMPACT_BYTES + HISTORY_SQL_BYTES as u64 * 2);
        assert_eq!(store.load_query_history()[0].at, 79);
        fs::remove_dir_all(store.root()).unwrap();
    }

    #[test]
    fn credentials_and_oversized_scripts_are_not_kept() {
        let store = store("secrets");
        for sql in [
            "CREATE USER a IDENTIFIED BY 'x'",
            "ALTER ROLE a WITH PASSWORD 'x'",
            "CREATE LOGIN a WITH PASSWORD = N'x'",
            "SET PASSWORD FOR a = PASSWORD('x')",
            "UPDATE users SET `password` = 'x'",
            "PRAGMA key = 'x'",
            "AUTH default secret",
            "CONFIG SET requirepass x",
            &"x".repeat(HISTORY_SQL_BYTES + 1),
            "  ",
        ] {
            assert!(!store.append_query_history(&run(1, sql)).unwrap(), "{sql}");
        }
        for sql in [
            "SELECT password, email FROM users",
            "SELECT * FROM t WHERE password IS NULL",
            "SELECT author FROM books",
        ] {
            assert!(store.append_query_history(&run(1, sql)).unwrap(), "{sql}");
        }
        fs::remove_dir_all(store.root()).unwrap();
    }
}
