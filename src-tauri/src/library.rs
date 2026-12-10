//! Library: SQLite models for installed games, playtime, and last played.
//!
//! One table, one job: remember what is installed, where, and how long it
//! has been played. Downloads are tracked by the torrent engine, not here.

use crate::error::AppResult;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct InstalledGame {
    pub game_id: String,
    pub title: String,
    pub version: String,
    pub install_path: String,
    pub size_bytes: u64,
    pub playtime_seconds: u64,
    /// RFC 3339 timestamp of the last launch, if any.
    pub last_played: Option<String>,
    /// RFC 3339 timestamp of the install.
    pub installed_at: String,
}

pub struct LibraryDb {
    conn: Connection,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS installed_games (
    game_id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    version TEXT NOT NULL,
    install_path TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    playtime_seconds INTEGER NOT NULL DEFAULT 0,
    last_played TEXT,
    installed_at TEXT NOT NULL
);
";

impl LibraryDb {
    pub fn open(path: &std::path::Path) -> AppResult<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn })
    }

    /// In-memory database for tests.
    pub fn open_in_memory() -> AppResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn })
    }

    pub fn upsert_installed(&self, game: &InstalledGame) -> AppResult<()> {
        self.conn.execute(
            "INSERT INTO installed_games
                (game_id, title, version, install_path, size_bytes, playtime_seconds, last_played, installed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(game_id) DO UPDATE SET
                title = excluded.title,
                version = excluded.version,
                install_path = excluded.install_path,
                size_bytes = excluded.size_bytes,
                installed_at = excluded.installed_at",
            params![
                game.game_id,
                game.title,
                game.version,
                game.install_path,
                game.size_bytes,
                game.playtime_seconds,
                game.last_played,
                game.installed_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_installed(&self) -> AppResult<Vec<InstalledGame>> {
        let mut stmt = self.conn.prepare(
            "SELECT game_id, title, version, install_path, size_bytes,
                    playtime_seconds, last_played, installed_at
             FROM installed_games ORDER BY title ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(InstalledGame {
                game_id: row.get(0)?,
                title: row.get(1)?,
                version: row.get(2)?,
                install_path: row.get(3)?,
                size_bytes: row.get(4)?,
                playtime_seconds: row.get(5)?,
                last_played: row.get(6)?,
                installed_at: row.get(7)?,
            })
        })?;
        let mut games = Vec::new();
        for row in rows {
            games.push(row?);
        }
        Ok(games)
    }

    pub fn get(&self, game_id: &str) -> AppResult<Option<InstalledGame>> {
        let mut stmt = self.conn.prepare(
            "SELECT game_id, title, version, install_path, size_bytes,
                    playtime_seconds, last_played, installed_at
             FROM installed_games WHERE game_id = ?1",
        )?;
        let mut rows = stmt.query_map(params![game_id], |row| {
            Ok(InstalledGame {
                game_id: row.get(0)?,
                title: row.get(1)?,
                version: row.get(2)?,
                install_path: row.get(3)?,
                size_bytes: row.get(4)?,
                playtime_seconds: row.get(5)?,
                last_played: row.get(6)?,
                installed_at: row.get(7)?,
            })
        })?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn remove(&self, game_id: &str) -> AppResult<()> {
        self.conn
            .execute("DELETE FROM installed_games WHERE game_id = ?1", params![game_id])?;
        Ok(())
    }

    pub fn add_playtime(&self, game_id: &str, seconds: u64) -> AppResult<()> {
        self.conn.execute(
            "UPDATE installed_games SET playtime_seconds = playtime_seconds + ?1 WHERE game_id = ?2",
            params![seconds, game_id],
        )?;
        Ok(())
    }

    pub fn set_last_played(&self, game_id: &str, when: &str) -> AppResult<()> {
        self.conn.execute(
            "UPDATE installed_games SET last_played = ?1 WHERE game_id = ?2",
            params![when, game_id],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> InstalledGame {
        InstalledGame {
            game_id: "openttd".into(),
            title: "OpenTTD".into(),
            version: "14.1".into(),
            install_path: "C:\\Games\\X Vault\\openttd".into(),
            size_bytes: 42_000_000,
            playtime_seconds: 0,
            last_played: None,
            installed_at: "2026-12-09T00:00:00Z".into(),
        }
    }

    #[test]
    fn insert_and_list() {
        let db = LibraryDb::open_in_memory().unwrap();
        db.upsert_installed(&sample()).unwrap();
        let games = db.list_installed().unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].game_id, "openttd");
    }

    #[test]
    fn upsert_updates_version_without_losing_playtime() {
        let db = LibraryDb::open_in_memory().unwrap();
        db.upsert_installed(&sample()).unwrap();
        db.add_playtime("openttd", 3600).unwrap();
        let mut updated = sample();
        updated.version = "15.0".into();
        db.upsert_installed(&updated).unwrap();
        let game = db.get("openttd").unwrap().unwrap();
        assert_eq!(game.version, "15.0");
        assert_eq!(game.playtime_seconds, 3600);
    }

    #[test]
    fn playtime_accumulates_and_last_played_sets() {
        let db = LibraryDb::open_in_memory().unwrap();
        db.upsert_installed(&sample()).unwrap();
        db.add_playtime("openttd", 120).unwrap();
        db.add_playtime("openttd", 180).unwrap();
        db.set_last_played("openttd", "2026-12-09T12:00:00Z").unwrap();
        let game = db.get("openttd").unwrap().unwrap();
        assert_eq!(game.playtime_seconds, 300);
        assert_eq!(game.last_played.as_deref(), Some("2026-12-09T12:00:00Z"));
    }

    #[test]
    fn remove_deletes() {
        let db = LibraryDb::open_in_memory().unwrap();
        db.upsert_installed(&sample()).unwrap();
        db.remove("openttd").unwrap();
        assert!(db.get("openttd").unwrap().is_none());
        assert!(db.list_installed().unwrap().is_empty());
    }

    #[test]
    fn get_missing_returns_none() {
        let db = LibraryDb::open_in_memory().unwrap();
        assert!(db.get("nope").unwrap().is_none());
    }
}
