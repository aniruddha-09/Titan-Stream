FROM rust:1.77-slim as builder

WORKDIR /usr/src/app
# We need sqlite3 headers for compiling sqlx if not bundled, but sqlx bundles it.
# However, we might need pkg-config and libssl-dev.
RUN apt-get update && apt-get install -y pkg-config libssl-dev

COPY backend/Cargo.toml backend/Cargo.lock ./backend/
COPY backend/src ./backend/src

WORKDIR /usr/src/app/backend
# Install dependencies and build
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates sqlite3 libsqlite3-dev libc6 && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /usr/src/app/backend/target/release/backend /app/backend

# Expose UDP Ingestion and API WebSocket ports
EXPOSE 8080/udp
EXPOSE 8081/tcp

CMD ["./backend"]
