# Rust Static Site Generator Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Build a custom static site generator in Rust that reads markdown files with frontmatter from `md/` directory and outputs HTML using Tera templates, with hot-reload dev server.

**Architecture:** Scan markdown files recursively, parse frontmatter + content, render through Tera templates based on file location, output to `dist/`. Dev server watches files and rebuilds incrementally with WebSocket hot reload.

**Tech Stack:** Rust, comrak (markdown), tera (templates), serde (frontmatter), notify (file watcher), axum (dev server), tokio (async runtime)

---

## Task 1: Project Setup

**Files:**

- Create: `Cargo.toml`
- Create: `.gitignore` (Rust-specific)
- Create: `README.md` (build instructions)

**Step 1: Initialize Cargo project**

```bash
cd /Users/axelav/s/honkytonk.in/.worktrees/rust-generator
cargo init --name honkytonkin_generator
```

**Step 2: Configure Cargo.toml with dependencies**

Edit `Cargo.toml`:

```toml
[package]
name = "honkytonkin_generator"
version = "0.1.0"
edition = "2021"

[[bin]]
name = "build"
path = "src/bin/build.rs"

[[bin]]
name = "dev"
path = "src/bin/dev.rs"

[dependencies]
comrak = "0.21"
tera = "1.19"
serde = { version = "1.0", features = ["derive"] }
serde_yaml = "0.9"
walkdir = "2.4"
anyhow = "1.0"
chrono = { version = "0.4", features = ["serde"] }

# Dev server dependencies
axum = "0.7"
tokio = { version = "1.35", features = ["full"] }
tower-http = { version = "0.5", features = ["fs", "trace"] }
notify = "6.1"
tracing = "0.1"
tracing-subscriber = "0.3"

[dev-dependencies]
tempfile = "3.9"
```

**Step 3: Update .gitignore for Rust**

The worktree should already have the main .gitignore. Create a Rust-specific one:

```bash
cat >> .gitignore << 'EOF'

# Rust build artifacts
/target
Cargo.lock

# Generated site
/dist
/_site
EOF
```

**Step 4: Verify project compiles**

```bash
cargo check
```

Expected: Success with "Checking honkytonkin_generator v0.1.0"

**Step 5: Commit project setup**

```bash
git add Cargo.toml .gitignore
git commit -m "chore: initialize Rust project with dependencies

Set up cargo project structure with:
- comrak for markdown parsing
- tera for templating
- axum for dev server
- notify for file watching"
```

---

## Task 2: Core Data Structures

**Files:**

- Create: `src/lib.rs`
- Create: `src/content.rs`

**Step 1: Define content types in src/content.rs**

```rust
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Frontmatter {
    pub title: String,
    pub published_at: NaiveDate,
    #[serde(default)]
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Content {
    pub frontmatter: Frontmatter,
    pub body: String,
    pub html: String,
    pub path: String,          // URL path like "/notes/foo"
    pub source_path: PathBuf,  // Filesystem path to .md file
    pub collection: String,    // "notes", "places", "pages"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentType {
    Note,
    Place,
    Page,
}

impl ContentType {
    pub fn from_path(path: &str) -> Self {
        if path.contains("notes") {
            Self::Note
        } else if path.contains("places") {
            Self::Place
        } else {
            Self::Page
        }
    }

    pub fn template_name(&self) -> &str {
        match self {
            Self::Note => "note.html",
            Self::Place => "place.html",
            Self::Page => "page.html",
        }
    }
}
```

**Step 2: Create lib.rs with module exports**

```rust
pub mod content;

pub use content::{Content, ContentType, Frontmatter};
```

**Step 3: Verify it compiles**

```bash
cargo check
```

Expected: Success

**Step 4: Commit data structures**

```bash
git add src/lib.rs src/content.rs
git commit -m "feat: add core content data structures

Define Frontmatter and Content types for markdown parsing"
```

---

## Task 3: Markdown Parsing

**Files:**

- Create: `src/parser.rs`
- Modify: `src/lib.rs`

**Step 1: Write test for markdown parsing**

Create `src/parser.rs`:

