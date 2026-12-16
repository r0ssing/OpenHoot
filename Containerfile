FROM docker.io/library/node:22-bookworm-slim AS frontend
WORKDIR /app/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
COPY examples/ /app/examples/
COPY mascot.png /app/mascot.png
RUN npm run build

FROM docker.io/library/rust:1.94.1-bookworm AS backend
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY backend/ backend/
RUN cargo build --release --locked -p openhoot

FROM docker.io/library/debian:bookworm-slim
RUN apt-get update && apt-get upgrade -y && apt-get install -y --no-install-recommends curl ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 openhoot \
    && useradd --uid 10001 --gid 10001 --no-create-home --shell /usr/sbin/nologin openhoot
WORKDIR /app
COPY --from=backend /app/target/release/openhoot /usr/local/bin/openhoot
COPY --from=frontend /app/frontend/dist/ /app/frontend/
ENV BIND_ADDR=0.0.0.0:8080 FRONTEND_DIR=/app/frontend RUST_LOG=openhoot=info,tower_http=info
USER 10001:10001
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD curl --fail --silent http://127.0.0.1:8080/health/ready || exit 1
STOPSIGNAL SIGTERM
ENTRYPOINT ["/usr/local/bin/openhoot"]
