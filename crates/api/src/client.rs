//! Blocking client for the HTTP API, for the CLI, the TUI and acceptance tests.

use std::fmt;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{AlbumDetail, ArtistDetail, ErrorBody, PerformanceDetail, Pill, WorkDetail, Query, Results, Suggestion};

#[derive(Debug)]
pub enum Error {
    /// No usable response: connection failure, undecodable body, …
    Transport(ureq::Error),
    /// The server answered with an error status.
    Api { status: u16, message: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Transport(e) => write!(f, "{e}"),
            Error::Api { status, message } => write!(f, "HTTP {status}: {message}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<ureq::Error> for Error {
    fn from(e: ureq::Error) -> Self {
        Error::Transport(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Client {
    base_url: String,
    agent: ureq::Agent,
}

impl Client {
    /// `base_url` without the `/api` suffix, e.g. `http://127.0.0.1:7878`.
    pub fn new(base_url: impl Into<String>) -> Self {
        let agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        Self { base_url: base_url.into().trim_end_matches('/').to_string(), agent }
    }

    /// Suggestions completing the trailing words of `query.text`.
    pub fn suggest(&self, query: &Query) -> Result<Vec<Suggestion>> {
        self.post("suggest", query)
    }

    pub fn results(&self, query: &Query) -> Result<Results> {
        self.post("results", query)
    }

    pub fn performance(&self, id: &str) -> Result<PerformanceDetail> {
        self.get(&format!("performances/{id}"))
    }

    pub fn album(&self, id: &str) -> Result<AlbumDetail> {
        self.get(&format!("albums/{id}"))
    }

    pub fn artist(&self, id: &str) -> Result<ArtistDetail> {
        self.get(&format!("artists/{id}"))
    }

    pub fn work(&self, id: &str) -> Result<WorkDetail> {
        self.get(&format!("works/{id}"))
    }

    /// Display name of a pill's entity; `None` if there is no such entity.
    pub fn pill_name(&self, pill: &Pill) -> Result<Option<String>> {
        let name = match pill {
            Pill::Artist(id) => self.artist(id).map(|a| a.name),
            Pill::Work(id) => self.work(id).map(|w| w.name),
            Pill::Album(id) => self.album(id).map(|a| a.summary.title),
        };
        match name {
            Ok(name) => Ok(Some(name)),
            Err(Error::Api { status: 404, .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn post<B: Serialize, T: DeserializeOwned>(&self, path: &str, body: &B) -> Result<T> {
        read(self.agent.post(self.url(path)).send_json(body)?)
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        read(self.agent.get(self.url(path)).call()?)
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/{path}", self.base_url)
    }
}

fn read<T: DeserializeOwned>(mut resp: ureq::http::Response<ureq::Body>) -> Result<T> {
    let status = resp.status().as_u16();
    if status >= 400 {
        let text = resp.body_mut().read_to_string().unwrap_or_default();
        let message = serde_json::from_str::<ErrorBody>(&text).map_or(text, |e| e.error);
        return Err(Error::Api { status, message });
    }
    Ok(resp.body_mut().read_json()?)
}