```rust
use crate::{Content, Frontmatter};
use anyhow::{Context, Result};
use comrak::{markdown_to_html, ComrakOptions};
use std::path::Path;

pub fn parse_markdown(source: &str, source_path: &Path) -> Result<Content> {
    // Split frontmatter and body
    let (frontmatter_str, body) = extract_frontmatter(source)?;

    // Parse frontmatter
    let frontmatter: Frontmatter = serde_yaml::from_str(&frontmatter_str)
        .context("Failed to parse frontmatter")?;

    // Render markdown to HTML
    let mut options = ComrakOptions::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    let html = markdown_to_html(body, &options);

    // Determine URL path and collection
    let path = url_path_from_source(source_path)?;
    let collection = collection_from_source(source_path)?;

    Ok(Content {
        frontmatter,
        body: body.to_string(),
        html,
        path,
        source_path: source_path.to_path_buf(),
        collection,
    })
}

fn extract_frontmatter(source: &str) -> Result<(String, &str)> {
    let source = source.trim();

    if !source.starts_with("---") {
        anyhow::bail!("Frontmatter must start with ---");
    }

    let after_first = &source[3..];
    let end_idx = after_first.find("\n---")
        .context("Could not find end of frontmatter (expected ---)")?;

    let frontmatter = &after_first[..end_idx];
    let body = &after_first[end_idx + 4..].trim_start();

    Ok((frontmatter.to_string(), body))
}

fn url_path_from_source(source_path: &Path) -> Result<String> {
    // Convert md/notes/foo.md -> /notes/foo
    // Convert md/places/bar/index.md -> /places/bar
    let path_str = source_path.to_str()
        .context("Invalid UTF-8 in path")?;

    let without_md = path_str.strip_prefix("md/")
        .or_else(|| path_str.strip_prefix("./md/"))
        .unwrap_or(path_str);

    let without_ext = without_md.strip_suffix(".md")
        .unwrap_or(without_md);

    let without_index = without_ext.strip_suffix("/index")
        .unwrap_or(without_ext);

    Ok(format!("/{}", without_index))
}

fn collection_from_source(source_path: &Path) -> Result<String> {
    let path_str = source_path.to_str()
        .context("Invalid UTF-8 in path")?;

    if path_str.contains("notes") {
        Ok("notes".to_string())
    } else if path_str.contains("places") {
        Ok("places".to_string())
    } else if path_str.contains("pages") {
        Ok("pages".to_string())
    } else {
        anyhow::bail!("Unknown collection for path: {}", path_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_extract_frontmatter() {
        let source = r#"---
title: Test Post
published_at: 2024-01-01
---

# Hello World"#;

        let (fm, body) = extract_frontmatter(source).unwrap();
        assert!(fm.contains("title: Test Post"));
        assert_eq!(body, "# Hello World");
    }

    #[test]
    fn test_parse_markdown() {
        let source = r#"---
title: Test Post
published_at: 2024-01-01
snippet: A test post
---

# Hello World

This is **bold**."#;

        let path = PathBuf::from("md/notes/test.md");
        let content = parse_markdown(source, &path).unwrap();

        assert_eq!(content.frontmatter.title, "Test Post");
        assert_eq!(content.path, "/notes/test");
        assert_eq!(content.collection, "notes");
        assert!(content.html.contains("<strong>bold</strong>"));
    }

    #[test]
    fn test_url_path_from_source() {
        assert_eq!(
            url_path_from_source(&PathBuf::from("md/notes/foo.md")).unwrap(),
            "/notes/foo"
        );
        assert_eq!(
            url_path_from_source(&PathBuf::from("md/places/bar/index.md")).unwrap(),
            "/places/bar"
        );
    }
}
```

**Step 2: Add parser module to lib.rs**

```rust
pub mod content;
pub mod parser;

pub use content::{Content, ContentType, Frontmatter};
pub use parser::parse_markdown;
```

**Step 3: Run tests**

```bash
cargo test
```

Expected: 3 tests pass

**Step 4: Commit parser**

```bash
git add src/parser.rs src/lib.rs
git commit -m "feat: add markdown parser with frontmatter extraction

Parse YAML frontmatter and render markdown to HTML using comrak"
```

