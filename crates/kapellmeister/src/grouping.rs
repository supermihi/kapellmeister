//! Presentation of a query's matches (D41, D42): the tree of groups, ranking,
//! subsumption and hiding of indirect results. None of it affects what matches.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use kapellmeister_api::{
    AlbumRef, AlbumRow, ArtistRef, Entity, Group, GroupKey, Node, PerformanceRow, Pill, Query, ResultNode, Results, Row, WorkRow,
};

/// A matching performance.
pub struct Performance {
    pub row: PerformanceRow,
    /// Its root work.
    pub work: Option<WorkRow>,
    /// The albums that contain it.
    pub albums: Vec<String>,
    pub recordings: u32,
    /// The albums it borrows from.
    pub via: Vec<AlbumRef>,
}

/// A matching (direct) album, with the artists it is grouped under.
pub struct Album {
    pub id: String,
    pub composers: Vec<ArtistRef>,
    pub performers: Vec<ArtistRef>,
}

/// What a query matches.
pub struct Matches {
    pub performances: Vec<Performance>,
    pub albums: Vec<Album>,
    /// The direct albums and all albums containing a matching performance.
    pub album_rows: HashMap<String, AlbumRow>,
}

/// The performers a performance is grouped under, before leaving out pills:
/// the main ones or, if there are none, whoever is credited.
pub fn performers(p: &PerformanceRow) -> Vec<ArtistRef> {
    let main = p.performers();
    let artists = if main.is_empty() { p.artists(&[kapellmeister_api::Role::Credited]) } else { main };
    artists.into_iter().cloned().collect()
}

pub fn build(m: &Matches, query: &Query) -> Results {
    let shown = Tree::new(m, query, false).nodes();
    if !query.hide_indirect {
        return Results { nodes: shown, hidden: 0 };
    }
    let mut hidden = HashSet::new();
    collect_indirect(&shown, &mut hidden);
    Results { nodes: Tree::new(m, query, true).nodes(), hidden: hidden.len() as u32 }
}

/// The indirect albums and performances among `nodes`.
fn collect_indirect(nodes: &[Node], out: &mut HashSet<EntityId>) {
    for n in nodes {
        match n {
            Node::Group(g) => {
                if g.indirect {
                    out.insert(("album", g.key.pill().parts().1.to_string()));
                }
                collect_indirect(&g.nodes, out);
            }
            Node::Result(r) if !r.via.is_empty() => {
                out.insert(("performance", r.row.id().to_string()));
            }
            Node::Result(_) => {}
        }
    }
}

/// Kind and id of a counted entity.
type EntityId = (&'static str, String);

struct Tree<'a> {
    m: &'a Matches,
    query: &'a Query,
    hide: bool,
    direct: HashSet<&'a str>,
    /// The album pills; if there are any, only they are album keys.
    album_pills: HashSet<&'a str>,
    artist_pills: HashSet<&'a str>,
}

/// The results of one level: indices into the matches.
#[derive(Default)]
struct Items {
    performances: Vec<usize>,
    albums: Vec<usize>,
}

impl<'a> Tree<'a> {
    fn new(m: &'a Matches, query: &'a Query, hide: bool) -> Self {
        let pills = |kind: &str| query.pills.iter().map(Pill::parts).filter(|(k, _)| *k == kind).map(|(_, id)| id).collect();
        Self {
            m,
            query,
            hide,
            direct: m.albums.iter().map(|a| a.id.as_str()).collect(),
            album_pills: pills("album"),
            artist_pills: pills("artist"),
        }
    }

    fn nodes(&self) -> Vec<Node> {
        let mut items = Items { performances: (0..self.m.performances.len()).collect(), albums: (0..self.m.albums.len()).collect() };
        if self.hide {
            items.performances.retain(|i| self.m.performances[*i].via.is_empty());
        }
        if self.query.grouping.is_empty() {
            let subsumed = self.subsumed();
            items.performances.retain(|i| !subsumed.contains(i));
        }
        self.level(&self.query.grouping, items)
    }

    /// The performances that a matching album on which they are stands for.
    fn subsumed(&self) -> HashSet<usize> {
        let mut matching: HashMap<&str, u32> = HashMap::new();
        for p in &self.m.performances {
            for a in &p.albums {
                *matching.entry(a).or_default() += 1;
            }
        }
        let complete = |a: &str| matching.get(a).copied() == self.m.album_rows.get(a).map(|r| r.performances);
        let stands_for = |p: &Performance, a: &str| {
            self.direct.contains(a)
                && (!p.via.is_empty() || self.album_pills.contains(a) || (p.recordings == 1 && complete(a)))
        };
        let performances = self.m.performances.iter().enumerate();
        performances.filter(|(_, p)| p.albums.iter().any(|a| stands_for(p, a))).map(|(i, _)| i).collect()
    }

