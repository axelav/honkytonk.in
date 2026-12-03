use anyhow::Result;
use honkytonkin_generator::Builder;

fn main() -> Result<()> {
    let builder = Builder::new("md", "dist")?;
    builder.build()?;
    Ok(())
}