---

## Task 4: Template Rendering

**Files:**

- Create: `src/renderer.rs`
- Create: `templates/base.html`
- Create: `templates/note.html`
- Modify: `src/lib.rs`

**Step 1: Create base template**

Create `templates/base.html`:

```html
<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>{% block title %}{{ title }}{% endblock %} ://honkytonk.in/</title>

    <link rel="stylesheet" href="/pico.classless.blue.min.css">
    <link rel="stylesheet" href="/style.css">

    <script data-goatcounter="https://honkytonkin.goatcounter.com/count"
            async src="//gc.zgo.at/count.js"></script>
</head>
<body>
    <main>
        <nav>
            <a href="/"{% if current_path == "/" %} class="active"{% endif %}>Home</a>
            <a href="/notes"{% if current_path starts_with "/notes" %} class="active"{% endif %}>Notes</a>
            <a href="/places"{% if current_path starts_with "/places" %} class="active"{% endif %}>Places</a>
        </nav>

        <div class="container">
            {% block content %}{% endblock %}
        </div>
    </main>
</body>
</html>
```

**Step 2: Create note template**

Create `templates/note.html`:

```html
{% extends "base.html" %} {% block title %}{{ title }}{% endblock %} {% block
content %}
<article>
  <header>
    <h1>{{ title }}</h1>
    {% if snippet %}
    <p class="snippet">{{ snippet }}</p>
    {% endif %}
    <time datetime="{{ published_at }}">{{ published_at }}</time>
  </header>

  <section>{{ content | safe }}</section>
</article>
{% endblock %}
```

**Step 3: Create renderer module**

Create `src/renderer.rs`:

```rust
use crate::Content;
use anyhow::{Context, Result};
use tera::{Tera, Context as TeraContext};

pub struct Renderer {
    tera: Tera,
}

impl Renderer {
    pub fn new(template_dir: &str) -> Result<Self> {
        let pattern = format!("{}/**/*.html", template_dir);
        let tera = Tera::new(&pattern)
            .context("Failed to load templates")?;

        Ok(Self { tera })
    }

    pub fn render_content(&self, content: &Content) -> Result<String> {
        let content_type = crate::ContentType::from_path(&content.path);
        let template_name = content_type.template_name();

        let mut context = TeraContext::new();
        context.insert("title", &content.frontmatter.title);
        context.insert("published_at", &content.frontmatter.published_at.to_string());
        context.insert("content", &content.html);
        context.insert("current_path", &content.path);

        if let Some(ref snippet) = content.frontmatter.snippet {
            context.insert("snippet", snippet);
        }

        self.tera.render(template_name, &context)
            .context("Failed to render template")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Frontmatter;
    use chrono::NaiveDate;
    use std::path::PathBuf;

    #[test]
    fn test_renderer_loads_templates() {
        let result = Renderer::new("templates");
        assert!(result.is_ok());
    }

    #[test]
    fn test_render_content() {
        let renderer = Renderer::new("templates").unwrap();

        let content = Content {
            frontmatter: Frontmatter {
                title: "Test".to_string(),
                published_at: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
                snippet: None,
            },
            body: "Body".to_string(),
            html: "<p>HTML content</p>".to_string(),
            path: "/notes/test".to_string(),
            source_path: PathBuf::from("md/notes/test.md"),
            collection: "notes".to_string(),
        };

        let html = renderer.render_content(&content).unwrap();
        assert!(html.contains("<p>HTML content</p>"));
        assert!(html.contains("Test"));
    }
}
```

**Step 4: Add renderer to lib.rs**

```rust
pub mod content;
pub mod parser;
pub mod renderer;

pub use content::{Content, ContentType, Frontmatter};
pub use parser::parse_markdown;
pub use renderer::Renderer;
```

**Step 5: Run tests**

```bash
cargo test
```

Expected: All tests pass (5 total)

**Step 6: Commit renderer**

```bash
git add src/renderer.rs src/lib.rs templates/
git commit -m "feat: add Tera template renderer

Create base template and note template with navigation"
```

---

