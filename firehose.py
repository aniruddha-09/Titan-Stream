import socket
import struct
import time
import random

UDP_IP = "127.0.0.1"
UDP_PORT = 8080

def generate_packet():
    # struct Packet { cam_id: u32, object_type: u32, x: f32, y: f32, timestamp: u64, padding: [u8; 40] }
    cam_id = random.randint(1, 20)
    object_type = random.randint(1, 5) # e.g. 1=person, 2=car, 3=bike
    x = random.uniform(0.0, 20.0)
    y = random.uniform(0.0, 20.0)
    timestamp = int(time.time() * 1000)
    padding = bytes(40)
    
    # Pack into 64 bytes (4I2fQ40s translates to roughly what rust expects but let's be explicitly matching sizes)
    # Rust struct:
    # cam_id: u32 (4 bytes)
    # object_type: u32 (4 bytes)
    # x: f32 (4 bytes)
    # y: f32 (4 bytes)
    # timestamp: u64 (8 bytes)
    # padding: [u8; 40] (40 bytes)
    
    # Format: < (little endian), II (2 unsigned ints), ff (2 floats), Q (unsigned long long), 40s (40 bytes)
    packed_data = struct.pack('<IIffQ40s', cam_id, object_type, x, y, timestamp, padding)
    return packed_data

def main():
    print(f"Starting Titan-Stream Firehose Generator...")
    print(f"Target: UDP {UDP_IP}:{UDP_PORT}")
    
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    
    packet_count = 0
    start_time = time.time()
    
    try:
        while True:
            # Send a burst of packets
            for _ in range(100):
                packet = generate_packet()
                sock.sendto(packet, (UDP_IP, UDP_PORT))
                packet_count += 1
            
            # Simple rate limiting to simulate realistic load
            time.sleep(0.01)
            
            if packet_count % 10000 == 0:
                elapsed = time.time() - start_time
                pps = int(packet_count / elapsed)
                print(f"Sent {packet_count} packets. Current rate: ~{pps} PPS")
                
    except KeyboardInterrupt:
        print("\nFirehose stopped.")
        print(f"Total packets sent: {packet_count}")

if __name__ == "__main__":
    main()
