# The room server, serving the web version next to its rooms
# (docs/06-architecture.md §9, server deployment: Docker, Dokploy, Traefik).
#
#   docker build -t rawztracker-server .
#   docker run -p 3000:3000 rawztracker-server

# 1. Rust: the server and the engine compiled to WebAssembly.
FROM rust:1.99-bookworm AS engine
WORKDIR /src
COPY . .
# The wasm-bindgen CLI must match the crate version locked in Cargo.lock.
RUN version="$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')" \
    && cargo install wasm-bindgen-cli --version "$version" --locked
RUN cargo build --release --locked -p tracker-server \
    && cargo build --release --locked -p tracker-wasm --target wasm32-unknown-unknown \
    && wasm-bindgen --target web --out-dir web/src/engine \
        target/wasm32-unknown-unknown/release/tracker_wasm.wasm

# 2. Node: the web version, with the official packs.
FROM node:24-bookworm-slim AS web
WORKDIR /src
COPY --from=engine /src /src
RUN corepack enable \
    && pnpm install --frozen-lockfile \
    && pnpm exec tsc --noEmit \
    && pnpm exec vite build

# 3. The image itself: the server binary and the built web version.
FROM debian:bookworm-slim
COPY --from=engine /src/target/release/tracker-server /usr/local/bin/tracker-server
COPY --from=web /src/dist /srv/web
ENV BIND=0.0.0.0:3000 \
    WEB_DIR=/srv/web
EXPOSE 3000
# The server needs no rights: it keeps everything in memory.
USER 65534:65534
CMD ["tracker-server"]
