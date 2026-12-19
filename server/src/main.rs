use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use axum::http::{header, HeaderValue};
use axum::Router;
use tokio_util::sync::CancellationToken;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;
use tracing_subscriber::EnvFilter;

mod api;
mod choices;
mod db;
mod engine;
mod history;
mod media;
mod playlist;
mod queue;
mod routing;
mod tools;
mod torrents;

use queue::{Config, Queue};

/// The torrent library logs the names and addresses of what it downloads.
const LOG: &str = "info,librqbit=off";

fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_string())
}

/// The name of a network interface, or `None` when it is empty.
fn interface(name: &str) -> Result<Option<String>, String> {
    let name = name.trim();
    if name.contains('/') || name.contains(char::is_whitespace) || name.starts_with('.') {
        return Err(
            "ONE_DL_VPN_INTERFACE must be the name of a network interface, like wg0".into(),
        );
    }
    Ok((!name.is_empty()).then(|| name.to_string()))
}

/// Creates `dir` and checks that one-dl can write in it, so a folder it
/// cannot write fails at start with the fix, not at the end of a download.
fn writable(dir: &Path, what: &str) -> Result<(), String> {
    let probe = dir.join(".one-dl-write-check");
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&probe, b""))
        .and_then(|()| std::fs::remove_file(&probe))
        .map_err(|e| {
            format!(
                "one-dl cannot write to its {what} folder {}: {e}. Make the folder mounted there writable by the user one-dl runs as (user id 1000 in the Docker image).",
                dir.display()
            )
        })
}

/// The files of the interface; any other path gets its page. Without the header
/// a browser keeps showing the old page for hours after an update.
fn interface_files(web: &Path) -> Router {
    let index = ServeFile::new(web.join("index.html"));
    Router::new()
        .fallback_service(ServeDir::new(web).fallback(index))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-cache"),
        ))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(LOG)))
        .init();

    let parallel: u32 = env("ONE_DL_PARALLEL", "2")
        .parse()
        .map_err(|_| "ONE_DL_PARALLEL must be a whole number, like 2")?;
    let config = Config {
        data_dir: PathBuf::from(env("ONE_DL_DATA", "/data")),
        downloads_dir: PathBuf::from(env("ONE_DL_DOWNLOADS", "/downloads")),
        yt_dlp: PathBuf::from("yt-dlp"),
        gallery_dl: PathBuf::from("gallery-dl"),
        python: PathBuf::from("python3"),
        parallel: parallel.max(1),
        vpn_interface: interface(&env("ONE_DL_VPN_INTERFACE", ""))?,
        torrent_port: env("ONE_DL_TORRENT_PORT", "4240")
            .parse()
            .map_err(|_| "ONE_DL_TORRENT_PORT must be a port number, like 4240")?,
    };
    let web = PathBuf::from(env("ONE_DL_WEB", "/app/web"));
    let port: u16 = env("ONE_DL_PORT", "8080")
        .parse()
        .map_err(|_| "ONE_DL_PORT must be a port number, like 8080")?;

    writable(&config.data_dir.join("work"), "data")?;
    writable(&config.downloads_dir, "download")?;
    let removed = config.remove_leftover_cookies()?;
    if removed > 0 {
        tracing::info!(
            removed,
            "[developer] Deleted cookie files left by a server that was killed"
        );
    }
    let conn = db::open(&config.data_dir.join("one-dl.sqlite"))?;
    let requeued = db::requeue_interrupted(&conn)?;
    if requeued > 0 {
        tracing::info!(
            requeued,
            "Downloads stopped by the last shutdown are back in the queue"
        );
    }

    let queue = Queue::new(config, conn);
    queue.tools.restore().await;
    let app = api::router(queue.clone()).fallback_service(interface_files(&web));

    let shutdown = CancellationToken::new();
    let updates = tokio::spawn(queue.tools.clone().run(shutdown.clone()));
    let torrents = tokio::spawn(queue.clone().run_torrents(shutdown.clone()));
    let runner = tokio::spawn(queue.run(shutdown.clone()));
    let address = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!(%address, "one-dl is listening");
    let stopping = shutdown.clone();
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            stop_signal().await;
            // Downloads stop at once: an open file stream can keep the HTTP
            // server waiting past Docker's stop timeout.
            stopping.cancel();
        })
        .await?;
    shutdown.cancel();
    runner.await?;
    torrents.await?;
    updates.await?;
    Ok(())
}

async fn stop_signal() {
    let interrupt = tokio::signal::ctrl_c();
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "[developer] Cannot listen for the stop signal");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        result = interrupt => if let Err(error) = result {
            tracing::error!(%error, "[developer] Cannot listen for Ctrl-C");
        },
        _ = terminate => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    #[tokio::test]
    async fn a_browser_asks_again_for_the_page_after_an_update() {
        let root = tempfile::tempdir().expect("dir");
        std::fs::write(root.path().join("index.html"), b"page").expect("page");
        std::fs::write(root.path().join("app.js"), b"code").expect("code");
        for path in ["/", "/settings", "/app.js"] {
            let request = Request::get(path).body(Body::empty()).expect("request");
            let response = interface_files(root.path())
                .oneshot(request)
                .await
                .expect("response");
            assert!(response.status().is_success(), "{path}");
            assert_eq!(response.headers()[header::CACHE_CONTROL], "no-cache");
        }
    }

    #[test]
    fn an_empty_vpn_interface_is_none_and_a_path_is_refused() {
        assert_eq!(interface(""), Ok(None));
        assert_eq!(interface(" wg0 "), Ok(Some("wg0".into())));
        for wrong in ["../wg0", "a b", ".."] {
            assert!(interface(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_named_with_the_fix() {
        let root = tempfile::tempdir().expect("dir");
        writable(&root.path().join("downloads"), "download").expect("writable");
        let file = root.path().join("file");
        std::fs::write(&file, b"").expect("file");
        let error = writable(&file.join("downloads"), "download").expect_err("not a folder");
        assert!(
            error.contains("download folder") && error.contains("writable by the user"),
            "{error}"
        );
    }
}
