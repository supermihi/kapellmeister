//! Blocking client for the HTTP API, for the CLI, the TUI and acceptance tests.

use std::fmt;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{AlbumDetail, ArtistDetail, ErrorBody, PerformanceDetail, WorkDetail, Query, Row, SuggestRequest, Suggestion};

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

    pub fn suggest(&self, query: &Query, text: &str) -> Result<Vec<Suggestion>> {
        self.post("suggest", &SuggestRequest { query: query.clone(), text: text.to_string() })
    }

    pub fn results(&self, query: &Query) -> Result<Vec<Row>> {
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
