//! `km serve`: the stateless HTTP API over the query engine (decisions D23),
//! the only way into the engine for every client (D27). The OpenAPI spec
//! (D28) is generated from the handlers' `#[utoipa::path]` attributes and the
//! wire types of `kapellmeister-api`; router and spec come from the same
//! `routes!` calls, so they cannot diverge.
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
use axum::routing::get;
use axum::Router;
use kapellmeister_api::client::Client;
use kapellmeister_api::{
    AlbumDetail, ArtistDetail, ErrorBody, PerformanceDetail, Query, Results, Suggestion, WorkDetail,
};
use tokio::net::TcpListener;
use tower_http::services::ServeDir;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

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

#[derive(OpenApi)]
#[openapi(info(
    title = "Kapellmeister API",
    description = "The query API of Kapellmeister, the music organizer for classical nerds.

Stateless: every request carries the whole selection state (pills, free text, grouping) \
and gets complete results; there are no sessions and no pagination. Queries are `POST`ed with a \
JSON body because pills nest; entities are `GET` by kind and MBID-derived id, and their contents \
do not depend on the query.

Errors carry an `ErrorBody`. This document is served at `GET /api/openapi.json`."
))]
struct ApiDoc;

/// Suggestions completing the trailing words of the query's text.
///
/// The pill entities with a name matching the last word, or the last few
/// words together (every word starts a word of one name, case- and
/// diacritic-insensitive), that co-occur with a result of the query with
/// those words removed: picking one never empties the
/// result list. They are artists, works and albums. Pills already in the query are not suggested.
#[utoipa::path(
    post,
    path = "/api/suggest",
    request_body = Query,
    responses(
        (status = 200, description = "Suggestions: those matching more words first, then the most frequent", body = Vec<Suggestion>),
        (status = "4XX", description = "Malformed request", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn suggest(
    State(db): State<Arc<PathBuf>>,
    body: std::result::Result<Json<Query>, JsonRejection>,
) -> ApiResult<Vec<Suggestion>> {
    let Json(query) = body?;
    Ok(Json(with_engine(db, move |e| e.suggest(&query)).await?))
}

/// The results of a query.
///
/// The performances and albums that match every pill and every word of the
/// text. A pill or word matches
/// - by an artist: the performances and albums crediting them, including as
///   composer or lyricist of what is performed (an album credits whom its own
///   credit names and whoever is credited on all its performances);
/// - by a work: the performances of it or of works that are part of it;
/// - by an album: the album, and the performances it contains;
/// - by a performance (words only): the performance.
///
/// They are grouped by the keys of `grouping`; a repeated key is an error. A
/// performance's performers are the main ones, without pills. Direct results
/// come before indirect ones, and results without a key at the end of their
/// level, grouped by the remaining keys. An album has only the album key;
/// without it in the grouping, an album is listed only if none of its
/// performances is listed as a direct result. Grouped by album with an album pill, only that album is a group.
///
/// Ungrouped, a matching album stands for a performance on it, which is not
/// listed, if the performance matches some word only by an album's title, if
/// the album is a pill, or if it is a single recording and everything on the
/// album matches.
#[utoipa::path(
    post,
    path = "/api/results",
    request_body = Query,
    responses(
        (status = 200, description = "Results", body = Results),
        (status = "4XX", description = "Malformed request", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn results(
    State(db): State<Arc<PathBuf>>,
    body: std::result::Result<Json<Query>, JsonRejection>,
) -> ApiResult<Results> {
    let Json(query) = body?;
    if (1..query.grouping.len()).any(|i| query.grouping[..i].contains(&query.grouping[i])) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "a key is repeated in `grouping`".into()));
    }
    Ok(Json(with_engine(db, move |e| e.results(&query)).await?))
}

/// 404 for an entity that does not exist.
fn found<T>(kind: &str, id: &str, entity: Option<T>) -> ApiResult<T> {
    entity.map(Json).ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("no {kind} with id {id}")))
}

