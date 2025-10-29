use anyhow::Result;
use honkytonkin_generator::DevServer;

#[tokio::main]
async fn main() -> Result<()> {
    let port = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(8000);

    let server = DevServer::new(port)?;
    server.run().await?;

    Ok(())
}
