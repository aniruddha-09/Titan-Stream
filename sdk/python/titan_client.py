import socket
import struct
import time
import json
import urllib.request
import urllib.error

class TitanClient:
    def __init__(self, host="127.0.0.1", udp_port=8080, api_port=8081):
        self.host = host
        self.udp_port = udp_port
        self.api_port = api_port
        self.udp_socket = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.api_base_url = f"http://{host}:{api_port}/api"

    def send_event_udp(self, cam_id: int, object_type: int, x: float, y: float, timestamp_ms: int | None = None):
        """
        Sends an event to Titan-Stream using the ultra-fast UDP Zero-Copy ingestion engine.
        Best for high-throughput live streams where occasional packet loss is acceptable.
        """
        if timestamp_ms is None:
            timestamp_ms = int(time.time() * 1000)
            
        padding = bytes(40)
        # Format: < (little endian), II (2 unsigned ints), ff (2 floats), Q (unsigned long long), 40s (40 bytes)
        packed_data = struct.pack('<IIffQ40s', cam_id, object_type, x, y, timestamp_ms, padding)
        self.udp_socket.sendto(packed_data, (self.host, self.udp_port))

    def send_event_rest(self, cam_id: int, object_type: int, x: float, y: float, timestamp_ms: int | None = None):
        """
        Sends an event to Titan-Stream using the REST HTTP API.
        Best for guaranteed delivery, webhooks, and simpler integrations.
        """
        if timestamp_ms is None:
            timestamp_ms = int(time.time() * 1000)
            
        payload = {
            "cam_id": cam_id,
            "object_type": object_type,
            "x": x,
            "y": y,
            "timestamp": timestamp_ms
        }
        
        data = json.dumps(payload).encode('utf-8')
        req = urllib.request.Request(f"{self.api_base_url}/ingest", data=data, headers={'Content-Type': 'application/json'})
        
        try:
            with urllib.request.urlopen(req, timeout=2) as response:
                return response.status == 200
        except urllib.error.URLError as e:
            print(f"REST Ingestion Error: {e.reason}")
            return False
