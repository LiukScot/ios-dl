//! The HTTP API under `/api`, described in `docs/openapi.yaml`.

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tokio_util::io::ReaderStream;
use url::Url;

use crate::choices::{self, Choices};
use crate::db::{self, Download};
use crate::playlist::{self, Playlist};
use crate::queue::Queue;
use crate::routing;
use crate::tools::Status;
use crate::torrents::store as torrents;

/// With more at once, sites start to refuse the server.
const MAX_PARALLEL: u32 = 5;
/// The most characters kept of a title the interface sends.
const TITLE_LIMIT: usize = 300;

pub fn router(queue: Queue) -> Router {
    Router::new()
        .route("/api/downloads", get(list).post(add))
        .route("/api/downloads/batch", post(add_many))
        .route("/api/downloads/{id}", axum::routing::delete(remove))
        .route("/api/downloads/{id}/pause", post(pause))
        .route("/api/downloads/{id}/resume", post(resume))
        .route("/api/downloads/{id}/files/{index}", get(file))
        .route("/api/downloads/{id}/thumbnail", get(thumbnail))
        .route(
            "/api/cookies",
            get(cookies).put(import_cookies).delete(delete_all_cookies),
        )
        .route(
            "/api/cookies/{domain}",
            axum::routing::delete(delete_cookie),
        )
        .route("/api/choices", get(last_choices))
        .route("/api/playlist", post(read_playlist))
        .route("/api/settings", get(settings).put(set_settings))
        .route("/api/summary", get(summary))
        .route("/api/tools", get(tools))
        .route("/api/tools/check", post(check_tools))
        .merge(crate::torrents::api::router())
        .with_state(queue)
}

/// A failed request: the status and a sentence the interface can show.
pub struct ApiError(StatusCode, String);

