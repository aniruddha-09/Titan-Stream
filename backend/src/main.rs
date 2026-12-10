use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State, Json,
    },
    response::IntoResponse,
    routing::{get, post},
    Router,
    http::StatusCode,
};
use bytemuck::{Pod, Zeroable};
use colored::Colorize;
use crossbeam_queue::ArrayQueue;
use futures::{sink::SinkExt, stream::StreamExt};
use regex::Regex;
use rstar::{PointDistance, RTree, RTreeObject, AABB};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};
use tokio::{
    net::{TcpListener, UdpSocket},
    sync::{RwLock, mpsc},
    time::{interval, Duration},
};
use tower_http::cors::{CorsLayer, Any};
use sqlx::{sqlite::{SqlitePoolOptions, SqliteConnectOptions}, SqlitePool};
use std::str::FromStr;

const CAPACITY: usize = 1_000_000;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, Serialize, Deserialize)]
pub struct Packet {
    pub cam_id: u32,
    pub object_type: u32,
    pub x: f32,
    pub y: f32,
    pub timestamp: u64,
    #[serde(skip)]
    pub padding: [u32; 10], // 40 bytes padding
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SpatialEntry {
    cam_id: u32,
    object_type: u32,
    point: [f32; 2],
    timestamp: u64,
}

impl RTreeObject for SpatialEntry {
    type Envelope = AABB<[f32; 2]>;
    fn envelope(&self) -> Self::Envelope {
        AABB::from_point(self.point)
    }
}
impl PointDistance for SpatialEntry {
    fn distance_2(&self, point: &[f32; 2]) -> f32 {
        let dx = self.point[0] - point[0];
        let dy = self.point[1] - point[1];
        dx * dx + dy * dy
    }
}

pub struct AppState {
    buffer: ArrayQueue<Packet>,
    spatial_index: RwLock<RTree<SpatialEntry>>,
    packet_count: AtomicUsize,
    db_tx: mpsc::Sender<Packet>,
}

impl AppState {
    fn new(db_tx: mpsc::Sender<Packet>) -> Self {
        Self {
            buffer: ArrayQueue::new(CAPACITY),
            spatial_index: RwLock::new(RTree::new()),
            packet_count: AtomicUsize::new(0),
            db_tx,
        }
    }

    async fn handle_packet(&self, packet: Packet) {
        push_packet(&self.buffer, packet);
        self.packet_count.fetch_add(1, Ordering::Relaxed);

        let mut rtree = self.spatial_index.write().await;
        rtree.insert(SpatialEntry {
            cam_id: packet.cam_id,
            object_type: packet.object_type,
            point: [packet.x, packet.y],
            timestamp: packet.timestamp,
        });

        let _ = self.db_tx.try_send(packet);
    }
}

/// Push into a bounded queue. When the queue is full, drop the oldest packet.
fn push_packet(buffer: &ArrayQueue<Packet>, packet: Packet) {
    if let Err(rejected) = buffer.push(packet) {
        let _ = buffer.pop();
        let _ = buffer.push(rejected);
    }
}

fn count_matches(index: &RTree<SpatialEntry>, cam_id: u32, object_type: u32) -> usize {
    index
        .iter()
        .filter(|entry| entry.cam_id == cam_id && entry.object_type == object_type)
        .count()
}

async fn init_schema(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            cam_id INTEGER NOT NULL,
            object_type INTEGER NOT NULL,
            x REAL NOT NULL,
            y REAL NOT NULL,
            timestamp BIGINT NOT NULL
        );",
    )
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct IngestPayload {
    pub cam_id: u32,
    pub object_type: u32,
    pub x: f32,
    pub y: f32,
    pub timestamp: u64,
}

