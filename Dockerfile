# The room server, serving the web version next to its rooms
# (docs/06-architecture.md §9, server deployment: Docker, Dokploy, Traefik).
# Each release publishes it as ghcr.io/rawz06-studio/bombtracker.
#
#   docker build -t bombtracker .
#   docker run -p 3000:3000 bombtracker

# 1. Rust: the server and the engine compiled to WebAssembly.
FROM rust:1.99-bookworm AS engine
WORKDIR /src
# The tools first, from the files that pin them, so that they stay in the
# build cache while the sources change.
COPY rust-toolchain.toml Cargo.lock ./
RUN rustup toolchain install
# The wasm-bindgen CLI must match the crate version locked in Cargo.lock.
RUN version="$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')" \
    && cargo install wasm-bindgen-cli --version "$version" --locked
COPY . .
RUN cargo build --release --locked -p tracker-server \
    && cargo build --release --locked -p tracker-wasm --target wasm32-unknown-unknown \
    && wasm-bindgen --target web --out-dir web/src/engine \
        target/wasm32-unknown-unknown/release/tracker_wasm.wasm

# 2. Node: the web version (the packs come from the store).
FROM node:24-bookworm-slim AS web
WORKDIR /src
COPY package.json pnpm-lock.yaml ./
RUN corepack enable && pnpm install --frozen-lockfile
COPY . .
COPY --from=engine /src/web/src/engine web/src/engine
RUN pnpm exec tsc --noEmit && pnpm exec vite build

# 3. The image itself: the server binary and the built web version.
FROM debian:bookworm-slim
LABEL org.opencontainers.image.title="BombTracker" \
      org.opencontainers.image.description="BombTracker room server and web version" \
      org.opencontainers.image.source="https://github.com/Rawz06-Studio/RawZTracker"
COPY --from=engine /src/target/release/tracker-server /usr/local/bin/tracker-server
COPY --from=web /src/dist /srv/web
ENV BIND=0.0.0.0:3000 \
    WEB_DIR=/srv/web
EXPOSE 3000
# The server needs no rights: it keeps everything in memory.
USER 65534:65534
# It stops at once on the SIGTERM of `docker stop`.
STOPSIGNAL SIGTERM
CMD ["tracker-server"]
