# honkytonk.in

Rust turns the site's Markdown and Tera templates into HTML under `dist/`.
CSS, images, and icons from `static/` are copied alongside the pages. Nginx
serves that directory; requests do not run the generator.

## Work locally

From the repository root with stable Rust installed:

```sh
cargo run --locked --bin dev         # http://127.0.0.1:8000
cargo run --locked --bin dev -- 3000 # use another port
```

The preview reloads after Markdown, template, or asset edits. An invalid edit
leaves the last successful pages available. To build the production site once:

```sh
cargo run --locked --bin site_build
```

`dist/` is generated output. Edit the source instead:

- `md/notes/` and `md/places/` contain dated entries with YAML frontmatter
  (`title`, `published_at`, optional `snippet`). Use an RFC 3339 timestamp
  or a calendar date (`YYYY-MM-DD`, midnight UTC). Trail entries live under
  `md/places/trans-america-trail/`.
- `md/pages/` contains standalone Markdown. `/now` and `/future` are public;
  adding a draft here does not automatically publish it.
- `templates/` controls the HTML layout, navigation, cards, and detail pages.
- `static/` contains public assets; for example, `static/favicon.svg` is
  served at `/favicon.svg`.

## Run the production container locally

```sh
docker build -t honkytonkin .
docker run --rm -p 127.0.0.1:8000:8000 honkytonkin
```

Stop the dev server first if it is already on port 8000. The Docker build
uses `Cargo.lock` and generates the site in a builder stage. The final image
contains Nginx and the public output, not Rust, Deno, or a dev server.

See [the migration notes](docs/MIGRATION.md) for URL resolution, intentional
differences from Fresh, and a manual verification checklist.