#[tokio::main]
async fn main() {
    println!("{}", "TITAN-STREAM INITIALIZING...".bright_green().bold());

    // Initialize Database
    let db_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://titan.db".to_string());
    let options = match SqliteConnectOptions::from_str(&db_url) {
        Ok(opt) => opt.create_if_missing(true),
        Err(e) => {
            eprintln!("{}", format!("[FATAL] Invalid DATABASE_URL: {}", e).bright_red());
            return;
        }
    };

    let pool = match SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options).await {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{}", format!("[FATAL] Failed to connect to database: {}", e).bright_red());
                return;
            }
        };

    println!("{}", "[SYSTEM] Connected to SQLite database".bright_green());

    if let Err(e) = init_schema(&pool).await {
        eprintln!("{}", format!("[FATAL] Failed to create schema: {}", e).bright_red());
        return;
    }

    // Spawn DB Writer Task
    let (db_tx, mut db_rx) = mpsc::channel::<Packet>(100_000);
    let pool_clone = pool.clone();
    
    tokio::spawn(async move {
        let mut batch = Vec::new();
        let mut interval = interval(Duration::from_millis(100));
        
        loop {
            tokio::select! {
                Some(packet) = db_rx.recv() => {
                    batch.push(packet);
                    if batch.len() >= 500 {
                        flush_batch(&mut batch, &pool_clone).await;
                    }
                }
                _ = interval.tick() => {
                    if !batch.is_empty() {
                        flush_batch(&mut batch, &pool_clone).await;
                    }
                }
            }
        }
    });

    let state = Arc::new(AppState::new(db_tx));

    // Spawn UDP Listener on port 8080
    let state_udp = state.clone();
    tokio::spawn(async move {
        let socket = match UdpSocket::bind("0.0.0.0:8080").await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{}", format!("[FATAL] Failed to bind UDP port 8080: {}", e).bright_red());
                return;
            }
        };
        println!("{}", "[SYSTEM] Ingestion Engine listening on UDP :8080".bright_green());

        #[repr(align(8))]
        struct AlignedBuf([u8; 1024]);
        
        let mut buf = AlignedBuf([0u8; 1024]);
        loop {
            if let Ok((len, _addr)) = socket.recv_from(&mut buf.0).await {
                if len == 64 {
                    match bytemuck::try_from_bytes::<Packet>(&buf.0[..64]) {
                        Ok(packet) => {
                            state_udp.handle_packet(*packet).await;
                        }
                        Err(e) => {
                            println!("{}", format!("[ALERT] Deserialization failed: {:?}", e).bright_yellow());
                        }
                    }
                } else {
                    println!("{}", "[ALERT] Received malformed packet".bright_yellow());
                }
            }
        }
    });

    // Spawn HTTP/WebSocket Server on port 8081 (or PORT env var)
    let app = Router::new()
        .route("/health", get(health_check))
        .route("/ws", get(ws_handler))
        .route("/api/ingest", post(ingest_handler))
        .layer(CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any))
        .with_state(state);
        
    let port = std::env::var("PORT").unwrap_or_else(|_| "8081".to_string());
    let addr = format!("0.0.0.0:{}", port);
    let listener = match TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("{}", format!("[FATAL] Failed to bind TCP port {}: {}", port, e).bright_red());
            return;
        }
    };
    println!("{}", format!("[SYSTEM] API Server listening on TCP :{}", port).bright_green());
    if let Err(e) = axum::serve(listener, app).await {
        eprintln!("{}", format!("[FATAL] API Server Crashed: {}", e).bright_red());
    }
}

async fn health_check() -> (StatusCode, &'static str) {
    (StatusCode::OK, "Titan-Stream Engine: Operational")
}

async fn flush_batch(batch: &mut Vec<Packet>, pool: &SqlitePool) {
    let mut tx = pool.begin().await.unwrap();
    // In SQLite, inserting multiple rows in a loop inside a transaction is reasonably fast.
    for p in batch.iter() {
        sqlx::query("INSERT INTO events (cam_id, object_type, x, y, timestamp) VALUES (?, ?, ?, ?, ?)")
            .bind(p.cam_id)
            .bind(p.object_type)
            .bind(p.x)
            .bind(p.y)
            .bind(p.timestamp as i64)
            .execute(&mut *tx)
            .await
            .unwrap_or_default();
    }
    tx.commit().await.unwrap_or_default();
    batch.clear();
}

