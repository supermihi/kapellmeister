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
    /// The search field's text: words not turned into pills. Every word
    /// (run of letters and digits) acts as a pill for any entity with a name
    /// containing a word that starts with it, or matches the result's own
    /// name (search model rule 8, D29). A word of digits only must match a
    /// whole word. Suggestions complete its trailing words.
    pub text: Option<String>,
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
    /// The work's composers, for telling works apart; empty for artists.
    pub composers: Vec<ArtistRef>,
    /// The query text once the pill is picked: the text without the trailing
    /// words this suggestion matched (and separators before them). The other
    /// words stay free text.
    pub remaining_text: String,
}

/// An artist by id, with its display name (D8).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ArtistRef {
    pub id: String,
    pub name: String,
}

/// Kapellmeister's closed set of credit roles (D13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Composer,
    Lyricist,
    Conductor,
    Ensemble,
    Soloist,
    Performer,
    /// A performer of a recording who is neither in its artist credit nor a
    /// member of a group in it (a guest, session player or sideman, D32).
    Side,
    /// Named in the artist credit of a recording or album.
    Credited,
}

impl Role {
    pub const ALL: [Role; 8] = [
        Role::Composer,
        Role::Lyricist,
        Role::Conductor,
        Role::Ensemble,
        Role::Soloist,
        Role::Performer,
        Role::Side,
        Role::Credited,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Composer => "composer",
            Role::Lyricist => "lyricist",
            Role::Conductor => "conductor",
            Role::Ensemble => "ensemble",
            Role::Soloist => "soloist",
            Role::Performer => "performer",
            Role::Side => "side",
            Role::Credited => "credited",
        }
    }
}

impl FromStr for Role {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        Role::ALL.into_iter().find(|r| r.as_str() == s).ok_or_else(|| format!("unknown role `{s}`"))
    }
}

/// An artist credited in a role. An artist with several roles has one
/// credit per role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Credit {
    pub artist: ArtistRef,
    pub role: Role,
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
    /// The work's display name; the first recording's name if it has no work.
    pub work: String,
    /// Everyone the performance credits (D13, D15), composers included, in
    /// display order (D32): main performers in artist-credit order, then side
    /// performers, then composers and lyricists. The client chooses whom to
    /// show.
    pub credits: Vec<Credit>,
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
    pub composers: Vec<ArtistRef>,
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

/// Display helpers for clients: which credits to show is a client concern.
impl PerformanceRow {
    /// Artists credited in any of `roles`, ordered by `roles` first, each once.
    pub fn artists(&self, roles: &[Role]) -> Vec<&ArtistRef> {
        let mut out: Vec<&ArtistRef> = vec![];
        for role in roles {
            for c in self.credits.iter().filter(|c| c.role == *role) {
                if !out.iter().any(|a| a.id == c.artist.id) {
                    out.push(&c.artist);
                }
            }
        }
        out
    }

    pub fn composers(&self) -> Vec<&ArtistRef> {
        self.artists(&[Role::Composer])
    }

    /// "Composer: work", leaving out composers that are `pills`.
    pub fn title(&self, pills: &[Pill]) -> String {
        let composers = without_pills(self.composers(), pills);
        if composers.is_empty() { self.work.clone() } else { format!("{}: {}", names(&composers, ", "), self.work) }
    }

    /// The main performers (D32), in the server's order (artist-credit
    /// order), each once. Leaves out side performers and artists that are only
    /// credited as well as composer or lyricist (classical artist credits
    /// often name the composer).
    pub fn performers(&self) -> Vec<&ArtistRef> {
        let writers = self.artists(&[Role::Composer, Role::Lyricist]);
        let performs = |a: &ArtistRef| {
            self.credits.iter().any(|c| {
                c.artist.id == a.id && matches!(c.role, Role::Conductor | Role::Ensemble | Role::Soloist | Role::Performer)
            })
        };
        let mut out: Vec<&ArtistRef> = vec![];
        for c in &self.credits {
            let main = match c.role {
                Role::Composer | Role::Lyricist | Role::Side => false,
                Role::Credited => !writers.iter().any(|w| w.id == c.artist.id) || performs(&c.artist),
                Role::Conductor | Role::Ensemble | Role::Soloist | Role::Performer => true,
            };
            if main && !out.iter().any(|o| o.id == c.artist.id) {
                out.push(&c.artist);
            }
        }
        out
    }

    /// The side performers (D32): guests, session players, sidemen, in the
    /// server's order, each once.
    pub fn side_performers(&self) -> Vec<&ArtistRef> {
        self.artists(&[Role::Side])
    }
}

/// `artists` minus those that are pills of the query, for clients that do not
/// repeat what the search field already shows.
pub fn without_pills<'a>(artists: impl IntoIterator<Item = &'a ArtistRef>, pills: &[Pill]) -> Vec<&'a ArtistRef> {
    artists.into_iter().filter(|a| !pills.iter().any(|p| matches!(p, Pill::Artist(id) if *id == a.id))).collect()
}

/// Names joined with `sep`.
pub fn names(artists: &[&ArtistRef], sep: &str) -> String {
    artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(sep)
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
