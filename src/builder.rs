use crate::{parse_markdown, Content, Renderer};
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct Builder {
    source_dir: PathBuf,
    output_dir: PathBuf,
    renderer: Renderer,
}

impl Builder {
    pub fn new(source_dir: impl AsRef<Path>, output_dir: impl AsRef<Path>) -> Result<Self> {
        Self::with_dev_mode(source_dir, output_dir, false)
    }

    pub fn with_dev_mode(
        source_dir: impl AsRef<Path>,
        output_dir: impl AsRef<Path>,
        dev_mode: bool,
    ) -> Result<Self> {
        let renderer = Renderer::with_dev_mode("templates", dev_mode)?;

        Ok(Self {
            source_dir: source_dir.as_ref().to_path_buf(),
            output_dir: output_dir.as_ref().to_path_buf(),
            renderer,
        })
    }

    pub fn build(&self) -> Result<()> {
        println!("Building site...");

        // Clean output directory
        if self.output_dir.exists() {
            fs::remove_dir_all(&self.output_dir)?;
        }
        fs::create_dir_all(&self.output_dir)?;

        // Find and process all markdown files
        let contents = self.collect_content()?;
        println!("Found {} content files", contents.len());

        // Render each content file
        for content in &contents {
            self.render_content(content)?;
        }

        // Render collection indexes
        self.render_collection_index(&contents, "notes")?;
        self.render_collection_index(&contents, "places")?;

        // Render home page
        self.render_home(&contents)?;

        // Copy static assets
        self.copy_static()?;

        println!("Build complete! Output in {}", self.output_dir.display());
        Ok(())
    }

    fn collect_content(&self) -> Result<Vec<Content>> {
        let mut contents = Vec::new();

        for entry in WalkDir::new(&self.source_dir)
            .follow_links(true)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let path = entry.path();

            if path.extension().and_then(|s| s.to_str()) == Some("md") {
                let source = fs::read_to_string(path)
                    .with_context(|| format!("Failed to read {}", path.display()))?;

                match parse_markdown(&source, path) {
                    Ok(content) => contents.push(content),
                    Err(e) => eprintln!("Warning: failed to parse {}: {}", path.display(), e),
                }
            }
        }

        Ok(contents)
    }

    fn render_content(&self, content: &Content) -> Result<()> {
        let html = self.renderer.render_content(content)?;

        // Determine output path: /notes/foo -> dist/notes/foo/index.html
        let output_path = self
            .output_dir
            .join(content.path.trim_start_matches('/'))
            .join("index.html");

        // Create parent directories
        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent)?;
        }

        // Write HTML
        fs::write(&output_path, html)?;
        println!("  Rendered {}", content.path);

        Ok(())
    }

    fn copy_static(&self) -> Result<()> {
        let static_dir = Path::new("static");
        if !static_dir.exists() {
            return Ok(());
        }

        for entry in WalkDir::new(static_dir)
            .follow_links(true)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let path = entry.path();
            if path.is_file() {
                let rel_path = path.strip_prefix(static_dir)?;
                let dest = self.output_dir.join(rel_path);

                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent)?;
                }

                fs::copy(path, &dest)?;
            }
        }

        println!("  Copied static assets");
        Ok(())
    }

    fn render_collection_index(&self, all_contents: &[Content], collection: &str) -> Result<()> {
        let mut items: Vec<_> = all_contents
            .iter()
            .filter(|c| c.collection == collection)
            .collect();

        // Sort by published_at descending
        items.sort_by(|a, b| b.frontmatter.published_at.cmp(&a.frontmatter.published_at));

        let mut context = tera::Context::new();
        context.insert("items", &items);
        context.insert("current_path", &format!("/{}", collection));
        context.insert("dev_mode", &self.renderer.dev_mode);

        let template_name = format!("{}_list.html", collection);
        let html = self.renderer.tera.render(&template_name, &context)?;

        let output_path = self.output_dir.join(collection).join("index.html");
        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&output_path, html)?;

        println!("  Rendered /{} index", collection);
        Ok(())
    }

    fn render_home(&self, all_contents: &[Content]) -> Result<()> {
        let mut items: Vec<_> = all_contents.iter().collect();

        // Sort by published_at descending, take 8 most recent
        items.sort_by(|a, b| b.frontmatter.published_at.cmp(&a.frontmatter.published_at));
        items.truncate(8);

        let mut context = tera::Context::new();
        context.insert("items", &items);
        context.insert("current_path", "/");
        context.insert("dev_mode", &self.renderer.dev_mode);

        let html = self.renderer.tera.render("home.html", &context)?;

        let output_path = self.output_dir.join("index.html");
        fs::write(&output_path, html)?;

        println!("  Rendered / (home)");
        Ok(())
    }
}
