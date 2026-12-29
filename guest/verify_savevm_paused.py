import json
import socket

s = socket.create_connection(("127.0.0.1", 5703), timeout=5)
f = s.makefile("rw")
f.readline()
f.write(json.dumps({"execute": "qmp_capabilities"}) + "\n")
f.flush()
f.readline()

def call(payload):
    f.write(json.dumps(payload) + "\n")
    f.flush()
    while True:
        data = json.loads(f.readline())
        if "event" in data:
            continue
        return data

print("stop", call({"execute": "stop"}))
print("savevm", call({"execute": "human-monitor-command", "arguments": {"command-line": "savevm snap0"}}))
print("snaps", call({"execute": "human-monitor-command", "arguments": {"command-line": "info snapshots"}}))
print("cont", call({"execute": "cont"}))
s.close()
