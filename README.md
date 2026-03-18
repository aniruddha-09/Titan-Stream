# Titan-Stream
Production-Ready High-Throughput Real-Time Video Analytics Database

Titan-Stream is a high-performance analytics ingestion engine built for processing real-time object tracking telemetry. It features both sub-millisecond UDP Ingestion and a standard HTTP REST API, backed by a persistent SQLite database and a lightning-fast in-memory Spatial R-Tree.

## Features
- **Zero-Copy UDP Ingestion Engine:** Receive up to 100,000+ packets/sec with zero allocations.
- **REST API:** Standard JSON HTTP endpoint for webhooks and simple integrations.
- **SQLite Persistence:** All incoming events are automatically batched and persisted via `sqlx`.
- **Live Spatial Index:** Maintain lightning-fast `O(log N)` geographical queries using `rstar`.
- **Cyber-Terminal Dashboard:** A customized React/Vite dashboard featuring live updating `Recharts`.
- **Python SDK**: Easy integration with external systems (e.g., Computer Vision pipelines).
- **Industry Standard**: Environment variable management, health checks, and professional deployment configs.
- **Recruiter Ready**: Optimized dashboard and architecture documentation for career portfolios.

## 🚀 How to Run Locally (Source)

### Prerequisites
- Rust & Cargo (`rustup default stable`)
- Node.js & npm
- Python 3

### 1. Start the Backend
```bash
cd backend
cargo run --release
```
_Wait for the terminal logs to say "API Server listening on TCP :8081". It will automatically create an `titan.db` SQLite database._

### 2. Start the Frontend
In a new terminal:
```bash
cd frontend
npm install
npm run dev
```

### 3. Generate Traffic
In a new terminal, use the provided demo script to simulate a mix of high-speed UDP telemetry and REST API calls:
```bash
python sdk/python/demo.py
```

## 🐳 How to Run (Docker)
We provide a `docker-compose.yml` to run the Rust backend alongside a persistent volume for the database.
```bash
docker-compose up -d --build
```
This maps port `8080/udp` and `8081/tcp`. The SQLite database is saved to a persistent Docker volume.

## 🔼 Deploy Frontend on Vercel
1. Set up a Vercel account and link your GitHub repository.
2. Important: In the Vercel Dashboard for this project, go to **Settings > Environment Variables** and add:
   - Key: `VITE_API_HOST`
   - Value: `YOUR_BACKEND_IP_OR_DOMAIN` (e.g., `api.my-titan-stream.com`)
3. Choose the `frontend` folder as the Root Directory, or configure your build command as `cd frontend && npm install && npm run build`.
4. Deploy!

## 🧑‍💻 Using the Python SDK
Copy `sdk/python/titan_client.py` into your own project to start sending real data!
```python
from titan_client import TitanClient

client = TitanClient(host="127.0.0.1")

# Use UDP for high-throughput tracking (e.g., streaming YOLO bounding boxes at 60 FPS)
client.send_event_udp(cam_id=1, object_type=2, x=15.4, y=9.1)

# Use REST for guaranteed delivery (e.g., a car just entered the parking lot)
success = client.send_event_rest(cam_id=1, object_type=2, x=15.4, y=9.1)
```
