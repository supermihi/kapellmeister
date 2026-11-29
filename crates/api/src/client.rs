//! Blocking client for the HTTP API, for acceptance tests and the TUI.

use std::fmt;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{ErrorBody, ExpandRequest, Expansion, Query, Row, SuggestRequest, Suggestion};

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

    pub fn expand(&self, row_id: &str) -> Result<Expansion> {
        self.post("expand", &ExpandRequest { row_id: row_id.to_string() })
    }

    fn post<B: Serialize, T: DeserializeOwned>(&self, endpoint: &str, body: &B) -> Result<T> {
        let mut resp = self.agent.post(format!("{}/api/{endpoint}", self.base_url)).send_json(body)?;
        let status = resp.status().as_u16();
        if status >= 400 {
            let text = resp.body_mut().read_to_string().unwrap_or_default();
            let message = serde_json::from_str::<ErrorBody>(&text).map_or(text, |e| e.error);
            return Err(Error::Api { status, message });
        }
        Ok(resp.body_mut().read_json()?)
    }
}
