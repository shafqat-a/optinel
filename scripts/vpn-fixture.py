"""Synthetic RDP/SSH ports and private DNS. Only for test-vpn-routing.sh."""
import os
import socket
import struct
import sys
import threading

index, uid, gid = map(int, sys.argv[1:])
servers = []
for address, family in [("10.20.0.12", socket.AF_INET), ("fd42::12", socket.AF_INET6)]:
    for port in (3389, 22):
        server = socket.socket(family, socket.SOCK_STREAM)
        server.bind((address, port))
        server.listen()
        servers.append(server)
dns = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
dns.bind(("10.20.0.12", 53))
os.setgroups([])
os.setgid(gid)
os.setuid(uid)


def reply(client):
    with client:
        while client.recv(1):
            client.sendall(bytes([index]))


def serve(server):
    while True:
        client, _ = server.accept()
        threading.Thread(target=reply, args=(client,), daemon=True).start()


for server in servers:
    threading.Thread(target=serve, args=(server,), daemon=True).start()
print("ready", flush=True)
while True:
    data, peer = dns.recvfrom(512)
    qtype = struct.unpack("!H", data[-4:-2])[0]
    ip = (socket.inet_aton("10.20.0.12") if qtype == 1 else
          socket.inet_pton(socket.AF_INET6, "fd42::12"))
    header = data[:2] + struct.pack("!HHHHH", 0x8180, 1, 1, 0, 0)
    answer = struct.pack("!HHHIH", 0xC00C, qtype, 1, 60, len(ip)) + ip
    dns.sendto(header + data[12:] + answer, peer)
