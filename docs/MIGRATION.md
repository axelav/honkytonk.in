# Fresh and the static site

The Rust generator replaces the Fresh app and renders the public site ahead
of time. The [last Fresh version](https://github.com/axelav/honkytonk.in/tree/5409c70242330cc4304f2de1b3d27e203d6938ee)
is available for comparison. GoatCounter remains; Deno KV pageview tracking,
`/api/joke`, and the custom catch-all responses were removed.

## Hosting contract

The container still accepts HTTP on port **8000**. Only `dist/` is the
document root. The server first looks for `<request-path>/index.html`, then
for a file at the literal path. If neither exists, it returns HTTP 404.
Existing pages and files requested with a trailing slash redirect (307) to
their slashless URL, preserving the query string. There is no redirect in
the other direction and no fallback to the homepage.

This order matters for the trail pages:

| Request | Content |
| --- | --- |
| `/places/trans-america-trail` | Trail listing |
| `/places/trans-america-trail/index.html` | The same listing, requested as a file |
| `/places/trans-america-trail/index` | The individual entry from `index.md`, stored at `index/index.html` |
| `/places/trans-america-trail/planning` | The planning entry |

To host `dist/` on a different static server, preserve those lookups and
serve assets such as `/style.css` and `/favicon.svg` at their original URLs.
An extensionless path must not be rewritten to `<request-path>.html`.

## Verify locally

Start the [production container](../README.md#run-the-production-container-locally).
Use the container for URL and status checks rather than a generic directory
server, which may redirect before looking for `index.html`.

```sh
base=http://127.0.0.1:8000
curl -I "$base/notes/hello-world"      # 200, text/html; no redirect
curl -I "$base/notes/?from=home"      # 307, Location: /notes?from=home
curl -I "$base/favicon.svg/"          # 307, Location: /favicon.svg
curl -I "$base/favicon.svg"           # 200, image/svg+xml
curl -I "$base/not-a-real-page"       # 404
curl -I "$base/api/joke"              # 404
curl -I "$base/Cargo.toml"            # 404: not in the document root
```

In a browser:

1. Open `/`. Check the eight recent cards, then follow links through `/notes`
   and `/places`. Check a detail page's date, Markdown, and images.
2. Open the four trail URLs above. Distinguish the listing (cards) from the
   `index` entry (a detail page). Follow previous/next links on dated entries,
   including the first and last days.
3. Visit `/now` and `/future` and check the navigation. Confirm `/library`
   and `/wp-admin` return 404 rather than a draft or a catch-all greeting.
4. Inspect the page head for the favicon links, web manifest, stylesheets,
   and GoatCounter script. No Fresh island or dev-reload script is needed in
   production.