impl ApiError {
    pub fn new(status: StatusCode, message: &str) -> Self {
        ApiError(status, message.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        struct Body {
            error: String,
        }
        (self.0, Json(Body { error: self.1 })).into_response()
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        tracing::error!(%error, "[developer] A database request failed");
        ApiError(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The server could not read its database.".into(),
        )
    }
}

pub fn not_found() -> ApiError {
    ApiError(
        StatusCode::NOT_FOUND,
        "This download does not exist.".into(),
    )
}

pub type Result<T> = std::result::Result<T, ApiError>;

async fn list(State(queue): State<Queue>) -> Result<Json<Vec<Download>>> {
    let mut items = db::list(&queue.db())?;
    queue.torrents.overlay(&mut items);
    Ok(Json(items))
}

async fn summary(State(queue): State<Queue>) -> Result<Json<db::Summary>> {
    Ok(Json(db::summary(&queue.db())?))
}

#[derive(Deserialize)]
struct NewDownload {
    url: String,
    /// Without them, those of the last link.
    choices: Option<Choices>,
}

async fn last_choices(State(queue): State<Queue>) -> Result<Json<Choices>> {
    Ok(Json(choices::last(&queue.db())?))
}

fn refused(message: &str) -> ApiError {
    ApiError(StatusCode::UNPROCESSABLE_ENTITY, message.into())
}

fn parse_link(text: &str) -> Result<Url> {
    routing::parse_link(text).ok_or_else(|| refused("This is not a web link (http or https)."))
}

fn chosen(conn: &Connection, choices: Option<Choices>) -> rusqlite::Result<Choices> {
    match choices {
        Some(choices) => Ok(choices),
        None => choices::last(conn),
    }
}

/// Adds a link to the queue and returns the id of its download.
fn queue_link(conn: &Connection, url: &Url, chosen: &Choices) -> rusqlite::Result<String> {
    let id = uuid::Uuid::new_v4().to_string();
    let engine = routing::first_engine(url);
    db::insert(
        conn,
        &id,
        url.as_str(),
        &routing::site(url),
        engine.as_str(),
    )?;
    choices::set(conn, &id, chosen)?;
    Ok(id)
}

#[derive(Deserialize)]
struct NewDownloads {
    links: Vec<Link>,
    choices: Option<Choices>,
}

#[derive(Deserialize)]
struct Link {
    url: String,
    /// Shown until the download says its own.
    title: Option<String>,
}

#[derive(Serialize)]
struct Added {
    added: usize,
}

/// Queues many links with the same choices: all of them, or none when one is
/// not a web link.
async fn add_many(
    State(queue): State<Queue>,
    Json(body): Json<NewDownloads>,
) -> Result<(StatusCode, Json<Added>)> {
    if body.links.is_empty() || body.links.len() > playlist::LIMIT {
        return Err(refused(&format!(
            "Add between 1 and {} links at once.",
            playlist::LIMIT
        )));
    }
    let links = body
        .links
        .iter()
        .map(|link| {
            let title = link.title.as_deref().map(str::trim);
            Ok((parse_link(&link.url)?, title.filter(|t| !t.is_empty())))
        })
        .collect::<Result<Vec<_>>>()?;
    {
        let mut conn = queue.db();
        let tx = conn.transaction()?;
        let chosen = chosen(&tx, body.choices)?;
        for (url, title) in &links {
            let id = queue_link(&tx, url, &chosen)?;
            if let Some(title) = title {
                let title: String = title.chars().take(TITLE_LIMIT).collect();
                db::set_title(&tx, &id, &title)?;
            }
        }
        tx.commit()?;
    }
    queue.wake();
    let added = links.len();
    Ok((StatusCode::CREATED, Json(Added { added })))
}

#[derive(Deserialize)]
struct PlaylistLink {
    url: String,
}

async fn read_playlist(
    State(queue): State<Queue>,
    Json(body): Json<PlaylistLink>,
) -> Result<Json<Playlist>> {
    let url = parse_link(&body.url)?;
    let list = queue.read_playlist(&url).await;
    list.map(Json).map_err(|message| refused(&message))
}

#[derive(Serialize, Deserialize)]
struct Settings {
    /// Links that download at the same time. Torrents have their own limit.
    parallel: u32,
}

async fn settings(State(queue): State<Queue>) -> Result<Json<Settings>> {
    let parallel = queue.parallel(&queue.db())?;
    Ok(Json(Settings { parallel }))
}

async fn set_settings(
    State(queue): State<Queue>,
    Json(settings): Json<Settings>,
) -> Result<Json<Settings>> {
    if !(1..=MAX_PARALLEL).contains(&settings.parallel) {
        return Err(refused(&format!(
            "Between 1 and {MAX_PARALLEL} links can download at once."
        )));
    }
    db::set_parallel(&queue.db(), settings.parallel)?;
    queue.wake();
    Ok(Json(settings))
}

async fn add(
    State(queue): State<Queue>,
    Json(body): Json<NewDownload>,
) -> Result<(StatusCode, Json<Download>)> {
    let url = parse_link(&body.url)?;
    let item = {
        let mut conn = queue.db();
        let tx = conn.transaction()?;
        let chosen = chosen(&tx, body.choices)?;
        let id = queue_link(&tx, &url, &chosen)?;
        let item = db::get(&tx, &id)?.ok_or_else(not_found)?;
        tx.commit()?;
        item
    };
    queue.wake();
    Ok((StatusCode::CREATED, Json(item)))
}

/// Moves a download to `status` when its current status is in `from`.
fn transition(queue: &Queue, id: &str, from: &[&str], status: &str) -> Result<Download> {
    let conn = queue.db();
    let item = db::get(&conn, id)?.ok_or_else(not_found)?;
    if !from.contains(&item.status.as_str()) {
        return Err(ApiError(
            StatusCode::CONFLICT,
            format!("A download that is {} cannot become {status}.", item.status),
        ));
    }
    db::set_status(&conn, id, status)?;
    db::get(&conn, id)?.ok_or_else(not_found)
}

async fn pause(State(queue): State<Queue>, Path(id): Path<String>) -> Result<Json<Download>> {
    let item = transition(&queue, &id, &["queued", "running"], "paused")?;
    queue.stop(&id);
    queue.torrents.wake();
    Ok(Json(item))
}

#[derive(Deserialize)]
struct Resume {
    /// The owner accepts that this torrent uses the server's own address.
    #[serde(default)]
    without_vpn: bool,
}

/// Puts a paused or failed download back in the queue.
async fn resume(
    State(queue): State<Queue>,
    Path(id): Path<String>,
    Query(resume): Query<Resume>,
) -> Result<Json<Download>> {
    if resume.without_vpn {
        torrents::allow_without_vpn(&queue.db(), &id)?;
    }
    let item = transition(&queue, &id, &["paused", "failed"], "queued")?;
    queue.wake();
    Ok(Json(item))
}

/// Removes a download from the list and deletes its files.
async fn remove(State(queue): State<Queue>, Path(id): Path<String>) -> Result<StatusCode> {
    let (item, torrent) = {
        let conn = queue.db();
        let item = db::get(&conn, &id)?.ok_or_else(not_found)?;
        let torrent = torrents::metainfo(&conn, &id)?;
        db::delete(&conn, &id)?;
        // Under the same lock, so the queue cannot start it in between.
        queue.stop(&id);
        (item, torrent)
    };
    match torrent {
        Some((metainfo, folder)) => {
            queue.remove_torrent(&metainfo, &folder).await;
            queue.torrents.wake();
        }
        None => queue.remove_files(&item, true).await,
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn file(
    State(queue): State<Queue>,
    Path((id, index)): Path<(String, usize)>,
) -> Result<Response> {
    let item = db::get(&queue.db(), &id)?.ok_or_else(not_found)?;
    let entry = item.files.get(index).ok_or_else(not_found)?;
    let path = queue.config.downloads_dir.join(&entry.path);
    // A torrent saves its files in folders; the browser wants a plain name.
    let name = entry.path.rsplit('/').next().unwrap_or(&entry.path);
    let disposition = format!("attachment; filename*=UTF-8''{}", percent_encode(name));
    send(&path, mime(&entry.path), Some(disposition)).await
}

async fn thumbnail(State(queue): State<Queue>, Path(id): Path<String>) -> Result<Response> {
    let item = db::get(&queue.db(), &id)?.ok_or_else(not_found)?;
    let own = queue.config.thumbnail(&id);
    if tokio::fs::try_exists(&own).await.unwrap_or(false) {
        return send(&own, "image/jpeg", None).await;
    }
    // An image download is its own thumbnail.
    let image = item
        .files
        .iter()
        .find(|file| mime(&file.path).starts_with("image/"))
        .ok_or_else(not_found)?;
    send(
        &queue.config.downloads_dir.join(&image.path),
        mime(&image.path),
        None,
    )
    .await
}

async fn send(
    path: &std::path::Path,
    content_type: &'static str,
    disposition: Option<String>,
) -> Result<Response> {
    let file = tokio::fs::File::open(path).await.map_err(|_| {
        ApiError(
            StatusCode::NOT_FOUND,
            "The file is no longer on the server.".into(),
        )
    })?;
    let length = file.metadata().await.map(|m| m.len()).ok();
    let mut response = Body::from_stream(ReaderStream::new(file)).into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    if let Some(length) = length {
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    }
    if let Some(value) = disposition.and_then(|d| HeaderValue::from_str(&d).ok()) {
        headers.insert(header::CONTENT_DISPOSITION, value);
    }
    Ok(response)
}

fn mime(name: &str) -> &'static str {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mov" => "video/quicktime",
        "m4a" => "audio/mp4",
        "mp3" => "audio/mpeg",
        "opus" | "ogg" => "audio/ogg",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
}

/// RFC 5987 encoding for a `filename*` value.
fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[derive(Serialize)]
struct CookieSite {
    domain: String,
    updated_at: i64,
}

async fn cookies(State(queue): State<Queue>) -> Result<Json<Vec<CookieSite>>> {
    let sites = db::cookie_domains(&queue.db())?;
    Ok(Json(
        sites
            .into_iter()
            .map(|(domain, updated_at)| CookieSite { domain, updated_at })
            .collect(),
    ))
}

/// Stores the cookies of a `cookies.txt` file, replacing those of the sites
/// it names, and returns those sites.
async fn import_cookies(State(queue): State<Queue>, body: String) -> Result<Json<Vec<String>>> {
    let sites = crate::engine::parse_cookies_txt(&body);
    if sites.is_empty() {
        return Err(ApiError(
            StatusCode::UNPROCESSABLE_ENTITY,
            "This is not a cookies.txt file: export it from your browser in the Netscape format."
                .into(),
        ));
    }
    db::set_cookies(&mut queue.db(), &sites)?;
    Ok(Json(sites.into_keys().collect()))
}

async fn delete_all_cookies(State(queue): State<Queue>) -> Result<StatusCode> {
    db::delete_all_cookies(&queue.db())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_cookie(State(queue): State<Queue>, Path(site): Path<String>) -> Result<StatusCode> {
    if db::delete_cookie(&queue.db(), &site)? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError(
            StatusCode::NOT_FOUND,
            "There is no cookie for this site.".into(),
        ))
    }
}

async fn tools(State(queue): State<Queue>) -> Json<Status> {
    Json(queue.tools.status())
}

/// Starts a check for new versions; the caller reads the result from
/// `GET /api/tools` once `checking` is false.
async fn check_tools(State(queue): State<Queue>) -> (StatusCode, Json<Status>) {
    (StatusCode::ACCEPTED, Json(queue.tools.check_now()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn app(root: &std::path::Path) -> (Router, Queue) {
        let config = crate::queue::Config {
            data_dir: root.join("data"),
            downloads_dir: root.join("downloads"),
            yt_dlp: "yt-dlp".into(),
            gallery_dl: "gallery-dl".into(),
            python: "python3".into(),
            parallel: 1,
            vpn_interface: None,
            torrent_port: 0,
        };
        let conn = rusqlite::Connection::open_in_memory().expect("db");
        crate::db::tests::migrate_for_tests(&conn);
        let queue = Queue::new(config, conn);
        (router(queue.clone()), queue)
    }

    async fn call(
        app: &Router,
        method: &str,
        uri: &str,
        body: Option<&str>,
    ) -> (StatusCode, String) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.unwrap_or_default().to_string()))
            .expect("request");
        let response = app.clone().oneshot(request).await.expect("response");
        let status = response.status();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        (status, String::from_utf8_lossy(&bytes).into_owned())
    }

