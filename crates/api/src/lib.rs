//! The Kapellmeister HTTP API (decisions D23): the request and response
//! types, shared by the server (`km serve`), its clients and tests.
//!
//! The endpoints are specified in `openapi.json` next to this crate's
//! manifest, generated from the server (`km openapi`) and the single source
//! of truth for the API. The doc comments of these types are its schema
//! descriptions.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[cfg(feature = "client")]
pub mod client;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum ResultType {
    Performance,
    Album,
    Work,
}

impl ResultType {
    pub const ALL: [ResultType; 3] = [ResultType::Performance, ResultType::Album, ResultType::Work];

    pub fn as_str(self) -> &'static str {
        match self {
            ResultType::Performance => "performance",
            ResultType::Album => "album",
            ResultType::Work => "work",
        }
    }
}

/// A constraint in the selection state: an artist or work, by MBID.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "kind", content = "id", rename_all = "lowercase")]
pub enum Pill {
    Artist(String),
    Work(String),
}

impl Pill {
    /// `("artist" | "work", mbid)`.
    pub fn parts(&self) -> (&'static str, &str) {
        match self {
            Pill::Artist(id) => ("artist", id),
            Pill::Work(id) => ("work", id),
        }
    }
}

impl FromStr for Pill {
    type Err = String;

    /// `artist:<mbid>` or `work:<mbid>`.
    fn from_str(s: &str) -> Result<Self, String> {
        match s.split_once(':') {
            Some(("artist", id)) => Ok(Pill::Artist(id.to_string())),
            Some(("work", id)) => Ok(Pill::Work(id.to_string())),
            _ => Err(format!("pill must be `artist:<mbid>` or `work:<mbid>`, got `{s}`")),
        }
    }
}

impl fmt::Display for Pill {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, id) = self.parts();
        write!(f, "{kind}:{id}")
    }
}

/// The selection state: everything a request needs. All fields are optional
/// in JSON, so `{}` is the empty query.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default)]
pub struct Query {
    /// Empty means all result types.
    pub result_types: Vec<ResultType>,
    pub pills: Vec<Pill>,
    /// Free-text term (text not turned into a pill).
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SuggestRequest {
    #[serde(default)]
    pub query: Query,
    /// The typed text.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ErrorBody {
    pub error: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Suggestion {
    pub pill: Pill,
    pub name: String,
}

// Response fields that are `Option`s are always sent (`null` if absent), so
// the spec marks them required (and nullable); request fields stay optional.

/// Summary of one result, tagged with its entity kind (`"type"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Row {
    Performance(PerformanceRow),
    Album(AlbumRow),
    Work(WorkRow),
}

impl Row {
    pub fn id(&self) -> &str {
        match self {
            Row::Performance(p) => &p.id,
            Row::Album(a) => &a.id,
            Row::Work(w) => &w.id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PerformanceRow {
    pub id: String,
    pub work: String,
    /// Key performers (soloist / conductor / ensemble), display names.
    pub performers: Vec<String>,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub year: Option<i32>,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub length_ms: Option<i64>,
    /// Titles of the albums the performance is owned on.
    pub owned_on: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AlbumRow {
    pub id: String,
    pub title: String,
    pub artist: String,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub year: Option<i32>,
    /// Set when the album is owned only as part of a box set.
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub owned_via: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct WorkRow {
    pub id: String,
    pub title: String,
    pub composer: String,
}

/// An artist: its display name (D8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ArtistDetail {
    pub id: String,
    pub name: String,
}

/// A work: its display name (D8). Any work in the collection's data, not
/// only those that are result rows; the contents of a work (its expander)
/// are not defined yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct WorkDetail {
    pub id: String,
    pub name: String,
}

/// A performance: its summary, its recordings (once each, however many
/// copies are owned) and the albums it is owned on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PerformanceDetail {
    pub summary: PerformanceRow,
    pub recordings: Vec<PerformanceRecording>,
    pub owned_on: Vec<OwnedCopy>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PerformanceRecording {
    /// Its work's name relative to the performance's work ("I. Allegro ma
    /// non tanto", D21); the recording name if it has no work.
    pub title: String,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub length_ms: Option<i64>,
}

/// An album: its summary and the tracklist of its earliest owned product (D10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AlbumDetail {
    pub summary: AlbumRow,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Track {
    pub position: TrackPosition,
    /// As printed on the album.
    pub title: String,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub length_ms: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TrackPosition {
    pub disc: i32,
    pub position: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct OwnedCopy {
    pub album: String,
    pub tracks: Vec<TrackPosition>,
}

impl OwnedCopy {
    /// Track positions as consecutive ranges per disc: "5-2–4, 6-1".
    pub fn track_ranges(&self) -> String {
        let mut ranges: Vec<(i32, i32, i32)> = vec![];
        for t in &self.tracks {
            match ranges.last_mut() {
                Some((disc, _, end)) if *disc == t.disc && *end + 1 == t.position => *end = t.position,
                _ => ranges.push((t.disc, t.position, t.position)),
            }
        }
        ranges
            .iter()
            .map(|(d, a, b)| if a == b { format!("{d}-{a}") } else { format!("{d}-{a}–{b}") })
            .collect::<Vec<_>>()
            .join(", ")
    }
}
