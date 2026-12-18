//! The HTTP API under `/api`, described in `docs/openapi.yaml`.

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio_util::io::ReaderStream;

use crate::db::{self, Download};
use crate::queue::Queue;
use crate::routing;

pub fn router(queue: Queue) -> Router {
    Router::new()
        .route("/api/downloads", get(list).post(add))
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
        .with_state(queue)
}

/// A failed request: the status and a sentence the interface can show.
pub struct ApiError(StatusCode, String);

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

fn not_found() -> ApiError {
    ApiError(
        StatusCode::NOT_FOUND,
        "This download does not exist.".into(),
    )
}

type Result<T> = std::result::Result<T, ApiError>;

async fn list(State(queue): State<Queue>) -> Result<Json<Vec<Download>>> {
    Ok(Json(db::list(&queue.db())?))
}

#[derive(Deserialize)]
struct NewDownload {
    url: String,
}

async fn add(
    State(queue): State<Queue>,
    Json(body): Json<NewDownload>,
) -> Result<(StatusCode, Json<Download>)> {
    let url = routing::parse_link(&body.url).ok_or_else(|| {
        ApiError(
            StatusCode::UNPROCESSABLE_ENTITY,
            "This is not a web link (http or https).".into(),
        )
    })?;
    let id = uuid::Uuid::new_v4().to_string();
    let site = routing::site(&url);
    let item = {
        let conn = queue.db();
        db::insert(
            &conn,
            &id,
            url.as_str(),
            &site,
            routing::first_engine(&url).as_str(),
        )?;
        db::get(&conn, &id)?.ok_or_else(not_found)?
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
    Ok(Json(item))
}

/// Puts a paused or failed download back in the queue.
async fn resume(State(queue): State<Queue>, Path(id): Path<String>) -> Result<Json<Download>> {
    let item = transition(&queue, &id, &["paused", "failed"], "queued")?;
    queue.wake();
    Ok(Json(item))
}

/// Removes a download from the list and deletes its files.
async fn remove(State(queue): State<Queue>, Path(id): Path<String>) -> Result<StatusCode> {
    let item = {
        let conn = queue.db();
        let item = db::get(&conn, &id)?.ok_or_else(not_found)?;
        db::delete(&conn, &id)?;
        // Under the same lock, so the queue cannot start it in between.
        queue.stop(&id);
        item
    };
    queue.remove_files(&item, true).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn file(
    State(queue): State<Queue>,
    Path((id, index)): Path<(String, usize)>,
) -> Result<Response> {
    let item = db::get(&queue.db(), &id)?.ok_or_else(not_found)?;
    let entry = item.files.get(index).ok_or_else(not_found)?;
    let path = queue.config.downloads_dir.join(&entry.path);
    let disposition = format!(
        "attachment; filename*=UTF-8''{}",
        percent_encode(&entry.path)
    );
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
            parallel: 1,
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
}
