# Static Site Generator: Rust + Tera + htmx Design

**Date:** 2025-10-28
**Status:** Approved

## Context

Migrating from Deno Fresh to a custom static site generator to eliminate API churn and framework complexity. Current site is a markdown-based personal blog with file-based routing, simple frontmatter, and minimal interactivity.

## Goals

1. **Stable APIs** - Use mature libraries with no breaking changes (Tera, comrak, existing std libs)
2. **Fast builds** - Rust for speed, incremental rebuilds in dev mode
3. **Simple mental model** - File-based routing, plain HTML output
4. **Future flexibility** - Easy to add interactivity later via htmx without architectural changes

## Non-Goals

- Complex build pipeline or asset bundling
- Server-side rendering or dynamic routes
- Database or CMS integration
- TypeScript/JSX in templates

## Architecture

### Build System (Rust)

**Core crates:**
- `comrak` - GitHub-flavored markdown parser (stable, maintained)
- `tera` - Jinja2-like templating (v1.0 API stable since 2016)
- `gray_matter` or `serde_yaml` - Frontmatter parsing
- `notify` - File watching for dev mode
- `axum` or `warp` - Dev server with hot reload

**Process:**
1. Scan `md/` directory recursively
2. Parse each `.md` file: extract frontmatter (title, published_at, snippet) + content
3. Render markdown → HTML
4. Pass to Tera template based on file location
5. Write HTML to `dist/` preserving directory structure
6. Copy `static/` assets to `dist/`

### File-Based Routing

**Mapping:**
```
md/notes/foo.md                      → dist/notes/foo/index.html
md/places/bar.md                     → dist/places/bar/index.html
md/places/trans-america-trail/*.md   → dist/places/trans-america-trail/*/index.html
md/pages/now.md                      → dist/now/index.html
```

**Collection indexes:** Scan directory, sort by `published_at`, render list template

**Home page:** Aggregate last 8 items from all collections, sort by date

### Template Structure

```
templates/
├── base.html           # Root layout (head, nav, footer, GoatCounter)
├── note.html           # Article layout for blog posts
├── place.html          # Article layout for places (identical to note)
├── page.html           # Minimal wrapper for standalone pages
├── notes_list.html     # Collection index
├── places_list.html    # Collection index
└── home.html           # Recent items from all collections
```

**Navigation:** Build-time rendering with active state detection
```html
<nav>
    <a href="/" {% if current_path == "/" %}class="active"{% endif %}>Home</a>
    <a href="/notes" {% if current_path starts_with "/notes" %}class="active"{% endif %}>Notes</a>
    <a href="/places" {% if current_path starts_with "/places" %}class="active"{% endif %}>Places</a>
</nav>
```

### Styling

- **Keep existing:** Pico CSS (classless variant) + custom `style.css`
- **Copy to:** `static/pico.classless.blue.min.css`, `static/style.css`
- **Output:** Static files in `dist/` alongside HTML

### Development Workflow

**Commands:**
```bash
cargo run --bin build          # Production build → dist/
cargo run --bin dev            # Dev server with hot reload on :8000
cargo run --bin dev -- --port 3000  # Custom port
```

**Dev mode features:**
- File watcher on `md/`, `templates/`, `static/`
- Incremental rebuilds (only changed files)
- WebSocket for browser auto-reload
- Serve on localhost with proper MIME types

**Deployment:**
```bash
cargo run --bin build
rsync -avz dist/ user@server:/var/www/honkytonk.in/
# Or: CI runs build, deploys dist/ artifact
```

## Content Migration

**No changes needed:**
- All `.md` files stay in place with identical frontmatter
- Pico CSS and styles copy as-is
- GoatCounter script tag moves to `base.html` template

**Removed:**
- All `.tsx` files (replaced by `.html` templates)
- Deno-specific configs (`deno.json`, `fresh.gen.ts`, etc.)
- `_middleware.ts` pageview tracking (GoatCounter handles this)

**Migration steps:**
1. Build Rust generator skeleton
2. Implement single template (`note.html`) + test with one file
3. Add remaining templates
4. Verify all routes render correctly
5. Deploy to test subdomain
6. Cut over DNS when validated

## Future Interactivity (htmx)

**Current decision:** Build pure static HTML now, no htmx in initial version.

**Adding htmx later:**
1. Add `<script src="https://unpkg.com/htmx.org@1.9.10"></script>` to `base.html`
2. Use `hx-*` attributes on elements that need interactivity
3. Optionally add API endpoints (small Rust server) for dynamic content

**Example future use cases:**
- Infinite scroll for notes list
- Client-side filtering/search
- Dynamic content loading without page reload

**No setup required now** - htmx is progressive enhancement. Semantic HTML works fine without it.

## Analytics

**Keep:** GoatCounter (already installed)
**Remove:** Deno KV pageview tracking (unnecessary duplication)

## Implementation Phases

### Phase 1: Core Generator
- Markdown parsing + frontmatter extraction
- Single template rendering (note.html)
- Output single file to dist/
- Manual testing with one markdown file

### Phase 2: File-Based Routing
- Recursive directory scanning
- Route mapping logic
- Collection index generation
- All templates implemented

### Phase 3: Dev Server
- File watcher + incremental rebuilds
- Static file server
- WebSocket hot reload

### Phase 4: Migration
- Validate all existing routes
- Deploy to staging
- DNS cutover

## Success Criteria

1. All existing routes render correctly
2. Dev server rebuild time < 500ms for single file change
3. Full site rebuild time < 5s
4. Zero runtime dependencies (static HTML only)
5. No breaking changes required for future htmx addition

## Open Questions

None - design approved.
