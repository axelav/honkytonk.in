# Working on honkytonk.in

This worktree builds the site with Rust, not Deno. Edit `src/` for parsing and page generation, `templates/` for HTML, `md/` for content, and `static/` for public assets. Do not edit `dist/`; the generator replaces it on every build. The Fresh code in `routes/`, `components/`, and `islands/` is a reference for parity, not part of the production build.

See the [README](README.md) for local development and build commands. Run `cargo test --locked --lib` for generator changes. For changes to public URLs or layout, use the [migration checklist](docs/MIGRATION.md) against the production container: Nginx serves `dist/` on port 8000, and its path resolution differs from a generic directory server.
