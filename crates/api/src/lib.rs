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
pub mod outline;

/// What results can be grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum GroupKey {
    Album,
    Work,
    Composer,
    Performer,
}

/// A constraint in the selection state: an artist, work or album, by MBID.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "kind", content = "id", rename_all = "lowercase")]
pub enum Pill {
    Artist(String),
    Work(String),
    Album(String),
}

impl Pill {
    /// `("artist" | "work" | "album", mbid)`.
    pub fn parts(&self) -> (&'static str, &str) {
        match self {
            Pill::Artist(id) => ("artist", id),
            Pill::Work(id) => ("work", id),
            Pill::Album(id) => ("album", id),
        }
    }
}

impl FromStr for Pill {
    type Err = String;

    /// `artist:<mbid>`, `work:<mbid>` or `album:<mbid>`.
    fn from_str(s: &str) -> Result<Self, String> {
        match s.split_once(':') {
            Some(("artist", id)) => Ok(Pill::Artist(id.to_string())),
            Some(("work", id)) => Ok(Pill::Work(id.to_string())),
            Some(("album", id)) => Ok(Pill::Album(id.to_string())),
            _ => Err(format!("pill must be `artist:<mbid>`, `work:<mbid>` or `album:<mbid>`, got `{s}`")),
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
    pub pills: Vec<Pill>,
    /// The search field's text: words not turned into pills. Every word
    /// (run of letters and digits) acts as a pill for any entity (artist,
    /// work, album or performance) with a name containing a word that starts
    /// with it. A word of digits only must match a whole word. Suggestions
    /// complete its trailing words.
    pub text: Option<String>,
    /// The keys to group results by, outermost first, each at most once;
    /// empty for an ungrouped list. Within an album, results are in track
    /// order. No effect on suggestions.
    pub grouping: Vec<GroupKey>,
    /// Leave out indirect results: performances that match a word only by the
    /// title of an album, and albums that only contain matches. Never loses a
    /// direct result. No effect on suggestions.
    pub hide_indirect: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ErrorBody {
    pub error: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Suggestion {
    /// The entity that picking the suggestion makes a pill.
    pub entity: Entity,
    /// The query text once the pill is picked: the text without the trailing
    /// words this suggestion matched (and separators before them). The other
    /// words stay free text.
    pub remaining_text: String,
}

/// Summary of an entity that can be a pill or a group's key, tagged with its
/// kind (`"type"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Entity {
    Artist(ArtistRef),
    Work(WorkRow),
    Album(AlbumRow),
}

impl Entity {
    pub fn pill(&self) -> Pill {
        match self {
            Entity::Artist(a) => Pill::Artist(a.id.clone()),
            Entity::Work(w) => Pill::Work(w.id.clone()),
            Entity::Album(a) => Pill::Album(a.id.clone()),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Entity::Artist(a) => &a.name,
            Entity::Work(w) => &w.title,
            Entity::Album(a) => &a.title,
        }
    }

    /// What tells the entity apart from others of the same name: a work's
    /// composers (without those that are `pills`), an album's artist credit;
    /// empty for artists.
    pub fn by(&self, pills: &[Pill]) -> String {
        match self {
            Entity::Artist(_) => String::new(),
            Entity::Work(w) => names(&without_pills(&w.composers, pills), ", "),
            Entity::Album(a) => a.artist.clone(),
        }
    }
}

/// An artist by id, with its display name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ArtistRef {
    pub id: String,
    pub name: String,
}

/// Kapellmeister's closed set of credit roles.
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
    /// member of a group in it (a guest, session player or sideman).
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

/// The results of a query: a list of groups and results in display order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Results {
    pub nodes: Vec<Node>,
    /// How many distinct indirect performances and albums `hide_indirect`
    /// left out.
    pub hidden: u32,
}

impl Results {
    /// The rows of all results in display order, regardless of grouping; a
    /// result in several groups is repeated.
    pub fn rows(&self) -> Vec<&Row> {
        fn collect<'a>(nodes: &'a [Node], out: &mut Vec<&'a Row>) {
            for n in nodes {
                match n {
                    Node::Group(g) => collect(&g.nodes, out),
                    Node::Result(r) => out.push(&r.row),
                }
            }
        }
        let mut out = vec![];
        collect(&self.nodes, &mut out);
        out
    }
}

/// A group or a result, tagged (`"type"`). Results without a key are at the
/// end of their level, grouped by the remaining keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Node {
    Group(Group),
    Result(ResultNode),
}

/// The results with a common key. Groups may overlap: a result is in every
/// group it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Group {
    /// The key it was grouped by. Results without that key are the nodes of
    /// the level that are not groups by it.
    pub by: GroupKey,
    /// An album that is a result itself is not repeated among the nodes.
    pub key: Entity,
    /// Whether the key is an album that is not a result itself and only
    /// contains results. Does not depend on the enclosing groups.
    pub indirect: bool,
    /// The number of distinct matching performances in this group. For an
    /// album, "contains `matches` of `performances`".
    pub matches: u32,
    /// Empty for an album that is a result although none of its performances
    /// is.
    #[cfg_attr(feature = "openapi", schema(no_recursion))]
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ResultNode {
    pub row: Row,
    /// The albums that a performance matches some word by only because of
    /// their titles; empty for a direct result.
    pub via: Vec<AlbumRef>,
}

/// An album by id, with its title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AlbumRef {
    pub id: String,
    pub title: String,
}

/// Summary of one result, tagged with its entity kind (`"type"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Row {
    Performance(PerformanceRow),
    Album(AlbumRow),
}

impl Row {
    pub fn id(&self) -> &str {
        match self {
            Row::Performance(p) => &p.id,
            Row::Album(a) => &a.id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PerformanceRow {
    pub id: String,
    /// The work's display name; the first recording's name if it has no work.
    pub work: String,
    /// Everyone the performance credits, composers included, in
    /// display order: main performers in artist-credit order, then side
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
    /// How many performances the album contains.
    pub performances: u32,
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

/// An artist: its display name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ArtistDetail {
    pub id: String,
    pub name: String,
}

/// A work: its display name. Any work in the collection's data.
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
    /// non tanto"); the recording name if it has no work.
    pub title: String,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub length_ms: Option<i64>,
}

/// An album: its summary and the tracklist of its earliest owned product.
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
