FROM rust:1.90-slim-trixie AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --bin poolaupot-sync-server

FROM debian:trixie-slim
RUN apt-get update && apt-get install --no-install-recommends -y curl \
    && rm -rf /var/lib/apt/lists/*
RUN useradd --system --create-home --home-dir /app --shell /usr/sbin/nologin poolaupot
WORKDIR /app
COPY --from=builder /build/target/release/poolaupot-sync-server /usr/local/bin/poolaupot-sync-server
RUN mkdir -p /app/data && chown -R poolaupot:poolaupot /app

USER poolaupot
ENV POOLAUPOT_SYNC_DB_PATH=/app/data/sync.sqlite
ENV POOLAUPOT_SYNC_PORT=8787
EXPOSE 8787
VOLUME ["/app/data"]

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s \
  CMD curl --fail "http://127.0.0.1:${POOLAUPOT_SYNC_PORT}/health" || exit 1

ENTRYPOINT ["/usr/local/bin/poolaupot-sync-server"]
