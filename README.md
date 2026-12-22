# Titan-Stream

A small demo that receives object-tracking events in a Rust service and shows live counters in a React dashboard.

It is a single process with an in-memory index and a SQLite file. It has no authentication, no measured throughput numbers, and no deletion of old points.

Dashboard preview: <https://frontend-pi-sage-97.vercel.app>

Only the dashboard is hosted there, so it shows **OFFLINE** and zero counts. To see live numbers, run the backend on your own machine (see [Run locally](#run-locally)).

## What it does

The backend listens on two ports:

- **UDP 8080.** Each datagram is 64 bytes, little-endian: `cam_id` (`u32`), `object_type` (`u32`), `x` (`f32`), `y` (`f32`), `timestamp` (`u64`), and 40 bytes of padding. Payloads of any other length are ignored. The bytes are read with `bytemuck`.
- **HTTP 8081** (or `PORT`). `POST /api/ingest` accepts the same fields as JSON. `GET /health` returns a short status string. `GET /ws` is a WebSocket.

For each accepted event the service:

1. Pushes it into a fixed queue of 1,000,000 slots. When the queue is full, the oldest slot is dropped.
2. Inserts a point into an in-memory R-tree (`rstar`). Points are never removed, so the index grows for the life of the process.
3. Sends it to a background task that inserts into SQLite. The task flushes every 500 events or every 100 ms. Insert errors are ignored.

The WebSocket sends a JSON stats message about once a second: `pps` (events accepted since the previous message), `memory_saturation` (queue length divided by 1,000,000), and `buffer_count`. It also accepts text commands:

- `STATS` prints the current counters on the server.
- `GET WHERE cam_id = <n> AND object = <n>` counts matching R-tree entries by scanning them, then sends `[RESULT] Query Returned N matches.`
- A message that starts with `SQL ` is printed and is not executed.

The React app (Vite, TypeScript, Tailwind) opens that WebSocket and shows the packet rate, queue fill, a log, and a query box. The grid flashes random cells from the packet rate. It does not plot stored coordinates.

`sdk/python/titan_client.py` sends the UDP datagram and the JSON POST. `sdk/python/demo.py` and `firehose.py` are sample senders.

## Requirements

- Rust stable, via `rustup`. The committed lockfile includes crates that use Rust edition 2024, so Rust 1.83 and older cannot parse it. `rust-toolchain.toml` selects stable.
- Node.js 20 or newer, and npm.
- Python 3.9 or newer, only for the sample senders.
- SQLite headers at build time (`pkg-config` and `libsqlite3-dev` on Debian/Ubuntu). The `sqlite` feature of `sqlx` links the system library; it is not bundled.

## Run locally

Start the backend:

```bash
cd backend
cargo run
```

The process prints `API Server listening on TCP :8081` and creates `titan.db` in the working directory unless `DATABASE_URL` is set. See `backend/.env.example`.

Start the dashboard:

```bash
cd frontend
npm install
npm run dev
```

The dev server uses `ws://127.0.0.1:8081/ws`. Set `VITE_API_HOST` to another hostname when the API is not on localhost. The port stays 8081.

Send sample events from `sdk/python` so `titan_client` imports:

```bash
cd sdk/python
python demo.py
```

`python firehose.py` from the repository root sends UDP only.

## Tests

```bash
cd backend && cargo test --locked
cd frontend && npm test && npm run build
```

GitHub Actions (`.github/workflows/ci.yml`) runs the backend tests and the frontend tests plus `npm run build`.

## Docker

`docker-compose up --build` builds the backend image and publishes UDP 8080 and TCP 8081. The SQLite file is stored in the `titan-data` volume at `/app/data/titan.db`. The image needs a current stable Rust image because of the lockfile, and it installs `libsqlite3-dev` to compile `sqlx`.

## Python client

```python
from titan_client import TitanClient

client = TitanClient(host="127.0.0.1")

# Best-effort UDP. Packets can be dropped by the network or by a full queue.
client.send_event_udp(cam_id=1, object_type=2, x=15.4, y=9.1)

# HTTP POST. Returns True when the server responds with 200.
ok = client.send_event_rest(cam_id=1, object_type=2, x=15.4, y=9.1)
```

Run this from `sdk/python`, or put that directory on `PYTHONPATH`.
