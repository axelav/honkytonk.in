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
- Build system: `cargo run --bin site_build`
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
```

### 2. Build the site

```bash
cargo run --bin site_build
```

Verify output in `dist/` directory.

### 3. Test locally

```bash
cargo run --bin dev
```

Visit http://127.0.0.1:8000 and verify all routes work.

### 4. Deploy

Replace Deno deployment with:

```bash
cargo run --bin site_build
rsync -avz dist/ user@server:/var/www/
```

### 5. Update CI (if applicable)

Replace `deno task build` with:

```yaml
- name: Build site
  run: cargo run --bin site_build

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
