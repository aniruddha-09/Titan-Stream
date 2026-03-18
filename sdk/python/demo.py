import time
import random
from titan_client import TitanClient

def main():
    print("Starting Titan-Stream Demo Client...")
    client = TitanClient(host="127.0.0.1")
    
    packet_count = 0
    start_time = time.time()
    
    try:
        while True:
            # Send high-throughput burst via UDP
            for _ in range(50):
                cam_id = random.randint(1, 20)
                object_type = random.randint(1, 5) # 1=person, 2=car, 3=bike
                x = random.uniform(0.0, 20.0)
                y = random.uniform(0.0, 20.0)
                client.send_event_udp(cam_id, object_type, x, y)
                packet_count += 1
            
            # Send a guaranteed event via REST
            client.send_event_rest(cam_id=1, object_type=99, x=10.0, y=10.0)
            packet_count += 1
                
            time.sleep(0.01)
            
            if packet_count % 5000 == 0:
                elapsed = time.time() - start_time
                pps = int(packet_count / elapsed)
                print(f"Sent {packet_count} events. Current rate: ~{pps} Events/Sec")
                
    except KeyboardInterrupt:
        print("\nDemo stopped.")
        print(f"Total events sent: {packet_count}")

if __name__ == "__main__":
    main()
