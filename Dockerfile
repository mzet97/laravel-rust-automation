# syntax=docker/dockerfile:1.7

# Stage 1: Build frontend assets (Node.js is used ONLY at build time — never in runtime)
FROM node:24-slim AS frontend-builder
WORKDIR /app
COPY package.json package-lock.json tsconfig.json vite.config.ts ./
RUN npm ci
COPY resources/ resources/
RUN mkdir -p public && npm run build

# Stage 2: Build Rust release binary
FROM rust:1.100-slim-bookworm AS rust-builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev ca-certificates && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock build.rs ./
COPY crates/ crates/
COPY src/ src/
COPY database/ database/
COPY resources/views/ resources/views/
COPY --from=frontend-builder /app/public/build public/build
RUN cargo build --release --locked --bin laravel-rust-automation --bin automation

# Stage 3: Minimal non-root runtime image (no Node.js, no Rust toolchain)
FROM debian:bookworm-slim AS runtime
WORKDIR /app
RUN apt-get update && apt-get upgrade -y && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 automation \
    && useradd --uid 10001 --gid 10001 --no-create-home --shell /usr/sbin/nologin automation

COPY --from=rust-builder --chown=10001:10001 /app/target/release/laravel-rust-automation /usr/local/bin/laravel-rust-automation
COPY --from=rust-builder --chown=10001:10001 /app/target/release/automation /usr/local/bin/automation
COPY --from=frontend-builder --chown=10001:10001 /app/public /app/public
COPY --chown=10001:10001 resources/views /app/resources/views

RUN mkdir -p /app/storage/app/private /app/storage/app/public /app/storage/logs && chown -R 10001:10001 /app/storage

USER 10001:10001
ENV APP_ENV=production
EXPOSE 8000

HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8000/health/live || exit 1

ENTRYPOINT ["/usr/local/bin/laravel-rust-automation"]
