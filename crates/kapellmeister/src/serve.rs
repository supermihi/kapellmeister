//! `km serve`: the stateless HTTP API over the query engine (decisions D23).
//! Endpoints and wire types are documented in the `kapellmeister-api` crate.
//!
//! Each request opens its own read-only `Engine` on a blocking thread: the
//! database is never written while serving, and opening SQLite is cheap.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use axum::extract::rejection::JsonRejection;
use axum::extract::{Json, Path as UrlPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use kapellmeister_api::{AlbumDetail, ErrorBody, PerformanceDetail, Query, Row, SuggestRequest, Suggestion};
use tokio::net::TcpListener;

use crate::query::Engine;

/// An error response with an [`ErrorBody`].
struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(ErrorBody { error: self.1 })).into_response()
    }
}

impl From<JsonRejection> for ApiError {
    fn from(r: JsonRejection) -> Self {
        ApiError(r.status(), r.body_text())
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}"))
    }
}

type ApiResult<T> = std::result::Result<Json<T>, ApiError>;

/// Run `f` against a fresh engine on a blocking thread.
async fn with_engine<T: Send + 'static>(
    db: Arc<PathBuf>,
    f: impl FnOnce(&Engine) -> Result<T> + Send + 'static,
) -> std::result::Result<T, ApiError> {
    tokio::task::spawn_blocking(move || f(&Engine::open(&db)?))
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map_err(ApiError::from)
}

async fn suggest(
    State(db): State<Arc<PathBuf>>,
    body: std::result::Result<Json<SuggestRequest>, JsonRejection>,
) -> ApiResult<Vec<Suggestion>> {
    let Json(req) = body?;
    Ok(Json(with_engine(db, move |e| e.suggest(&req.query, &req.text)).await?))
}

async fn results(
    State(db): State<Arc<PathBuf>>,
    body: std::result::Result<Json<Query>, JsonRejection>,
) -> ApiResult<Vec<Row>> {
    let Json(query) = body?;
    Ok(Json(with_engine(db, move |e| e.results(&query)).await?))
}

/// 404 for an entity that does not exist.
fn found<T>(kind: &str, id: &str, entity: Option<T>) -> ApiResult<T> {
    entity.map(Json).ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("no {kind} with id {id}")))
}

async fn performance(State(db): State<Arc<PathBuf>>, UrlPath(id): UrlPath<String>) -> ApiResult<PerformanceDetail> {
    let key = id.clone();
    found("performance", &id, with_engine(db, move |e| e.performance(&key)).await?)
}

async fn album(State(db): State<Arc<PathBuf>>, UrlPath(id): UrlPath<String>) -> ApiResult<AlbumDetail> {
    let key = id.clone();
    found("album", &id, with_engine(db, move |e| e.album(&key)).await?)
}

pub fn router(db: &Path) -> Router {
    Router::new()
        .route("/api/suggest", post(suggest))
        .route("/api/results", post(results))
        .route("/api/performances/{id}", get(performance))
        .route("/api/albums/{id}", get(album))
        .with_state(Arc::new(db.to_path_buf()))
}

async fn bind(db: &Path, addr: SocketAddr) -> Result<(TcpListener, Router)> {
    Engine::open(db)?; // fail at startup, not on the first request
    let listener = TcpListener::bind(addr).await.with_context(|| format!("binding {addr}"))?;
    Ok((listener, router(db)))
}

/// Serve until killed.
pub fn serve(db: &Path, addr: SocketAddr) -> Result<()> {
    tokio::runtime::Runtime::new()?.block_on(async {
        let (listener, app) = bind(db, addr).await?;
        eprintln!("serving {} on http://{}", db.display(), listener.local_addr()?);
        axum::serve(listener, app).await?;
        Ok(())
    })
}

/// Start serving on a background thread (lives until the process exits) and
/// return the bound address; `addr` may use port 0. For tests and clients
/// that bring their own server.
pub fn spawn(db: &Path, addr: SocketAddr) -> Result<SocketAddr> {
    let rt = tokio::runtime::Runtime::new()?;
    let (listener, app) = rt.block_on(bind(db, addr))?;
    let local = listener.local_addr()?;
    std::thread::spawn(move || rt.block_on(async { axum::serve(listener, app).await }));
    Ok(local)
}
