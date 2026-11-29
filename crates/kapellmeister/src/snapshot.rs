//! The snapshot: a frozen, raw copy of the MusicBrainz subgraph reachable from
//! a collection. Ingestion stage 1 (`fetch`) writes it, stage 2 (`project`)
//! reads it. It is deliberately close to MB's own shape: no Kapellmeister
//! decisions are made here beyond *which* entities are included.
//!
//! Layout (one pretty-printed JSON file per entity, so diffs stay readable):
//!
//! ```text
//! <dir>/manifest.json            owned releases + mirror state
//! <dir>/release/<mbid>.json
//! <dir>/recording/<mbid>.json
//! <dir>/work/<mbid>.json
//! <dir>/artist/<mbid>.json
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const KINDS: [&str; 4] = ["release", "recording", "work", "artist"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    /// MB release MBIDs that are owned (always as a whole): the collection,
    /// in Kapellmeister's own user-truth format.
    pub owned_releases: Vec<String>,
    /// `replication_control.current_replication_sequence` of the mirror the
    /// snapshot was taken from.
    pub mb_replication_sequence: Option<i32>,
    /// Number of entity files per kind.
    pub counts: BTreeMap<String, usize>,
}

pub struct Snapshot {
    dir: PathBuf,
}

impl Snapshot {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Remove all previous content, so entities that dropped out of the
    /// collection do not linger.
    pub fn clear(&self) -> Result<()> {
        for kind in KINDS {
            let d = self.dir.join(kind);
            if d.exists() {
                fs::remove_dir_all(&d).with_context(|| format!("removing {}", d.display()))?;
            }
        }
        let m = self.dir.join("manifest.json");
        if m.exists() {
            fs::remove_file(&m)?;
        }
        Ok(())
    }

    pub fn write_entity(&self, kind: &str, mbid: &str, value: &Value) -> Result<()> {
        let d = self.dir.join(kind);
        fs::create_dir_all(&d)?;
        write_json(&d.join(format!("{mbid}.json")), value)
    }

    pub fn write_manifest(&self, manifest: &Manifest) -> Result<()> {
        fs::create_dir_all(&self.dir)?;
        write_json(&self.dir.join("manifest.json"), manifest)
    }

    pub fn manifest(&self) -> Result<Manifest> {
        let p = self.dir.join("manifest.json");
        let text = fs::read_to_string(&p).with_context(|| {
            format!(
                "reading {} (no snapshot yet? run `cargo harness fetch`)",
                p.display()
            )
        })?;
        Ok(serde_json::from_str(&text)?)
    }

    /// All entities of a kind, keyed by MBID.
    pub fn entities(&self, kind: &str) -> Result<BTreeMap<String, Value>> {
        let mut out = BTreeMap::new();
        let d = self.dir.join(kind);
        if !d.exists() {
            return Ok(out);
        }
        for entry in fs::read_dir(&d)? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "json") {
                let mbid = path.file_stem().unwrap().to_string_lossy().into_owned();
                let text = fs::read_to_string(&path)?;
                let value = serde_json::from_str(&text)
                    .with_context(|| format!("parsing {}", path.display()))?;
                out.insert(mbid, value);
            }
        }
        Ok(out)
    }
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}
