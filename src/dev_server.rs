use crate::Builder;
use anyhow::Result;
use axum::{
    response::Html,
    routing::get,
    Router,
};
use notify::{Config, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::Path;
use std::sync::Arc;
use tokio::sync::mpsc;
use tower_http::services::ServeDir;

pub struct DevServer {
    builder: Arc<Builder>,
    port: u16,
}

impl DevServer {
    pub fn new(port: u16) -> Result<Self> {
        let builder = Builder::new("md", "dist")?;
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
            .route("/__reload", get(reload_handler))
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
            Ok(_) => println!("Rebuild complete"),
            Err(e) => eprintln!("Build error: {}", e),
        }
    }

    Ok(())
}

async fn reload_handler() -> Html<&'static str> {
    Html("<script>location.reload()</script>")
}
