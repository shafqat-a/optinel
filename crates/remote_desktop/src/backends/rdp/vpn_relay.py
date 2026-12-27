"""Run inside a fresh network namespace. Only the local relay is reachable."""
import os
import socket
import sys
import threading


def copy(reader, writer):
    try:
        while block := reader.recv(65536):
            writer.sendall(block)
    except OSError:
        pass
    finally:
        try:
            writer.shutdown(socket.SHUT_WR)
        except OSError:
            pass


def bridge(client):
    with client, socket.socket(socket.AF_UNIX) as stream:
        stream.connect("/run/optinel/relay")
        upstream = threading.Thread(target=copy, args=(client, stream), daemon=True)
        upstream.start()
        copy(stream, client)
        upstream.join()


if [name for _, name in socket.if_nameindex()] != ["lo"]:
    sys.exit("The desktop helper requires an isolated network.")
relay = socket.socket()
relay.bind(("127.0.0.1", int(sys.argv[1])))
relay.listen()
if os.fork():
    relay.close()
    os.execv(sys.argv[2], sys.argv[2:])
os.close(0)
os.close(1)
while True:
    conn, _ = relay.accept()
    threading.Thread(target=bridge, args=(conn,), daemon=True).start()
