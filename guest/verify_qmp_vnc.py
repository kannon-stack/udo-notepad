import json
import socket

s = socket.create_connection(("127.0.0.1", 5703), timeout=5)
f = s.makefile("rw")
print("qmp", f.readline().strip())
f.write(json.dumps({"execute": "qmp_capabilities"}) + "\n")
f.flush()
print("caps", f.readline().strip())
for cmd in ("query-status", "stop", "query-status", "cont", "query-status"):
    f.write(json.dumps({"execute": cmd}) + "\n")
    f.flush()
    while True:
        line = f.readline().strip()
        data = json.loads(line)
        if "event" in data:
            continue
        print(cmd, data)
        break
f.write(json.dumps({"execute": "human-monitor-command", "arguments": {"command-line": "savevm snap0"}}) + "\n")
f.flush()
while True:
    line = f.readline().strip()
    data = json.loads(line)
    if "event" in data:
        continue
    print("savevm", data)
    break
f.write(json.dumps({"execute": "human-monitor-command", "arguments": {"command-line": "info snapshots"}}) + "\n")
f.flush()
while True:
    line = f.readline().strip()
    data = json.loads(line)
    if "event" in data:
        continue
    print("snapshots", data)
    break
s.close()

v = socket.create_connection(("127.0.0.1", 5701), timeout=5)
v.sendall(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n")
resp = v.recv(1024)
print("vnc-ws", resp.split(b"\r\n", 1)[0])
v.close()
