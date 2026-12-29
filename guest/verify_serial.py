import socket
import sys
import time

s = socket.create_connection(("127.0.0.1", 5702), timeout=15)
s.settimeout(0.5)
buf = b""
end = time.time() + 80
while time.time() < end:
    try:
        chunk = s.recv(4096)
        if not chunk:
            break
        buf += chunk
        sys.stdout.buffer.write(chunk)
        sys.stdout.buffer.flush()
        if b"login:" in buf.lower():
            break
    except socket.timeout:
        continue

# Authentication belongs to the operator, never the diagnostic probe.
s.close()
