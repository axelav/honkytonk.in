FROM rust:1-bookworm AS generator
WORKDIR /site

# Content and template edits reuse the compiled generator layer.
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
RUN CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --no-default-features --bin site_build

COPY md/ md/
COPY templates/ templates/
COPY static/ static/
RUN ./target/debug/site_build

FROM nginx/nginx-unprivileged:stable-alpine
COPY nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=generator /site/dist/ /srv/site/
EXPOSE 8000