async fn ingest_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<IngestPayload>,
) -> impl IntoResponse {
    let packet = Packet {
        cam_id: payload.cam_id,
        object_type: payload.object_type,
        x: payload.x,
        y: payload.y,
        timestamp: payload.timestamp,
        padding: [0; 10],
    };
    state.handle_packet(packet).await;
    (StatusCode::OK, "Ingested")
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    ws.on_upgrade(|socket| handle_socket(socket, state))
}

async fn handle_socket(socket: WebSocket, state: Arc<AppState>) {
    let (mut sender, mut receiver) = socket.split();
    let (ws_tx, mut ws_rx) = mpsc::channel::<Message>(100);

    let mut write_task = tokio::spawn(async move {
        while let Some(msg) = ws_rx.recv().await {
            if sender.send(msg).await.is_err() {
                break;
            }
        }
    });

    // Stats broadcaster
    let state_clone = state.clone();
    let ws_tx_stats = ws_tx.clone();
    let mut stats_interval = interval(Duration::from_secs(1));
    let mut broadcast_task = tokio::spawn(async move {
        let mut last_count = 0;
        loop {
            stats_interval.tick().await;
            let current_count = state_clone.packet_count.load(Ordering::Relaxed);
            let pps = current_count - last_count;
            last_count = current_count;

            let mem_usage = state_clone.buffer.len();
            let memory_saturation = mem_usage as f64 / CAPACITY as f64;

            let stats = serde_json::json!({
                "type": "stats",
                "pps": pps,
                "memory_saturation": memory_saturation,
                "buffer_count": mem_usage
            });

            if ws_tx_stats.send(Message::Text(stats.to_string())).await.is_err() {
                break;
            }
        }
    });

    // Query parser
    let re = Regex::new(r"^GET WHERE cam_id = (\d+) AND object = (\d+)$").unwrap();
    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            if let Message::Text(text) = msg {
                let text = text.trim();
                if text == "STATS" {
                    let current_count = state.packet_count.load(Ordering::Relaxed);
                    let mem_usage = state.buffer.len();
                    println!("{}", format!("[SYSTEM] Manual STATS Query: count={}, queued={}", current_count, mem_usage).bright_green());
                } else if text.starts_with("SQL ") {
                    let query = text.strip_prefix("SQL ").unwrap();
                    println!("{}", format!("[SYSTEM] SQL Query Executing: {}", query).bright_green());
                } else if let Some(caps) = re.captures(text) {
                    let cam_id: u32 = caps[1].parse().unwrap();
                    let obj_type: u32 = caps[2].parse().unwrap();
                    
                    println!("{}", format!("[SYSTEM] Query Executing: cam_id={}, object={}", cam_id, obj_type).bright_green());
                    
                    let rtree = state.spatial_index.read().await;
                    let count = count_matches(&rtree, cam_id, obj_type);
                    
                    let _ = ws_tx.send(Message::Text(format!("[RESULT] Query Returned {} matches.", count))).await;
                    println!("{}", format!("[SYSTEM] Query Returned {} matches.", count).bright_green());
                } else {
                    println!("{}", format!("[ERROR] Invalid Query Syntax: {}", text).bright_yellow());
                }
            }
        }
    });

    tokio::select! {
        _ = (&mut broadcast_task) => { recv_task.abort(); write_task.abort(); },
        _ = (&mut recv_task) => { broadcast_task.abort(); write_task.abort(); },
        _ = (&mut write_task) => { broadcast_task.abort(); recv_task.abort(); },
    };
}

#[cfg(test)]
mod tests {
    use super::{
        count_matches, flush_batch, health_check, init_schema, push_packet, Packet, SpatialEntry,
    };
    use axum::http::StatusCode;
    use crossbeam_queue::ArrayQueue;
    use rstar::{PointDistance, RTree};
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    fn sample_packet(cam_id: u32) -> Packet {
        Packet {
            cam_id,
            object_type: 2,
            x: 1.5,
            y: 2.5,
            timestamp: 1_700_000_000_000,
            padding: [0; 10],
        }
    }

