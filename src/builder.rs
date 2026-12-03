use crate::{parse_markdown, parser::render_markdown, Content, Renderer};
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
        if self.output_dir.exists() {
            fs::remove_dir_all(&self.output_dir)?;
        }
        self.build_pages()?;
        self.copy_static()
    }

    pub(crate) fn build_pages(&self) -> Result<()> {
        let mut recent = Vec::new();
        for (dir, title) in [("notes", "Notes"), ("places", "Places")] {
            let mut items = self.collection_items(Path::new(dir), false)?;
            items.sort_by_key(|item| std::cmp::Reverse(item.frontmatter.published_at));
            self.write_listing(&format!("/{dir}"), title, title, &items)?;
            recent.extend(items);
        }
        recent.sort_by_key(|item| std::cmp::Reverse(item.frontmatter.published_at));
        recent.truncate(8);
        self.write_listing("/", "Home", "Lately", &recent)?;

        // Only these standalone files have public pages. Other drafts stay private.
        for (slug, title) in [("now", "Now"), ("future", "Future")] {
            let source = self.source_dir.join("pages").join(format!("{slug}.md"));
            let markdown =
                fs::read_to_string(&source).with_context(|| source.display().to_string())?;
            let path = format!("/{slug}");
            let mut ctx = self.page_context(&path, title);
            ctx.insert("content", &render_markdown(&markdown));
            self.write_html(&path, &self.renderer.tera.render("page.html", &ctx)?)?;
        }
        Ok(())
    }

    fn collection_items(&self, dir: &Path, skip_parent_index: bool) -> Result<Vec<Content>> {
        let mut items = Vec::new();
        for entry in fs::read_dir(self.source_dir.join(dir))? {
            let entry = entry?;
            let relative = dir.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                // index.md has two roles: a detail URL and metadata for its parent’s card.
                let mut index = self.write_post(&relative.join("index.md"))?;
                index.path.truncate(index.path.len() - "/index".len());
                let mut children = self.collection_items(&relative, true)?;
                children.sort_by_key(|item| item.frontmatter.published_at);
                let title = &index.frontmatter.title;
                self.write_listing(&index.path, title, title, &children)?;
                items.push(index);
            } else if relative.extension().is_some_and(|ext| ext == "md")
                && !(skip_parent_index && entry.file_name() == "index.md")
            {
                items.push(self.write_post(&relative)?);
            }
        }
        Ok(items)
    }

    fn write_post(&self, relative: &Path) -> Result<Content> {
        let source = self.source_dir.join(relative);
        let markdown = fs::read_to_string(&source).with_context(|| source.display().to_string())?;
        let mut content = parse_markdown(&markdown, relative)
            .with_context(|| format!("Invalid content in {}", source.display()))?;
        self.write_html(&content.path, &self.renderer.render_content(&content)?)?;
        // Listings need only metadata once the detail page has been written.
        content.html = String::new();
        Ok(content)
    }

    fn write_html(&self, url: &str, html: &str) -> Result<()> {
        let dir = self.output_dir.join(url.trim_start_matches('/'));
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("index.html"), html)?;
        Ok(())
    }

    fn copy_static(&self) -> Result<()> {
        let static_dir = Path::new("static");
        for entry in WalkDir::new(static_dir) {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type().is_file() {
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

    fn page_context(&self, path: &str, title: &str) -> tera::Context {
        let mut ctx = tera::Context::new();
        ctx.insert("current_path", path);
        ctx.insert("title", title);
        ctx.insert("dev_mode", &self.renderer.dev_mode);
        ctx
    }

    fn write_listing(
        &self,
        path: &str,
        title: &str,
        heading: &str,
        items: &[Content],
    ) -> Result<()> {
        let mut ctx = self.page_context(path, title);
        ctx.insert("heading", heading);
        ctx.insert("items", items);
        self.write_html(path, &self.renderer.tera.render("listing.html", &ctx)?)
    }
}
