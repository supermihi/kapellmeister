//! Test-instance harness. An instance is a directory `testdata/<name>/` with
//!
//! - `instance.yaml`: the user truth (owned releases) + projection settings
//! - `snapshot/`: the MB subgraph fetched for it (committed, refreshed by
//!   `fetch` only on purpose)
//!
//! The database built from it lives in `target/instances/<name>/km.sqlite`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use kapellmeister::project::{self, Settings};
use kapellmeister::snapshot::{Manifest, Snapshot};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct InstanceFile {
    pub releases: Vec<ReleaseEntry>,
    #[serde(default)]
    pub settings: Settings,
}

#[derive(Debug, Deserialize)]
pub struct ReleaseEntry {
    pub mbid: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub why: Option<String>,
    /// Test-data shortcut: only these discs are owned; the others are treated
    /// as if they did not exist.
    #[serde(default)]
    pub media: Option<Vec<i32>>,
}

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

pub struct Instance {
    pub name: String,
    pub dir: PathBuf,
}

impl Instance {
    pub fn new(name: &str) -> Self {
        Self { name: name.to_string(), dir: workspace_root().join("testdata").join(name) }
    }

    pub fn file(&self) -> Result<InstanceFile> {
        let p = self.dir.join("instance.yaml");
        let text = fs::read_to_string(&p).with_context(|| format!("reading {}", p.display()))?;
        serde_yaml::from_str(&text).with_context(|| format!("parsing {}", p.display()))
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot::new(self.dir.join("snapshot"))
    }

    pub fn default_db(&self) -> PathBuf {
        workspace_root().join("target/instances").join(&self.name).join("km.sqlite")
    }

    /// Resolve the instance to owned track MBIDs and fetch the snapshot.
    pub fn fetch(&self, database_url: &str) -> Result<Manifest> {
        let file = self.file()?;
        let mut client = kapellmeister::fetch::connect(database_url)?;
        let mut owned = Vec::new();
        for entry in &file.releases {
            let rows = client.query(
                "SELECT t.gid::text
                   FROM musicbrainz.release r
                   JOIN musicbrainz.medium m ON m.release = r.id
                   JOIN musicbrainz.track t ON t.medium = m.id
                  WHERE r.gid = $1::text::uuid
                    AND ($2::int[] IS NULL OR m.position = ANY($2))
                  ORDER BY m.position, t.position",
                &[&entry.mbid, &entry.media],
            )?;
            if rows.is_empty() {
                bail!(
                    "release {} ({}) not found, or no tracks on media {:?}",
                    entry.mbid,
                    entry.title.as_deref().unwrap_or("?"),
                    entry.media
                );
            }
            owned.extend(rows.iter().map(|r| r.get::<_, String>(0)));
        }
        kapellmeister::fetch::fetch(&mut client, &owned, &self.snapshot())
    }

    /// Rebuild the database from scratch from the committed snapshot.
    pub fn rebuild(&self, db: &Path) -> Result<project::Stats> {
        let file = self.file()?;
        project::project(&self.snapshot(), &file.settings, db)
    }
}