    fn temp_db_path() -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("titan-test-{}-{n}.db", std::process::id()))
    }

    fn remove_sqlite_files(path: &Path) {
        let _ = std::fs::remove_file(path);
        for suffix in ["-journal", "-wal", "-shm"] {
            let mut name = path.as_os_str().to_owned();
            name.push(suffix);
            let _ = std::fs::remove_file(name);
        }
    }

    #[test]
    fn packet_matches_64_byte_little_endian_layout() {
        let packet = Packet {
            cam_id: 1,
            object_type: 2,
            x: 15.4,
            y: 9.1,
            timestamp: 1_700_000_000_000,
            padding: [0; 10],
        };

        assert_eq!(std::mem::size_of::<Packet>(), 64);
        assert_eq!(std::mem::align_of::<Packet>(), 8);

        let bytes = bytemuck::bytes_of(&packet);
        assert_eq!(&bytes[0..4], &1u32.to_le_bytes());
        assert_eq!(&bytes[4..8], &2u32.to_le_bytes());
        assert_eq!(&bytes[8..12], &15.4f32.to_le_bytes());
        assert_eq!(&bytes[12..16], &9.1f32.to_le_bytes());
        assert_eq!(&bytes[16..24], &1_700_000_000_000u64.to_le_bytes());
        assert!(bytes[24..].iter().all(|byte| *byte == 0));

        let parsed = bytemuck::try_from_bytes::<Packet>(bytes).unwrap();
        assert_eq!(parsed.cam_id, 1);
        assert_eq!(parsed.object_type, 2);
        assert_eq!(parsed.timestamp, 1_700_000_000_000);
        assert!(bytemuck::try_from_bytes::<Packet>(&bytes[..63]).is_err());
    }

    #[test]
    fn full_queue_drops_the_oldest_packet() {
        let queue = ArrayQueue::new(2);
        push_packet(&queue, sample_packet(1));
        push_packet(&queue, sample_packet(2));
        push_packet(&queue, sample_packet(3));

        assert_eq!(queue.pop().unwrap().cam_id, 2);
        assert_eq!(queue.pop().unwrap().cam_id, 3);
        assert!(queue.pop().is_none());
    }

    #[test]
    fn spatial_index_counts_camera_and_object() {
        let person = SpatialEntry {
            cam_id: 1,
            object_type: 2,
            point: [3.0, 4.0],
            timestamp: 10,
        };
        let other = SpatialEntry {
            cam_id: 1,
            object_type: 9,
            point: [0.0, 0.0],
            timestamp: 11,
        };

        assert_eq!(person.distance_2(&[0.0, 0.0]), 25.0);

        let mut index = RTree::new();
        index.insert(person);
        index.insert(other);

        assert_eq!(count_matches(&index, 1, 2), 1);
        assert_eq!(count_matches(&index, 1, 9), 1);
        assert_eq!(count_matches(&index, 4, 2), 0);
    }

    #[tokio::test]
    async fn health_check_is_ok() {
        let (status, body) = health_check().await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("Titan-Stream"));
    }

    #[tokio::test]
    async fn flush_batch_persists_events() {
        let path = temp_db_path();
        let options = SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();

        init_schema(&pool).await.unwrap();

        let mut batch = vec![sample_packet(7)];
        flush_batch(&mut batch, &pool).await;
        assert!(batch.is_empty());

        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events")
            .fetch_one(&pool)
            .await
            .unwrap();
        let cam_id: i64 = sqlx::query_scalar("SELECT cam_id FROM events")
            .fetch_one(&pool)
            .await
            .unwrap();
        let x: f64 = sqlx::query_scalar("SELECT x FROM events")
            .fetch_one(&pool)
            .await
            .unwrap();

        pool.close().await;
        remove_sqlite_files(&path);

        assert_eq!(count, 1);
        assert_eq!(cam_id, 7);
        assert!((x - 1.5).abs() < 1e-6);
    }
}
