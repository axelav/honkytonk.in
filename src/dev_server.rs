use crate::Builder;
use anyhow::Result;
use axum::{
    extract::ws::{WebSocket, WebSocketUpgrade},
    response::IntoResponse,
    routing::get,
    Router,
};
use notify::{Config, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc;
use tower_http::services::ServeDir;

static RELOAD_COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct DevServer {
    builder: Arc<Builder>,
    port: u16,
}

impl DevServer {
    pub fn new(port: u16) -> Result<Self> {
        let builder = Builder::with_dev_mode("md", "dist", true)?;
        Ok(Self {
            builder: Arc::new(builder),
            port,
        })
    }

    pub async fn run(self) -> Result<()> {
        // Initial build
        self.builder.build()?;

        // Set up file watcher
        let builder = Arc::clone(&self.builder);
        tokio::spawn(async move {
            if let Err(e) = watch_and_rebuild(builder).await {
                eprintln!("Watcher error: {}", e);
            }
        });

        // Set up HTTP server
        let app = Router::new()
            .route("/__reload", get(ws_handler))
            .nest_service("/", ServeDir::new("dist"));

        let addr = format!("127.0.0.1:{}", self.port);
        let listener = tokio::net::TcpListener::bind(&addr).await?;

        println!("Dev server running at http://{}", addr);
        println!("Watching for changes in md/, templates/, static/");

        axum::serve(listener, app).await?;

        Ok(())
    }
}

async fn watch_and_rebuild(builder: Arc<Builder>) -> Result<()> {
    let (tx, mut rx) = mpsc::channel(100);

    let mut watcher: RecommendedWatcher = Watcher::new(
        move |res| {
            if let Ok(event) = res {
                let _ = tx.blocking_send(event);
            }
        },
        Config::default(),
    )?;

    watcher.watch(Path::new("md"), RecursiveMode::Recursive)?;
    watcher.watch(Path::new("templates"), RecursiveMode::Recursive)?;
    watcher.watch(Path::new("static"), RecursiveMode::NonRecursive)?;

    while let Some(_event) = rx.recv().await {
        println!("Change detected, rebuilding...");
        match builder.build() {
            Ok(_) => {
                println!("Rebuild complete");
                RELOAD_COUNTER.fetch_add(1, Ordering::Relaxed);
            }
            Err(e) => eprintln!("Build error: {}", e),
        }
    }

    Ok(())
}

async fn ws_handler(ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.on_upgrade(handle_socket)
}

async fn handle_socket(mut socket: WebSocket) {
    let mut last_counter = RELOAD_COUNTER.load(Ordering::Relaxed);

    loop {
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        let current = RELOAD_COUNTER.load(Ordering::Relaxed);
        if current != last_counter {
            if socket.send("reload".into()).await.is_err() {
                break;
            }
            last_counter = current;
        }
    }
}