## Task 5: Build Binary

**Files:**

- Create: `src/bin/build.rs`
- Create: `src/builder.rs`
- Modify: `src/lib.rs`

**Step 1: Create builder module**

Create `src/builder.rs`:

```rust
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
        let renderer = Renderer::new("templates")?;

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
        let output_path = self.output_dir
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
}
```

**Step 2: Create build binary**

Create `src/bin/build.rs`:

```rust
use anyhow::Result;
use honkytonkin_generator::Builder;

fn main() -> Result<()> {
    let builder = Builder::new("md", "dist")?;
    builder.build()?;
    Ok(())
}
```

**Step 3: Add builder to lib.rs**

```rust
pub mod builder;
pub mod content;
pub mod parser;
pub mod renderer;

pub use builder::Builder;
pub use content::{Content, ContentType, Frontmatter};
pub use parser::parse_markdown;
pub use renderer::Renderer;
```

**Step 4: Test the build**

```bash
cargo run --bin build
```

Expected: Builds successfully, creates dist/ with rendered HTML files

**Step 5: Verify output**

```bash
ls -R dist/ | head -20
cat dist/notes/*/index.html | head -30
```

Expected: HTML files with correct structure and content

**Step 6: Commit builder**

```bash
git add src/bin/build.rs src/builder.rs src/lib.rs
git commit -m "feat: add build binary and builder module

Scan markdown files, render templates, output to dist/"
```

---

## Task 6: Remaining Templates

**Files:**

- Create: `templates/place.html`
- Create: `templates/page.html`
- Create: `templates/notes_list.html`
- Create: `templates/places_list.html`
- Create: `templates/home.html`

**Step 1: Create place template (identical to note)**

Create `templates/place.html`:

```html
{% extends "base.html" %} {% block title %}{{ title }}{% endblock %} {% block
content %}
<article>
  <header>
    <h1>{{ title }}</h1>
    {% if snippet %}
    <p class="snippet">{{ snippet }}</p>
    {% endif %}
    <time datetime="{{ published_at }}">{{ published_at }}</time>
  </header>

  <section>{{ content | safe }}</section>
</article>
{% endblock %}
```

**Step 2: Create page template**

Create `templates/page.html`:

```html
{% extends "base.html" %} {% block title %}{{ title }}{% endblock %} {% block
content %}
<article>
  <h1>{{ title }}</h1>
  <section>{{ content | safe }}</section>
</article>
{% endblock %}
```

**Step 3: Create notes list template**

Create `templates/notes_list.html`:

```html
{% extends "base.html" %} {% block title %}Notes{% endblock %} {% block content
%}
<h1>Notes</h1>

<div class="note-list">
  {% for item in items %}
  <article>
    <h2><a href="{{ item.path }}">{{ item.title }}</a></h2>
    {% if item.snippet %}
    <p>{{ item.snippet }}</p>
    {% endif %}
    <time datetime="{{ item.published_at }}">{{ item.published_at }}</time>
  </article>
  {% endfor %}
</div>
{% endblock %}
```

**Step 4: Create places list template**

Create `templates/places_list.html`:

```html
{% extends "base.html" %} {% block title %}Places{% endblock %} {% block content
%}
<h1>Places</h1>

<div class="note-list">
  {% for item in items %}
  <article>
    <h2><a href="{{ item.path }}">{{ item.title }}</a></h2>
    {% if item.snippet %}
    <p>{{ item.snippet }}</p>
    {% endif %}
    <time datetime="{{ item.published_at }}">{{ item.published_at }}</time>
  </article>
  {% endfor %}
</div>
{% endblock %}
```

**Step 5: Create home template**

Create `templates/home.html`:

```html
{% extends "base.html" %} {% block title %}Home{% endblock %} {% block content
%}
<h1>Lately</h1>

<div class="recent-items">
  {% for item in items %}
  <article>
    <h2><a href="{{ item.path }}">{{ item.title }}</a></h2>
    {% if item.snippet %}
    <p>{{ item.snippet }}</p>
    {% endif %}
    <time datetime="{{ item.published_at }}">{{ item.published_at }}</time>
  </article>
  {% endfor %}
</div>
{% endblock %}
```