    #[tokio::test]
    async fn adding_a_link_queues_it_with_its_engine() {
        let root = tempfile::tempdir().expect("dir");
        let (app, _) = app(root.path());
        let (status, body) = call(
            &app,
            "POST",
            "/api/downloads",
            Some(r#"{"url":" https://i.redd.it/a.gif "}"#),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let item: serde_json::Value = serde_json::from_str(&body).expect("json");
        assert_eq!(
            (
                item["status"].as_str(),
                item["engine"].as_str(),
                item["site"].as_str()
            ),
            (Some("queued"), Some("gallery-dl"), Some("i.redd.it"))
        );
        let (status, body) = call(&app, "GET", "/api/downloads", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            serde_json::from_str::<Vec<serde_json::Value>>(&body)
                .expect("json")
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn many_links_join_the_queue_together_or_not_at_all() {
        let root = tempfile::tempdir().expect("dir");
        let (app, queue) = app(root.path());
        let add = |links: serde_json::Value| {
            let app = app.clone();
            let body = serde_json::json!({"links": links, "choices": {
                "media": "audio", "quality": "best", "video_format": "mp4",
                "audio_format": "mp3", "subtitles": false
            }})
            .to_string();
            async move { call(&app, "POST", "/api/downloads/batch", Some(&body)).await }
        };
        let bad = serde_json::json!([{"url": "https://ex.ample/1"}, {"url": "ftp://x"}]);
        assert_eq!(add(bad).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        let many = vec![serde_json::json!({"url": "https://ex.ample/1"}); playlist::LIMIT + 1];
        assert_eq!(add(many.into()).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            add(serde_json::json!([])).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert!(db::list(&queue.db()).expect("list").is_empty());

        let long = "a".repeat(400);
        let good = serde_json::json!([
            {"url": "https://ex.ample/1", "title": long},
            {"url": "https://i.redd.it/a.gif", "title": " "}
        ]);
        let (status, body) = add(good).await;
        assert_eq!(
            (status, body.as_str()),
            (StatusCode::CREATED, r#"{"added":2}"#)
        );
        let items = db::list(&queue.db()).expect("list");
        let title = items[0].title.as_deref().expect("title");
        assert_eq!(title.len(), TITLE_LIMIT);
        assert_eq!(
            (items[1].title.as_deref(), items[1].engine.as_str()),
            (None, "gallery-dl")
        );
        for item in &items {
            assert_eq!(item.choices.media, choices::Media::Audio);
        }
    }

    #[tokio::test]
    async fn a_playlist_is_read_from_a_web_link_only() {
        let root = tempfile::tempdir().expect("dir");
        let queue = crate::queue::tests::fake_queue(root.path());
        let app = router(queue);
        let read = |url: &str| {
            let (app, body) = (app.clone(), serde_json::json!({ "url": url }).to_string());
            async move { call(&app, "POST", "/api/playlist", Some(&body)).await }
        };
        assert_eq!(read("--exec=rm").await.0, StatusCode::UNPROCESSABLE_ENTITY);
        let (status, body) = read("https://ex.ample/login").await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body.contains("cookie in Settings"), "{body}");
        let (status, body) = read("https://ex.ample/image").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, r#"{"title":null,"entries":[],"more":false}"#);
    }

    #[tokio::test]
    async fn the_number_of_parallel_downloads_starts_from_the_container() {
        let root = tempfile::tempdir().expect("dir");
        let (app, _) = app(root.path());
        let get = || call(&app, "GET", "/api/settings", None);
        assert_eq!(get().await.1, r#"{"parallel":1}"#);
        for (parallel, expected) in [
            (0, StatusCode::UNPROCESSABLE_ENTITY),
            (6, StatusCode::UNPROCESSABLE_ENTITY),
            (5, StatusCode::OK),
        ] {
            let body = serde_json::json!({ "parallel": parallel }).to_string();
            let (status, _) = call(&app, "PUT", "/api/settings", Some(&body)).await;
            assert_eq!(status, expected, "{parallel}");
        }
        assert_eq!(get().await.1, r#"{"parallel":5}"#);
    }

    #[tokio::test]
    async fn the_choices_of_a_link_stay_for_the_next() {
        let root = tempfile::tempdir().expect("dir");
        let (app, queue) = app(root.path());
        let (_, body) = call(&app, "GET", "/api/choices", None).await;
        let mut choices: serde_json::Value = serde_json::from_str(&body).expect("json");
        assert_eq!(
            choices,
            serde_json::json!({
                "media": "video",
                "quality": "best",
                "video_format": "mp4",
                "audio_format": "m4a",
                "subtitles": false
            })
        );
        choices["media"] = "audio".into();
        choices["quality"] = "720p".into();
        for link in [
            serde_json::json!({"url": "https://ex.ample/1", "choices": choices}),
            serde_json::json!({"url": "https://ex.ample/2"}),
        ] {
            let (status, body) =
                call(&app, "POST", "/api/downloads", Some(&link.to_string())).await;
            assert_eq!(status, StatusCode::CREATED, "{body}");
        }
        let (_, body) = call(&app, "GET", "/api/choices", None).await;
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&body).expect("json"),
            choices
        );
        for item in db::list(&queue.db()).expect("list") {
            assert_eq!(serde_json::json!(item.choices), choices, "{}", item.url);
        }

        choices["quality"] = "--exec=rm".into();
        let link = serde_json::json!({"url": "https://ex.ample/3", "choices": choices});
        let (status, _) = call(&app, "POST", "/api/downloads", Some(&link.to_string())).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(db::list(&queue.db()).expect("list").len(), 2);
    }

    #[tokio::test]
    async fn refuses_what_is_not_a_web_link() {
        let root = tempfile::tempdir().expect("dir");
        let (app, _) = app(root.path());
        let (status, body) = call(
            &app,
            "POST",
            "/api/downloads",
            Some(r#"{"url":"--exec rm"}"#),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body.contains("not a web link"), "{body}");
    }

    #[tokio::test]
    async fn pause_resume_and_remove_follow_the_status() {
        let root = tempfile::tempdir().expect("dir");
        let (app, queue) = app(root.path());
        db::insert(&queue.db(), "a", "https://x.com/a", "x.com", "yt-dlp").expect("insert");
        assert_eq!(
            call(&app, "POST", "/api/downloads/a/resume", None).await.0,
            StatusCode::CONFLICT
        );
        assert_eq!(
            call(&app, "POST", "/api/downloads/a/pause", None).await.0,
            StatusCode::OK
        );
        let (status, body) = call(&app, "POST", "/api/downloads/a/resume", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains(r#""status":"queued""#), "{body}");
        assert_eq!(
            call(&app, "DELETE", "/api/downloads/a", None).await.0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            call(&app, "DELETE", "/api/downloads/a", None).await.0,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn serves_a_finished_file_as_an_attachment() {
        let root = tempfile::tempdir().expect("dir");
        let (app, queue) = app(root.path());
        std::fs::create_dir_all(root.path().join("downloads")).expect("dir");
        std::fs::write(root.path().join("downloads/Cat é.gif"), b"GIF89a").expect("file");
        db::insert(
            &queue.db(),
            "a",
            "https://i.redd.it/a.gif",
            "i.redd.it",
            "gallery-dl",
        )
        .expect("insert");
        let files = [crate::db::File {
            path: "Cat é.gif".into(),
            size: 6,
        }];
        db::finish(&mut queue.db(), "a", &files, None).expect("finish");

        let request = Request::get("/api/downloads/a/files/0")
            .body(Body::empty())
            .expect("request");
        let response = app.clone().oneshot(request).await.expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "image/gif");
        assert_eq!(
            response.headers()[header::CONTENT_DISPOSITION],
            "attachment; filename*=UTF-8''Cat%20%C3%A9.gif"
        );
        assert_eq!(
            call(&app, "GET", "/api/downloads/a/thumbnail", None).await,
            (StatusCode::OK, "GIF89a".into())
        );
        assert_eq!(
            call(&app, "GET", "/api/downloads/a/files/1", None).await.0,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn cookie_values_never_leave_the_server() {
        let root = tempfile::tempdir().expect("dir");
        let (app, _) = app(root.path());
        let file = ".reddit.com\tTRUE\t/\tTRUE\t0\treddit_session\ts3cret\n";
        let (status, body) = call(&app, "PUT", "/api/cookies", Some("name=value")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        let (status, body) = call(&app, "PUT", "/api/cookies", Some(file)).await;
        assert_eq!(
            (status, body.as_str()),
            (StatusCode::OK, r#"["reddit.com"]"#)
        );
        let (status, body) = call(&app, "GET", "/api/cookies", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            body.contains(r#""domain":"reddit.com""#) && !body.contains("s3cret"),
            "{body}"
        );
        assert_eq!(
            call(&app, "DELETE", "/api/cookies/reddit.com", None)
                .await
                .0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            call(&app, "DELETE", "/api/cookies/reddit.com", None)
                .await
                .0,
            StatusCode::NOT_FOUND
        );
        call(&app, "PUT", "/api/cookies", Some(file)).await;
        assert_eq!(
            call(&app, "DELETE", "/api/cookies", None).await.0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            call(&app, "GET", "/api/cookies", None).await,
            (StatusCode::OK, "[]".into())
        );
    }

    #[tokio::test]
    async fn the_summary_has_the_fields_the_dashboard_reads() {
        let root = tempfile::tempdir().expect("dir");
        let (app, queue) = app(root.path());
        db::insert(&queue.db(), "a", "https://x.com/a", "x.com", "yt-dlp").expect("insert");
        assert_eq!(
            call(&app, "GET", "/api/summary", None).await,
            (
                StatusCode::OK,
                r#"{"active":0,"queued":1,"failed":0,"speed":0}"#.into()
            )
        );
    }

    #[test]
    fn file_names_are_encoded_for_the_header() {
        assert_eq!(
            percent_encode("Clip [x] é.mp4"),
            "Clip%20%5Bx%5D%20%C3%A9.mp4"
        );
    }

    #[test]
    fn mime_follows_the_extension() {
        assert_eq!(mime("a.GIF"), "image/gif");
        assert_eq!(mime("a.mp4"), "video/mp4");
        assert_eq!(mime("noext"), "application/octet-stream");
    }

    #[tokio::test]
    async fn a_check_is_accepted_and_shown_as_running() {
        let root = tempfile::tempdir().expect("dir");
        let (app, _) = app(root.path());
        let (status, body) = call(&app, "GET", "/api/tools", None).await;
        assert_eq!(status, StatusCode::OK);
        let before: serde_json::Value = serde_json::from_str(&body).expect("json");
        assert_eq!(
            before,
            serde_json::json!({
                "tools": [
                    {"name": "yt-dlp", "version": null, "failure": null},
                    {"name": "gallery-dl", "version": null, "failure": null}
                ],
                "checked_at": null,
                "checking": false
            })
        );
        let (status, _) = call(&app, "POST", "/api/tools/check", None).await;
        assert_eq!(status, StatusCode::ACCEPTED);
        let (_, body) = call(&app, "GET", "/api/tools", None).await;
        assert!(body.contains(r#""checking":true"#), "{body}");
    }

    /// A request with a body that is not JSON, sent as it is.
    async fn upload(app: &Router, bytes: Vec<u8>) -> (StatusCode, serde_json::Value) {
        let request = Request::post("/api/torrents/file")
            .body(Body::from(bytes))
            .expect("request");
        let response = app.clone().oneshot(request).await.expect("response");
        let status = response.status();
        let body = response.into_body().collect().await.expect("body");
        let body = serde_json::from_slice(&body.to_bytes()).expect("json");
        (status, body)
    }

    const TORRENT: &[u8] =
        b"d4:infod6:lengthi100e4:name5:a.iso12:piece lengthi16384e6:pieces20:aaaaaaaaaaaaaaaaaaaaee";

    #[tokio::test]
    async fn a_torrent_file_is_read_then_added_with_the_consent() {
        let root = tempfile::tempdir().expect("dir");
        let (app, queue) = app(root.path());
        let (status, body) = upload(&app, b"<html>".to_vec()).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body["error"], "This is not a torrent file.");
        let (status, body) = upload(&app, vec![0; 10_000_001]).await;
        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{body}");

        let (status, draft) = upload(&app, TORRENT.to_vec()).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            (&draft["name"], &draft["files"]),
            (
                &serde_json::json!("a.iso"),
                &serde_json::json!([{"index": 0, "path": "a.iso", "size": 100}])
            )
        );
        let mut request = serde_json::json!({"hash": draft["hash"], "files": [0]});
        let (status, _) = call(&app, "POST", "/api/torrents", Some(&request.to_string())).await;
        assert_eq!(status, StatusCode::PRECONDITION_REQUIRED);
        request["without_vpn"] = true.into();
        let (status, body) = call(&app, "POST", "/api/torrents", Some(&request.to_string())).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        let item: serde_json::Value = serde_json::from_str(&body).expect("json");
        assert_eq!(item["torrent"]["ratio_limit"], 2.0);

        let (status, body) = upload(&app, TORRENT.to_vec()).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(body["error"], "This torrent is already in the list.");
        request["hash"] = "0".repeat(40).into();
        let (status, _) = call(&app, "POST", "/api/torrents", Some(&request.to_string())).await;
        assert_eq!(status, StatusCode::GONE);

        let id = item["id"].as_str().expect("id");
        let place = queue.config.downloads_dir.join("a.iso");
        assert!(place.exists());
        let (status, _) = call(&app, "DELETE", &format!("/api/downloads/{id}"), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert!(!place.exists());
        let (_, list) = call(&app, "GET", "/api/downloads", None).await;
        assert_eq!(list, "[]");
    }

    #[tokio::test]
    async fn seeding_is_stopped_restarted_and_limited() {
        let root = tempfile::tempdir().expect("dir");
        let (app, queue) = app(root.path());
        let hash = queue.read_torrent(TORRENT.to_vec()).expect("draft").hash;
        let added = queue.add_torrent(&hash, &[0], true).await;
        let uri = format!("/api/downloads/{}/seeding", added.expect("added").id);
        let change = |body: &'static str| call(&app, "PATCH", &uri, Some(body));
        assert_eq!(change(r#"{"active":false}"#).await.0, StatusCode::CONFLICT);
        let id = uri.split('/').nth(3).expect("id").to_string();
        db::finish(&mut queue.db(), &id, &[], None).expect("finish");

        let (status, body) = change(r#"{"active":false}"#).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains(r#""stopped":"user""#), "{body}");
        let (_, body) = change(r#"{"active":true,"limit":"own","ratio":3}"#).await;
        assert!(
            body.contains(r#""stopped":null"#) && body.contains(r#""ratio_limit":3.0"#),
            "{body}"
        );
        let statement = "UPDATE torrents SET without_vpn = 0";
        queue.db().execute(statement, []).expect("update");
        change(r#"{"active":true,"without_vpn":true}"#).await;
        let allowed: bool = queue
            .db()
            .query_row("SELECT without_vpn FROM torrents", [], |row| row.get(0))
            .expect("row");
        assert!(allowed, "the consent is stored");
        for wrong in [r#"{"limit":"own"}"#, r#"{"limit":"own","ratio":0}"#] {
            assert_eq!(change(wrong).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        }
        db::insert(&queue.db(), "web", "https://x.com/a", "x.com", "yt-dlp").expect("insert");
        let (status, _) = call(&app, "PATCH", "/api/downloads/web/seeding", Some("{}")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_magnet_is_refused_or_needs_the_consent() {
        let root = tempfile::tempdir().expect("dir");
        let (app, _) = app(root.path());
        let uri = "/api/torrents/magnet";
        let (status, _) = call(&app, "POST", uri, Some(r#"{"magnet":"magnet:?dn=x"}"#)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        let magnet = format!("magnet:?xt=urn:btih:{}", "a".repeat(40));
        let body = serde_json::json!({ "magnet": magnet }).to_string();
        let (status, _) = call(&app, "POST", uri, Some(&body)).await;
        assert_eq!(status, StatusCode::PRECONDITION_REQUIRED);
    }

    #[tokio::test]
    async fn torrent_settings_are_read_saved_and_checked() {
        let root = tempfile::tempdir().expect("dir");
        let (app, _) = app(root.path());
        let (status, body) = call(&app, "GET", "/api/torrents", None).await;
        assert_eq!(status, StatusCode::OK);
        let found: serde_json::Value = serde_json::from_str(&body).expect("json");
        assert_eq!(
            found,
            serde_json::json!({
                "vpn": "unset",
                "port": 0,
                "reachable": false,
                "settings": {
                    "ask_without_vpn": true,
                    "ratio": 2.0,
                    "days": 7,
                    "download_limit": null,
                    "upload_limit": null
                }
            })
        );
        let mut new = found["settings"].clone();
        new["upload_limit"] = 1_000_000.into();
        new["ratio"] = serde_json::Value::Null;
        let uri = "/api/torrents/settings";
        let (status, _) = call(&app, "PUT", uri, Some(&new.to_string())).await;
        assert_eq!(status, StatusCode::OK);
        let (_, body) = call(&app, "GET", "/api/torrents", None).await;
        assert!(body.contains(r#""upload_limit":1000000"#), "{body}");
        new["upload_limit"] = 5.into();
        let (status, _) = call(&app, "PUT", uri, Some(&new.to_string())).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }
}
