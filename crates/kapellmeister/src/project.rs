//! Ingestion stage 2: project a [`Snapshot`] into Kapellmeister's own model,
//! stored in SQLite. Deterministic: same snapshot + settings ⇒ same database.
//!
//! Iteration 0: stub. Creates the database and records what it was built
//! from; no entities yet.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::snapshot::{KINDS, Snapshot};

/// Projection parameters that are user preferences rather than data.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    /// Ranked alias locales for names, e.g. `["de", "en"]`.
    #[serde(default)]
    pub languages: Vec<String>,
}

#[derive(Debug)]
pub struct Stats {
    pub owned_releases: usize,
    pub snapshot_entities: usize,
}

pub fn project(snapshot: &Snapshot, settings: &Settings, db_path: &Path) -> Result<Stats> {
    let manifest = snapshot.manifest()?;
    let mut snapshot_entities = 0;
    for kind in KINDS {
        snapshot_entities += snapshot.entities(kind)?.len();
    }

    if db_path.exists() {
        fs::remove_file(db_path).with_context(|| format!("removing {}", db_path.display()))?;
    }
    if let Some(dir) = db_path.parent() {
        fs::create_dir_all(dir)?;
    }
    let conn = Connection::open(db_path)?;
    conn.execute_batch(
        "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )?;
    let mut put = conn.prepare("INSERT INTO meta (key, value) VALUES (?1, ?2)")?;
    put.execute(("schema", "iteration-0"))?;
    put.execute(("settings", serde_json::to_string(settings)?))?;
    put.execute(("snapshot_manifest", serde_json::to_string(&manifest)?))?;

    Ok(Stats { owned_releases: manifest.owned_releases.len(), snapshot_entities })
}
