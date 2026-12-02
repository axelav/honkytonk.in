use crate::Builder;
use anyhow::{Context, Result};
use axum::{
    extract::{ws::WebSocketUpgrade, Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::{path::Path, sync::Arc, time::Duration};
use tempfile::TempDir;
use tokio::sync::watch;
use tower_http::services::ServeDir;

type Preview = watch::Receiver<Arc<TempDir>>;

#[derive(Clone, Copy, Default)]
struct Revisions {
    pages: u64,
    assets: u64,
}

pub struct DevServer {
    _watcher: RecommendedWatcher,
    edits: watch::Receiver<Revisions>,
    initial: TempDir,
    port: u16,
}

impl DevServer {
    pub fn new(port: u16) -> Result<Self> {
        let (tx, edits) = watch::channel(Revisions::default());
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<Event>| match event {
                Ok(event) if event.need_rescan() || !event.kind.is_access() => {
                    let all = event.need_rescan() || event.paths.is_empty();
                    tx.send_modify(|rev| {
                        if all || event.paths.iter().any(|p| !p.starts_with("static")) {
                            rev.pages += 1;
                        }
                        if all || event.paths.iter().any(|p| p.starts_with("static")) {
                            rev.assets += 1;
                        }
                    });
                }
                Ok(_) => {}
                Err(e) => eprintln!("Watcher error: {e}"),
            })?;
        for dir in ["md", "templates", "static"] {
            watcher.watch(Path::new(dir), RecursiveMode::Recursive)?;
        }
        Ok(Self {
            _watcher: watcher,
            edits,
            initial: build_generation()?,
            port,
        })
    }

    pub async fn run(self) -> Result<()> {
        let (published, preview) = watch::channel(Arc::new(self.initial));
        let app = Router::new()
            .route("/__reload", get(ws_handler))
            .fallback(serve_file)
            .with_state(preview);

        let listener = tokio::net::TcpListener::bind(("127.0.0.1", self.port)).await?;

        println!("Dev server running at http://{}", listener.local_addr()?);
        println!("Watching for changes in md/, templates/, static/");

        tokio::select! {
            result = axum::serve(listener, app) => result?,
            result = rebuild(self.edits, published) => result?,
            result = tokio::signal::ctrl_c() => result?,
        }

        Ok(())
    }
}

fn build_generation() -> Result<TempDir> {
    let dir = tempfile::tempdir()?;
    Builder::with_dev_mode("md", dir.path(), true)?.build_pages()?;
    Ok(dir)
}

async fn rebuild(
    mut edits: watch::Receiver<Revisions>,
    published: watch::Sender<Arc<TempDir>>,
) -> Result<()> {
    let mut previous = Revisions::default();
    loop {
        edits.changed().await.context("File watcher stopped")?;
        // Editor saves often produce several create/rename/write events.
        tokio::time::sleep(Duration::from_millis(80)).await;
        let now = *edits.borrow_and_update();
        let pages_changed = now.pages != previous.pages;
        let assets_changed = now.assets != previous.assets;
        previous = now;
        if pages_changed {
            match tokio::task::spawn_blocking(build_generation).await? {
                Ok(dir) => {
                    published.send_replace(Arc::new(dir));
                    continue;
                }
                Err(e) => eprintln!("Build error: {e:#}"),
            }
        }
        if assets_changed {
            // The files are live; wake browsers without rebuilding pages.
            published.send_modify(|_| {});
        }
    }
}

async fn serve_file(State(preview): State<Preview>, req: Request) -> Response {
    // Keep this generation alive until ServeDir has opened the file. The
    // response body then owns its file handle, even after the next publish.
    let dir = Arc::clone(&preview.borrow());
    let mut files = ServeDir::new(dir.path())
        .redirect_to_trailing_slash(false)
        .fallback(ServeDir::new("static").redirect_to_trailing_slash(false));
    match files.try_call(req).await {
        Ok(response) => response.into_response(),
        Err(e) => {
            eprintln!("File error: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn ws_handler(State(mut preview): State<Preview>, ws: WebSocketUpgrade) -> Response {
    preview.mark_unchanged();
    ws.on_upgrade(move |mut socket| async move {
        loop {
            tokio::select! {
                changed = preview.changed() => {
                    if changed.is_err() || socket.send("reload".into()).await.is_err() {
                        break;
                    }
                }
                message = socket.recv() => {
                    if !matches!(message, Some(Ok(_))) {
                        break;
                    }
                }
            }
        }
    })
}
