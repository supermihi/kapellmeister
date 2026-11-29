//! Test-instance harness. An instance is a directory `testdata/<name>/` with
//!
//! - `instance.yaml`: the user truth (owned releases) + projection settings
//! - `snapshot/`: the MB subgraph fetched for it (committed, refreshed by
//!   `fetch` only on purpose)
//!
//! The database built from it lives in `target/instances/<name>/km.sqlite`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use kapellmeister::fetch::OwnedRelease;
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
    /// Test-data trim: only these discs are written to the snapshot; the
    /// release is still owned as a whole (decisions D4).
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

    /// Fetch the snapshot for the instance's owned releases.
    pub fn fetch(&self, database_url: &str) -> Result<Manifest> {
        let file = self.file()?;
        let mut client = kapellmeister::fetch::connect(database_url)?;
        let owned: Vec<OwnedRelease> = file
            .releases
            .iter()
            .map(|e| OwnedRelease { mbid: e.mbid.clone(), media: e.media.clone() })
            .collect();
        kapellmeister::fetch::fetch(&mut client, &owned, &self.snapshot())
    }

    /// Rebuild the database from scratch from the committed snapshot.
    pub fn rebuild(&self, db: &Path) -> Result<project::Stats> {
        let file = self.file()?;
        project::project(&self.snapshot(), &file.settings, db)
    }
}

/// For tests: rebuild the `mvp` instance into `target/instances/<db_name>/`
/// (an own path per test binary: they run in parallel) and serve it
/// in-process on a random port. Returns the database and the base URL.
pub fn serve_mvp(db_name: &str) -> (PathBuf, String) {
    let db = workspace_root().join("target/instances").join(db_name).join("km.sqlite");
    Instance::new("mvp").rebuild(&db).expect("rebuilding the mvp instance");
    let addr = kapellmeister::serve::spawn(&db, "127.0.0.1:0".parse().unwrap()).expect("starting the server");
    (db, format!("http://{addr}"))
}
