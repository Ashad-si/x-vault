//! Launcher: spawn the game executable, track the running process, update
//! the "Running" state, and record playtime when the game exits.
//!
//! One game runs at a time per game id. Playtime is measured from spawn to
//! exit and handed back by `poll_exited`, which the app calls from a
//! background task; the library is updated by the caller, keeping this
//! module free of database access.

use crate::error::{AppError, AppResult};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::process::{Child, Command};

pub struct RunningGame {
    pub game_id: String,
    pub started_at: Instant,
    child: Child,
}

pub struct Launcher {
    running: HashMap<String, RunningGame>,
}

impl Launcher {
    pub fn new() -> Self {
        Self {
            running: HashMap::new(),
        }
    }

    pub fn is_running(&self, game_id: &str) -> bool {
        self.running.contains_key(game_id)
    }

    pub fn running_games(&self) -> Vec<String> {
        self.running.keys().cloned().collect()
    }

    /// Spawn the game's executable. Returns an error if the game is already
    /// running or the executable is missing.
    pub async fn launch(&mut self, game_id: &str, install_dir: &PathBuf, executable: &str) -> AppResult<()> {
        if self.running.contains_key(game_id) {
            return Err(AppError::Launch(format!("{game_id} is already running")));
        }
        let exe_path = install_dir.join(executable);
        if !exe_path.exists() {
            return Err(AppError::Launch(format!(
                "executable not found: {}",
                exe_path.display()
            )));
        }
        let child = Command::new(&exe_path)
            .current_dir(install_dir)
            .spawn()
            .map_err(|e| AppError::Launch(e.to_string()))?;
        self.running.insert(
            game_id.to_string(),
            RunningGame {
                game_id: game_id.to_string(),
                started_at: Instant::now(),
                child,
            },
        );
        Ok(())
    }

    /// Kill a running game.
    pub async fn stop(&mut self, game_id: &str) -> AppResult<()> {
        let mut game = self
            .running
            .remove(game_id)
            .ok_or_else(|| AppError::NotFound(format!("{game_id} is not running")))?;
        game.child
            .kill()
            .await
            .map_err(|e| AppError::Launch(e.to_string()))?;
        Ok(())
    }

    /// Check every running game; return the ones that exited, with their
    /// playtime. Call this every few seconds from a background task.
    pub async fn poll_exited(&mut self) -> Vec<(String, Duration)> {
        let mut exited = Vec::new();
        let mut ids: Vec<String> = self.running.keys().cloned().collect();
        ids.retain(|id| {
            let game = self.running.get_mut(id).unwrap();
            match game.child.try_wait() {
                Ok(Some(_status)) => true,
                _ => false,
            }
        });
        for id in ids {
            if let Some(game) = self.running.remove(&id) {
                exited.push((game.game_id, game.started_at.elapsed()));
            }
        }
        exited
    }
}

impl Default for Launcher {
    fn default() -> Self {
        Self::new()
    }
}