/// A performance by id.
///
/// Its recordings and the albums it is owned on.
#[utoipa::path(
    get,
    path = "/api/performances/{id}",
    params(("id" = String, Path, description = "Performance id, as in its result row")),
    responses(
        (status = 200, body = PerformanceDetail),
        (status = 404, description = "No such performance", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn performance(State(db): State<Arc<PathBuf>>, UrlPath(id): UrlPath<String>) -> ApiResult<PerformanceDetail> {
    let key = id.clone();
    found("performance", &id, with_engine(db, move |e| e.performance(&key)).await?)
}

/// An album by MBID.
///
/// The tracklist of its earliest owned product.
#[utoipa::path(
    get,
    path = "/api/albums/{id}",
    params(("id" = String, Path, description = "Album (release group) MBID")),
    responses(
        (status = 200, body = AlbumDetail),
        (status = 404, description = "No such album", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn album(State(db): State<Arc<PathBuf>>, UrlPath(id): UrlPath<String>) -> ApiResult<AlbumDetail> {
    let key = id.clone();
    found("album", &id, with_engine(db, move |e| e.album(&key)).await?)
}

/// An artist by MBID.
///
/// For instance, to show a pill restored from its id.
#[utoipa::path(
    get,
    path = "/api/artists/{id}",
    params(("id" = String, Path, description = "Artist MBID")),
    responses(
        (status = 200, body = ArtistDetail),
        (status = 404, description = "No such artist", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn artist(State(db): State<Arc<PathBuf>>, UrlPath(id): UrlPath<String>) -> ApiResult<ArtistDetail> {
    let key = id.clone();
    found("artist", &id, with_engine(db, move |e| e.artist(&key)).await?)
}

/// A work by MBID.
///
/// For instance, to show a pill restored from its id.
#[utoipa::path(
    get,
    path = "/api/works/{id}",
    params(("id" = String, Path, description = "Work MBID")),
    responses(
        (status = 200, body = WorkDetail),
        (status = 404, description = "No such work", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn work(State(db): State<Arc<PathBuf>>, UrlPath(id): UrlPath<String>) -> ApiResult<WorkDetail> {
    let key = id.clone();
    found("work", &id, with_engine(db, move |e| e.work(&key)).await?)
}

/// The API's router and spec, from the same route list.
fn api() -> (Router<Arc<PathBuf>>, utoipa::openapi::OpenApi) {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(suggest))
        .routes(routes!(results))
        .routes(routes!(performance))
        .routes(routes!(album))
        .routes(routes!(artist))
        .routes(routes!(work))
        .split_for_parts()
}

/// The OpenAPI spec of the API, as committed in `crates/api/openapi.json`.
pub fn openapi() -> utoipa::openapi::OpenApi {
    api().1
}

/// [`openapi`] as the pretty-printed JSON of the committed file.
pub fn openapi_json() -> String {
    let mut json = openapi().to_pretty_json().expect("serializing the OpenAPI spec");
    json.push('\n');
    json
}

pub fn router(db: &Path) -> Router {
    let (router, spec) = api();
    router
        .route("/api/openapi.json", get(move || async move { Json(spec) }))
        .with_state(Arc::new(db.to_path_buf()))
}

async fn bind(db: &Path, addr: SocketAddr) -> Result<(TcpListener, Router)> {
    Engine::open(db)?; // fail at startup, not on the first request
    let listener = TcpListener::bind(addr).await.with_context(|| format!("binding {addr}"))?;
    Ok((listener, router(db)))
}

/// Serve until killed; with `web`, also the web frontend built there, on the
/// paths that are not the API's (D40).
pub fn serve(db: &Path, addr: SocketAddr, web: Option<&Path>) -> Result<()> {
    if let Some(dir) = web {
        anyhow::ensure!(dir.join("index.html").is_file(), "no web frontend (index.html) in {}", dir.display());
    }
    tokio::runtime::Runtime::new()?.block_on(async {
        let (listener, mut app) = bind(db, addr).await?;
        if let Some(dir) = web {
            app = app.fallback_service(ServeDir::new(dir));
        }
        eprintln!("serving {} on http://{}", db.display(), listener.local_addr()?);
        axum::serve(listener, app).await?;
        Ok(())
    })
}

/// Start serving on a background thread (lives until the process exits) and
/// return the bound address; `addr` may use port 0. For tests and clients
/// that bring their own server (see [`connect`]).
pub fn spawn(db: &Path, addr: SocketAddr) -> Result<SocketAddr> {
    let rt = tokio::runtime::Runtime::new()?;
    let (listener, app) = rt.block_on(bind(db, addr))?;
    let local = listener.local_addr()?;
    std::thread::spawn(move || rt.block_on(async { axum::serve(listener, app).await }));
    Ok(local)
}

/// A client for `server` (a base URL) if given, else for a server on `db`
/// started in-process on a random localhost port: what `km` and `km-tui` do
/// by default, so they need no running `km serve` and still go through HTTP.
pub fn connect(server: Option<String>, db: Option<&Path>) -> Result<Client> {
    let url = match (server, db) {
        (Some(url), _) => url,
        (None, Some(db)) => format!("http://{}", spawn(db, "127.0.0.1:0".parse()?)?),
        (None, None) => anyhow::bail!("no data: pass --server <url>, or --db <path> (or set KM_DB)"),
    };
    Ok(Client::new(url))
}
