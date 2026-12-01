//! The result tree as lines, for clients that print it: headers, rows and
//! dividers before the results without a key.

use std::collections::HashSet;

use crate::{Entity, Group, GroupKey, Node, Pill, ResultNode, Results, Row};

#[derive(Debug, Clone)]
pub enum Item {
    /// The results that follow at this level do not have this key.
    Divider(GroupKey),
    Group(Group),
    Result(ResultNode),
}

#[derive(Debug, Clone)]
pub struct Line {
    pub item: Item,
    /// Identifies the line in the tree, also across queries.
    pub path: String,
    /// The path of the enclosing group.
    pub parent: Option<String>,
    /// The number of enclosing groups.
    pub depth: usize,
    /// The keys of the enclosing groups.
    pub within: Vec<Pill>,
}

impl Line {
    /// Kind and id of its entity, e.g. `performance:…`; `None` for dividers.
    pub fn entity(&self) -> Option<String> {
        match &self.item {
            Item::Divider(_) => None,
            Item::Group(g) => Some(g.key.pill().to_string()),
            Item::Result(r) => Some(row_key(&r.row)),
        }
    }

    pub fn indirect(&self) -> bool {
        match &self.item {
            Item::Divider(_) => false,
            Item::Group(g) => g.indirect,
            Item::Result(r) => !r.via.is_empty(),
        }
    }

    /// Whom the line does not need to name: `pills` and the enclosing groups.
    pub fn known(&self, pills: &[Pill]) -> Vec<Pill> {
        pills.iter().chain(&self.within).cloned().collect()
    }

    /// Whether an enclosing group is a work, or an album.
    pub fn within_kind(&self, kind: &str) -> bool {
        self.within.iter().any(|p| p.parts().0 == kind)
    }

    /// "via album …", for results that are indirect by an album's title.
    pub fn via(&self) -> Option<String> {
        match &self.item {
            Item::Result(r) if !r.via.is_empty() => {
                Some(format!("via album {}", r.via.iter().map(|a| a.title.as_str()).collect::<Vec<_>>().join(", ")))
            }
            _ => None,
        }
    }
}

/// Identifies a row's entity: kind and id.
pub fn row_key(row: &Row) -> String {
    let kind = match row {
        Row::Performance(_) => "performance",
        Row::Album(_) => "album",
    };
    format!("{kind}:{}", row.id())
}

impl Group {
    /// What its header says about its contents; empty for complete albums.
    pub fn note(&self) -> String {
        match &self.key {
            Entity::Album(a) if self.matches == 0 || self.matches >= a.performances => String::new(),
            Entity::Album(a) => format!("contains {} of {}", self.matches, a.performances),
            _ => count(self.matches as usize, "performance"),
        }
    }
}

impl GroupKey {
    pub fn as_str(self) -> &'static str {
        match self {
            GroupKey::Album => "album",
            GroupKey::Work => "work",
            GroupKey::Composer => "composer",
            GroupKey::Performer => "performer",
        }
    }

    /// The text of a divider. Pills are no performer keys, hence "other".
    pub fn divider(self, pills: &[Pill]) -> String {
        // Every performance is on some album, but that may be hidden.
        if self == GroupKey::Album {
            return "not on a matching album".into();
        }
        let other = self == GroupKey::Performer && pills.iter().any(|p| matches!(p, Pill::Artist(_)));
        format!("no {}{}", if other { "other " } else { "" }, self.as_str())
    }
}

/// "composer › work"; empty for no grouping.
pub fn grouping_name(keys: &[GroupKey]) -> String {
    keys.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(" › ")
}

/// "1 album", "2 albums".
pub fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

impl Results {
    /// The lines of the tree, as grouped by `keys` (those of the query), with
    /// the contents of the groups whose path is `open`.
    pub fn outline(&self, keys: &[GroupKey], open: impl Fn(&str) -> bool) -> Vec<Line> {
        let mut out = vec![];
        level(&self.nodes, keys, &[], None, &open, &mut out);
        out
    }

    /// Top-level groups, then distinct album rows and performances:
    /// "3 albums · 6 performances".
    pub fn summary(&self, keys: &[GroupKey]) -> String {
        let rows = self.rows();
        let distinct = |album: bool| {
            rows.iter().filter(|r| matches!(r, Row::Album(_)) == album).map(|r| r.id()).collect::<HashSet<_>>().len()
        };
        let mut parts = vec![];
        if let Some(key) = keys.first() {
            let n = self.nodes.iter().filter(|n| matches!(n, Node::Group(g) if g.by == *key)).count();
            parts.push(count(n, key.as_str()));
        }
        let (albums, performances) = (distinct(true), distinct(false));
        if albums > 0 {
            parts.push(count(albums, if keys.is_empty() { "album" } else { "ungrouped album" }));
        }
        if performances > 0 || parts.is_empty() {
            parts.push(count(performances, "performance"));
        }
        parts.join(" · ")
    }

    /// The number of distinct indirect albums and performances shown.
    pub fn indirect(&self) -> usize {
        let lines = self.outline(&[], |_| true);
        lines.iter().filter(|l| l.indirect()).filter_map(Line::entity).collect::<HashSet<_>>().len()
    }
}

fn level(
    nodes: &[Node],
    keys: &[GroupKey],
    within: &[Pill],
    parent: Option<&str>,
    open: &impl Fn(&str) -> bool,
    out: &mut Vec<Line>,
) {
    let line = |item, id: String| Line {
        item,
        path: parent.map_or(id.clone(), |p| format!("{p}/{id}")),
        parent: parent.map(String::from),
        depth: within.len(),
        within: within.to_vec(),
    };
    let mut keys = keys;
    for n in nodes {
        // A node that is no group by the level's key starts the keyless ones.
        while let Some((&key, rest)) = keys.split_first() {
            if matches!(n, Node::Group(g) if g.by == key) {
                break;
            }
            out.push(line(Item::Divider(key), format!("no {}", key.as_str())));
            keys = rest;
        }
        match n {
            Node::Group(g) => {
                let pill = g.key.pill();
                let header = line(Item::Group(g.clone()), format!("{}={pill}", g.by.as_str()));
                let path = header.path.clone();
                out.push(header);
                if open(&path) {
                    let within = [within, &[pill]].concat();
                    level(&g.nodes, keys.get(1..).unwrap_or_default(), &within, Some(&path), open, out);
                }
            }
            Node::Result(r) => out.push(line(Item::Result(r.clone()), row_key(&r.row))),
        }
    }
}
