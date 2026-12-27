# Build from the repository root:
# docker build -f rust/Dockerfile -t saja-perfumes-rust .
FROM rust:slim-bookworm AS builder
WORKDIR /build
COPY rust/Cargo.toml rust/Cargo.lock rust/rust-toolchain.toml rust/
COPY rust/src rust/src
COPY rust/tests rust/tests
COPY rust/migrations rust/migrations
RUN cargo build --locked --release --manifest-path rust/Cargo.toml

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home saja \
    && mkdir -p /data /app \
    && chown -R saja:saja /data /app
WORKDIR /app
COPY --from=builder /build/rust/target/release/saja-server /usr/local/bin/saja-server
COPY --chown=saja:saja saja-perfumes /app/saja-perfumes
ENV HOST=0.0.0.0
ENV PORT=8000
ENV SAJA_STATIC_DIR=/app/saja-perfumes
ENV SAJA_DB_PATH=/data/saja.db
EXPOSE 8000
VOLUME ["/data"]
USER saja
CMD ["saja-server"]