    /// The albums a performance is grouped under.
    fn album_keys(&self, p: &'a Performance) -> impl Iterator<Item = &'a String> {
        p.albums.iter().filter(|a| {
            (self.album_pills.is_empty() || self.album_pills.contains(a.as_str())) && (!self.hide || self.direct.contains(a.as_str()))
        })
    }

    fn artist_keys(&self, artists: Vec<ArtistRef>) -> Vec<Entity> {
        artists.into_iter().map(Entity::Artist).collect()
    }

    fn performer_keys(&self, mut artists: Vec<ArtistRef>) -> Vec<Entity> {
        artists.retain(|a| !self.artist_pills.contains(a.id.as_str()));
        self.artist_keys(artists)
    }

    fn performance_keys(&self, key: GroupKey, p: &'a Performance) -> Vec<Entity> {
        match key {
            GroupKey::Album => self.album_keys(p).map(|a| Entity::Album(self.m.album_rows[a].clone())).collect(),
            GroupKey::Work => p.work.iter().cloned().map(Entity::Work).collect(),
            GroupKey::Composer => self.artist_keys(p.row.composers().into_iter().cloned().collect()),
            GroupKey::Performer => self.performer_keys(performers(&p.row)),
        }
    }

    fn album_item_keys(&self, key: GroupKey, a: &Album) -> Vec<Entity> {
        match key {
            GroupKey::Album => vec![Entity::Album(self.m.album_rows[&a.id].clone())],
            GroupKey::Work => vec![],
            GroupKey::Composer => self.artist_keys(a.composers.clone()),
            GroupKey::Performer => self.performer_keys(a.performers.clone()),
        }
    }

    /// Groups by the first of `keys`, then the results without it.
    fn level(&self, keys: &[GroupKey], items: Items) -> Vec<Node> {
        let Some((&key, rest)) = keys.split_first() else { return self.flat(items) };
        let mut groups: BTreeMap<String, (Entity, Items)> = BTreeMap::new();
        let mut keyless = Items::default();
        for i in items.performances {
            let entities = self.performance_keys(key, &self.m.performances[i]);
            if entities.is_empty() {
                keyless.performances.push(i);
            }
            for e in entities {
                let (_, members) = groups.entry(e.pill().to_string()).or_insert_with(|| (e, Items::default()));
                members.performances.push(i);
            }
        }
        for i in items.albums {
            let entities = self.album_item_keys(key, &self.m.albums[i]);
            if entities.is_empty() {
                keyless.albums.push(i);
            }
            for e in entities {
                let (_, members) = groups.entry(e.pill().to_string()).or_insert_with(|| (e, Items::default()));
                // The header of an album group is the album itself.
                if key != GroupKey::Album {
                    members.albums.push(i);
                }
            }
        }
        let mut groups: Vec<Group> = groups
            .into_values()
            .map(|(entity, members)| Group {
                indirect: matches!(&entity, Entity::Album(a) if !self.direct.contains(a.id.as_str())),
                matches: members.performances.len() as u32,
                nodes: self.level(rest, members),
                key: entity,
            })
            .collect();
        groups.sort_by_cached_key(|g| (group_rank(g), sort_name(&g.key)));
        let mut nodes: Vec<Node> = groups.into_iter().map(Node::Group).collect();
        // An album shown as a header needs no row of its own.
        let mut headers = BTreeSet::new();
        album_headers(&nodes, &mut headers);
        keyless.albums.retain(|i| !headers.contains(&self.m.albums[*i].id));
        nodes.extend(self.flat(keyless));
        nodes
    }

    fn flat(&self, items: Items) -> Vec<Node> {
        let mut performances: Vec<&Performance> = items.performances.iter().map(|i| &self.m.performances[*i]).collect();
        performances.sort_by_cached_key(|p| {
            let composers: Vec<String> = p.row.composers().into_iter().map(|a| a.name.clone()).collect();
            (!p.via.is_empty(), composers, p.row.work.clone(), p.row.year, p.row.id.clone())
        });
        let mut albums: Vec<&AlbumRow> = items.albums.iter().map(|i| &self.m.album_rows[&self.m.albums[*i].id]).collect();
        albums.sort_by(|a, b| (&a.artist, a.year, &a.title).cmp(&(&b.artist, b.year, &b.title)));
        let node = |p: &&Performance| Node::Result(ResultNode { row: Row::Performance(p.row.clone()), via: p.via.clone() });
        let first_indirect = performances.partition_point(|p| p.via.is_empty());
        let (direct, indirect) = performances.split_at(first_indirect);
        let albums = albums.into_iter().map(|a| Node::Result(ResultNode { row: Row::Album(a.clone()), via: vec![] }));
        direct.iter().map(node).chain(albums).chain(indirect.iter().map(node)).collect()
    }
}

/// Lower is better: direct results, then albums that only contain direct ones
/// and borrowing performances, then albums that only contain those. Other
/// groups rank by their best member.
fn group_rank(g: &Group) -> u8 {
    let best = g.nodes.iter().map(|n| match n {
        Node::Group(g) => group_rank(g),
        Node::Result(r) => u8::from(!r.via.is_empty()),
    });
    match &g.key {
        Entity::Album(_) if !g.indirect => 0,
        Entity::Album(_) => 1 + best.min().unwrap_or(0),
        _ => best.min().unwrap_or(0),
    }
}

fn sort_name(e: &Entity) -> (String, Option<i32>, String, String) {
    let year = if let Entity::Album(a) = e { a.year } else { None };
    (e.by(&[]), year, e.name().to_string(), e.pill().to_string())
}

fn album_headers(nodes: &[Node], out: &mut BTreeSet<String>) {
    for n in nodes {
        if let Node::Group(g) = n {
            if let Entity::Album(a) = &g.key {
                out.insert(a.id.clone());
            }
            album_headers(&g.nodes, out);
        }
    }
}
