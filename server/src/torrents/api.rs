//! The torrent routes, described in `docs/openapi.yaml`.

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use super::store::{self, Limit, Settings, Stopped};
use super::{Draft, Refusal, Vpn};
use crate::api::{not_found, ApiError, Result};
use crate::db::{self, Download};
use crate::queue::Queue;

/// The largest `.torrent` file. They hold names and checksums: 10 MB describes
/// terabytes.
const FILE_LIMIT: usize = 10 * 1000 * 1000;

pub fn router() -> Router<Queue> {
    Router::new()
        .route("/api/torrents", get(status).post(add))
        .route("/api/torrents/settings", put(set_settings))
        .route("/api/torrents/magnet", post(read_magnet))
        .route(
            "/api/torrents/file",
            post(read_file).layer(DefaultBodyLimit::max(FILE_LIMIT)),
        )
        .route("/api/downloads/{id}/seeding", patch(change_seeding))
}

impl From<Refusal> for ApiError {
    fn from(refusal: Refusal) -> Self {
        let unprocessable = StatusCode::UNPROCESSABLE_ENTITY;
        let (status, message) = match refusal {
            Refusal::NotATorrent => (unprocessable, "This is not a torrent file."),
            Refusal::NotAMagnet => (
                unprocessable,
                "This magnet link is not complete, or is of a kind one-dl cannot read.",
            ),
            Refusal::NoFiles => (unprocessable, "Choose at least one file."),
            Refusal::NeedsConsent => (
                StatusCode::PRECONDITION_REQUIRED,
                "No VPN is set up: everyone who shares this torrent would see the server's address. Confirm to go on.",
            ),
            Refusal::VpnOff => (
                StatusCode::SERVICE_UNAVAILABLE,
                "The VPN is off. Torrents connect only through it.",
            ),
            Refusal::NoPeers => (
                StatusCode::GATEWAY_TIMEOUT,
                "Nobody sharing this torrent answered. Try again later, or use its .torrent file.",
            ),
            Refusal::Forgotten => (
                StatusCode::GONE,
                "The server no longer has this torrent. Add it again.",
            ),
            Refusal::AlreadyAdded => (
                StatusCode::CONFLICT,
                "This torrent is already in the list.",
            ),
            Refusal::Internal(error) => {
                tracing::error!(%error, "[developer] A torrent request failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "The server could not prepare this torrent.",
                )
            }
        };
        ApiError::new(status, message)
    }
}

#[derive(Serialize)]
struct Status {
    vpn: Vpn,
    port: u16,
    /// Whether someone outside reached the port since the server started.
    reachable: bool,
    settings: Settings,
}

async fn status(State(queue): State<Queue>) -> Result<Json<Status>> {
    Ok(Json(Status {
        vpn: queue.torrents.vpn(),
        port: queue.torrents.port(),
        reachable: queue.torrents.reachable(),
        settings: store::settings(&queue.db())?,
    }))
}

async fn set_settings(
    State(queue): State<Queue>,
    Json(new): Json<Settings>,
) -> Result<Json<Settings>> {
    if !new.is_valid() {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "A limit is out of range: ratio up to 1000, 1 to 3650 days, at least 0.1 MB/s.",
        ));
    }
    store::set_settings(&queue.db(), &new)?;
    queue.torrents.wake();
    Ok(Json(new))
}

#[derive(Deserialize)]
struct MagnetLink {
    magnet: String,
    #[serde(default)]
    without_vpn: bool,
}

async fn read_magnet(
    State(queue): State<Queue>,
    Json(body): Json<MagnetLink>,
) -> Result<Json<Draft>> {
    Ok(Json(
        queue.read_magnet(&body.magnet, body.without_vpn).await?,
    ))
}

async fn read_file(
    State(queue): State<Queue>,
    body: std::result::Result<Bytes, BytesRejection>,
) -> Result<Json<Draft>> {
    let bytes = body.map_err(|rejection| match rejection.status() {
        StatusCode::PAYLOAD_TOO_LARGE => ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "This file is larger than 10 MB, so it is not a torrent file.",
        ),
        status => ApiError::new(status, "The file did not arrive whole. Try again."),
    })?;
    Ok(Json(queue.read_torrent(bytes.to_vec())?))
}

#[derive(Deserialize)]
struct NewTorrent {
    hash: String,
    /// Positions of the files to download.
    files: Vec<usize>,
    #[serde(default)]
    without_vpn: bool,
    /// Leaves no entry in the history.
    #[serde(default)]
    incognito: bool,
}

async fn add(
    State(queue): State<Queue>,
    Json(body): Json<NewTorrent>,
) -> Result<(StatusCode, Json<Download>)> {
    let item = queue
        .add_torrent(&body.hash, &body.files, body.without_vpn, body.incognito)
        .await?;
    Ok((StatusCode::CREATED, Json(item)))
}

#[derive(Deserialize)]
struct SeedingChange {
    active: Option<bool>,
    limit: Option<Limit>,
    /// The ratio of the limit `own`.
    ratio: Option<f64>,
    #[serde(default)]
    without_vpn: bool,
}

/// Stops or restarts the seeding of a torrent, or changes what ends it.
async fn change_seeding(
    State(queue): State<Queue>,
    Path(id): Path<String>,
    Json(body): Json<SeedingChange>,
) -> Result<Json<Download>> {
    let item = {
        let conn = queue.db();
        let item = db::get(&conn, &id)?.ok_or_else(not_found)?;
        if item.torrent.is_none() {
            return Err(not_found());
        }
        if body.active.is_some() && item.status != "done" {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "This torrent has not finished downloading.",
            ));
        }
        if let Some(limit) = body.limit {
            let own = limit == Limit::Own;
            if own && !body.ratio.is_some_and(store::is_ratio) {
                return Err(ApiError::new(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "The ratio must be above 0 and up to 1000.",
                ));
            }
            store::set_limit(&conn, &id, limit, body.ratio.filter(|_| own))?;
        }
        if body.without_vpn {
            store::allow_without_vpn(&conn, &id)?;
        }
        if let Some(active) = body.active {
            store::set_stopped(&conn, &id, (!active).then_some(Stopped::User))?;
        }
        db::get(&conn, &id)?.ok_or_else(not_found)?
    };
    queue.torrents.wake();
    let mut items = [item];
    queue.torrents.overlay(&mut items);
    let [item] = items;
    Ok(Json(item))
}