**Step 6: Test build with all templates**

```bash
cargo run --bin build
```

Expected: Success

**Step 7: Commit templates**

```bash
git add templates/
git commit -m "feat: add remaining templates for all page types

Add place, page, list, and home templates"
```

---

## Task 7: Collection Indexes and Home Page

**Files:**

- Modify: `src/builder.rs`

**Step 1: Add collection rendering to builder**

Add these methods to `src/builder.rs` after the `build()` method:

```rust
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

    let html = self.renderer.tera.render("home.html", &context)?;

    let output_path = self.output_dir.join("index.html");
    fs::write(&output_path, html)?;

    println!("  Rendered / (home)");
    Ok(())
}
```

**Step 2: Make renderer.tera public**

In `src/renderer.rs`, change:

```rust
pub struct Renderer {
    pub tera: Tera,  // Add pub here
}
```

**Step 3: Test build**

```bash
cargo run --bin build
```

Expected: Creates dist/index.html, dist/notes/index.html, dist/places/index.html

**Step 4: Verify output**

```bash
ls dist/
cat dist/index.html | grep -A5 "Lately"
```

Expected: Home page with recent items

**Step 5: Commit collection rendering**

```bash
git add src/builder.rs src/renderer.rs
git commit -m "feat: add collection indexes and home page rendering

Generate list pages for notes and places, home page with 8 recent"
```

---

## Task 8: Dev Server with Hot Reload

**Files:**

- Create: `src/bin/dev.rs`
- Create: `src/dev_server.rs`
- Modify: `src/lib.rs`

**Step 1: Create dev server module**

Create `src/dev_server.rs`:

```rust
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
```

**Step 2: Create dev binary**

Create `src/bin/dev.rs`:

```rust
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
```

**Step 3: Add dev_server to lib.rs**

```rust
pub mod builder;
pub mod content;
pub mod dev_server;
pub mod parser;
pub mod renderer;

pub use builder::Builder;
pub use content::{Content, ContentType, Frontmatter};
pub use dev_server::DevServer;
pub use parser::parse_markdown;
pub use renderer::Renderer;
```

**Step 4: Test dev server**

```bash
cargo run --bin dev
```

Expected: Server starts on <http://127.0.0.1:8000>

In another terminal:

```bash
curl http://127.0.0.1:8000/
```

Expected: HTML content

**Step 5: Test hot reload**

While dev server running, edit a markdown file:

```bash
echo "Test change" >> md/notes/some-file.md
```

Expected: Console shows "Change detected, rebuilding..."

**Step 6: Commit dev server**

```bash
git add src/bin/dev.rs src/dev_server.rs src/lib.rs
git commit -m "feat: add dev server with file watching and rebuild

Hot reload on changes to md/, templates/, static/"
```

---

## Task 9: WebSocket Auto-Reload

**Files:**

- Modify: `src/dev_server.rs`
- Modify: `templates/base.html`

**Step 1: Add WebSocket to dev server**

Replace the reload handler and add WebSocket support in `src/dev_server.rs`:

```rust
use axum::{
    extract::ws::{WebSocket, WebSocketUpgrade},
    response::{Html, IntoResponse},
    routing::get,
    Router,
};
use std::sync::atomic::{AtomicU64, Ordering};

static RELOAD_COUNTER: AtomicU64 = AtomicU64::new(0);

// Update the run method to add WebSocket route:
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

// Replace reload_handler with ws_handler:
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

// Update watch_and_rebuild to increment counter:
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
```

**Step 2: Add WebSocket client to base template**

Add before closing `</body>` in `templates/base.html`:

```html
    {% if dev_mode %}
    <script>
        (function() {
            const ws = new WebSocket('ws://' + location.host + '/__reload');
            ws.onmessage = () => location.reload();
            ws.onerror = () => setTimeout(() => location.reload(), 1000);
        })();
    </script>
    {% endif %}
</body>
```

**Step 3: Pass dev_mode flag to templates**

Update `src/renderer.rs` to accept dev mode:

```rust
pub struct Renderer {
    pub tera: Tera,
    dev_mode: bool,
}

impl Renderer {
    pub fn new(template_dir: &str) -> Result<Self> {
        Self::with_dev_mode(template_dir, false)
    }

    pub fn with_dev_mode(template_dir: &str, dev_mode: bool) -> Result<Self> {
        let pattern = format!("{}/**/*.html", template_dir);
        let tera = Tera::new(&pattern)
            .context("Failed to load templates")?;

        Ok(Self { tera, dev_mode })
    }

    pub fn render_content(&self, content: &Content) -> Result<String> {
        let content_type = crate::ContentType::from_path(&content.path);
        let template_name = content_type.template_name();

        let mut context = TeraContext::new();
        context.insert("title", &content.frontmatter.title);
        context.insert("published_at", &content.frontmatter.published_at.to_string());
        context.insert("content", &content.html);
        context.insert("current_path", &content.path);
        context.insert("dev_mode", &self.dev_mode);

        if let Some(ref snippet) = content.frontmatter.snippet {
            context.insert("snippet", snippet);
        }

        self.tera.render(template_name, &context)
            .context("Failed to render template")
    }
}
```

**Step 4: Update Builder to use dev_mode**

Update `src/builder.rs`:

```rust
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

    // ... rest stays the same
}
```

**Step 5: Update dev server to use dev_mode**

Update `src/dev_server.rs`:

```rust
impl DevServer {
    pub fn new(port: u16) -> Result<Self> {
        let builder = Builder::with_dev_mode("md", "dist", true)?;
        Ok(Self {
            builder: Arc::new(builder),
            port,
        })
    }
    // ... rest stays the same
}
```

**Step 6: Test auto-reload**

```bash
cargo run --bin dev
```

Open <http://127.0.0.1:8000> in browser, then edit a markdown file.

Expected: Browser auto-reloads after rebuild

**Step 7: Commit auto-reload**

```bash
git add src/dev_server.rs src/renderer.rs src/builder.rs templates/base.html
git commit -m "feat: add WebSocket auto-reload for dev server

Browser automatically reloads when files change"
```

---

## Task 10: Documentation and README

**Files:**

- Modify: `README.md`
- Create: `docs/MIGRATION.md`

**Step 1: Update README**

Replace `README.md` content:

````markdown
# honkytonk.in - Rust Static Site Generator

Personal website built with a custom Rust static site generator. Reads markdown files with frontmatter, renders through Tera templates, outputs static HTML.

## Development

### Start dev server (with hot reload)

```bash
cargo run --bin dev
# Or custom port:
cargo run --bin dev 3000
```
````

Visit <http://127.0.0.1:8000>

The dev server watches `md/`, `templates/`, and `static/` directories and rebuilds on changes. Browser auto-reloads via WebSocket.

### Build for production

```bash
cargo run --bin build
```

Outputs to `dist/` directory.

## Project Structure

```
.
├── md/                  # Markdown content
│   ├── notes/          # Blog posts
│   ├── places/         # Travel posts
│   └── pages/          # Standalone pages
├── templates/           # Tera templates
│   ├── base.html       # Base layout
│   ├── note.html       # Article template
│   ├── place.html      # Place template
│   ├── page.html       # Page template
│   ├── *_list.html     # Collection indexes
│   └── home.html       # Homepage
├── static/              # CSS, images, etc.
└── src/
    ├── bin/
    │   ├── build.rs    # Production build
    │   └── dev.rs      # Dev server
    ├── builder.rs       # Core build logic
    ├── parser.rs        # Markdown + frontmatter parsing
    ├── renderer.rs      # Template rendering
    └── dev_server.rs    # File watching + hot reload
```

## Content Format

Markdown files with YAML frontmatter:

```markdown
---
title: Post Title
published_at: 2024-01-01
snippet: Optional short description
---

# Content goes here

Markdown body with **formatting**.
```

## Deployment

```bash
cargo run --bin build
rsync -avz dist/ user@server:/var/www/honkytonk.in/
```

Or use CI to build and deploy the `dist/` directory.

## Tech Stack

