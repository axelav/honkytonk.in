# honkytonk.in - Rust Static Site Generator

Personal website built with a custom Rust static site generator. Reads markdown files with frontmatter, renders through Tera templates, outputs static HTML.

## Development

### Start dev server (with hot reload)

```bash
cargo run --bin dev
# Or custom port:
cargo run --bin dev 3000
```

Visit http://127.0.0.1:8000

The dev server watches `md/`, `templates/`, and `static/` directories and rebuilds on changes. Browser auto-reloads via WebSocket.

### Build for production

```bash
cargo run --bin site_build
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
    │   ├── site_build.rs  # Production build
    │   └── dev.rs         # Dev server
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
cargo run --bin site_build
rsync -avz dist/ user@server:/var/www/honkytonk.in/
```

Or use CI to build and deploy the `dist/` directory.

## Tech Stack

- **Rust** - Fast builds, stable ecosystem
- **comrak** - GitHub-flavored markdown
- **Tera** - Jinja2-like templating
- **axum** - Dev server
- **notify** - File watching
