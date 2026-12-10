FROM rust:1-slim AS builder

WORKDIR /usr/src/app
# sqlx links against the system libsqlite3. Headers are required at compile time.
RUN apt-get update && apt-get install -y pkg-config libsqlite3-dev && rm -rf /var/lib/apt/lists/*

COPY backend/Cargo.toml backend/Cargo.lock ./backend/
COPY backend/src ./backend/src

WORKDIR /usr/src/app/backend
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates libsqlite3-0 && rm -rf /var/lib/apt/lists/*

WORKDIR /app
RUN mkdir -p /app/data
COPY --from=builder /usr/src/app/backend/target/release/backend /app/backend

EXPOSE 8080/udp
EXPOSE 8081/tcp

CMD ["./backend"]