- **Rust** - Fast builds, stable ecosystem
- **comrak** - GitHub-flavored markdown
- **Tera** - Jinja2-like templating
- **axum** - Dev server
- **notify** - File watching

````

**Step 2: Create migration guide**

Create `docs/MIGRATION.md`:

```markdown
# Migration from Deno Fresh

## What Changed

### Removed
- All `.tsx` files (replaced by `.html` templates)
- `deno.json`, `fresh.gen.ts`, `fresh.config.ts`
- Deno KV middleware and analytics
- Preact/React dependencies
- Node modules and `_fresh/` build directory

### Added
- `Cargo.toml` and Rust source in `src/`
- Tera templates in `templates/`
- Build system: `cargo run --bin build`
- Dev server: `cargo run --bin dev`

### Unchanged
- All markdown content in `md/` (zero changes)
- Frontmatter format (title, published_at, snippet)
- Pico CSS and `static/style.css`
- GoatCounter analytics

## Migration Steps

### 1. Install Rust
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
````

### 2. Build the site

```bash
cargo run --bin build
```

Verify output in `dist/` directory.

### 3. Test locally

```bash
cargo run --bin dev
```

Visit <http://127.0.0.1:8000> and verify all routes work.

### 4. Deploy

Replace Deno deployment with:

```bash
cargo run --bin build
rsync -avz dist/ user@server:/var/www/
```

### 5. Update CI (if applicable)

Replace `deno task build` with:

```yaml
- name: Build site
  run: cargo run --bin build

- name: Deploy
  run: rsync -avz dist/ ${{ secrets.DEPLOY_TARGET }}
```

### 6. Clean up old files

After confirming the new site works:

```bash
rm -rf _fresh/ fresh.gen.ts fresh.config.ts deno.json deno.lock
rm -rf routes/ islands/ components/*.tsx
```

## Troubleshooting

### Build fails with template error

Check that all templates exist in `templates/`:

```bash
ls templates/*.html
```

Should see: base.html, note.html, place.html, page.html, notes_list.html, places_list.html, home.html

### Dev server doesn't reload

Verify WebSocket connection in browser console (F12). Should see connection to `ws://127.0.0.1:8000/__reload`.

### Missing content in output

Check markdown file has valid frontmatter:

```yaml
---
title: Required
published_at: 2024-01-01
---
```

Run build with verbose output to see parsing errors.

````

**Step 3: Commit documentation**

```bash
git add README.md docs/MIGRATION.md
git commit -m "docs: add README and migration guide

Complete documentation for building, developing, and migrating"
````

---

## Task 11: Final Testing and Verification

**Step 1: Clean build from scratch**

```bash
rm -rf dist/
cargo clean
cargo run --bin build
```

Expected: Successful build with all routes

**Step 2: Verify all routes**

```bash
find dist -name "index.html" | sort
```

Expected output should include:

- `dist/index.html` (home)
- `dist/notes/index.html` (notes list)
- `dist/places/index.html` (places list)
- Individual note and place pages

**Step 3: Check content accuracy**

```bash
# Check a note has correct title and content
cat dist/notes/*/index.html | grep -o "<h1>.*</h1>" | head -1

# Check home page has recent items
cat dist/index.html | grep "Lately"
```

Expected: Correct titles and content

**Step 4: Test dev server end-to-end**

```bash
cargo run --bin dev &
DEV_PID=$!
sleep 3
curl http://127.0.0.1:8000/ | grep "Lately"
kill $DEV_PID
```

Expected: Home page content returned

**Step 5: Run all tests**

```bash
cargo test --all
```

Expected: All tests pass

**Step 6: Final commit**

```bash
git add -A
git commit -m "test: verify complete build and dev server functionality

All routes render correctly, dev server works, tests pass"
```

---

## Complete! Next Steps

The static site generator is now complete and ready to use:

1. **Start developing:** `cargo run --bin dev`
2. **Build for production:** `cargo run --bin build`
3. **Deploy:** Copy `dist/` to your web server

### Future enhancements (not in this plan)

- Add htmx script tag to base.html when needed
- Implement search functionality
- Add RSS feed generation
- Create sitemap.xml
- Add image optimization
