# Working on honkytonk.in

Edit `src/` for the Rust generator, `templates/` for HTML, `md/` for content, and `static/` for public assets. Do not edit `dist/`; the generator replaces it on every build.

See the [README](README.md) for local development and build commands. Run `cargo test --locked --lib` for generator changes. For changes to public URLs or layout, use the [migration checklist](docs/MIGRATION.md) against the production container: Nginx serves `dist/` on port 8000, and its path resolution differs from a generic directory server.
