"""Test DNS, peer verification and signed Ubuntu package installation over TLS 1.3."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import os
import runpy
import socketserver
import ssl
import struct
import subprocess
import tempfile
import threading

qa = runpy.run_path(str(Path(__file__).resolve().parents[1] / "verify_ubuntu.py"))
run_cmd = qa["run_cmd"]

class Dns(socketserver.BaseRequestHandler):
    def handle(self):
        query, sock = self.request
        print("DNS question received", query[12:].hex(), flush=True)
        expected = b"\x06mirror\x08resolute\x04test\x00\x00\x01\x00\x01"
        if len(query) >= 12 and query[12:] == expected:
            response = query[:2] + struct.pack(">HHHHH", 0x8180, 1, 1, 0, 0) + expected
            response += b"\xc0\x0c" + struct.pack(">HHIH", 1, 1, 5, 4) + bytes([10, 0, 2, 2])
            sock.sendto(response, self.client_address)

with tempfile.TemporaryDirectory() as temp, socketserver.UDPServer(("127.0.0.1", 53), Dns) as dns:
    t = Path(temp)
    cert = t / "ca.pem"
    root_key = t / "ca.key"
    leaf = t / "leaf.pem"
    key = t / "leaf.key"
    csr = t / "leaf.csr"
    ext = t / "leaf.cnf"
    ext.write_text("basicConstraints=CA:FALSE\nsubjectAltName=DNS:mirror.resolute.test\n")
    for command in [
        ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", str(root_key),
         "-out", str(cert), "-days", "2", "-subj", "/CN=Resolute QA CA",
         "-addext", "basicConstraints=critical,CA:TRUE"],
        ["req", "-new", "-newkey", "rsa:2048", "-nodes", "-keyout", str(key),
         "-out", str(csr), "-subj", "/CN=mirror.resolute.test"],
        ["x509", "-req", "-in", str(csr), "-CA", str(cert), "-CAkey", str(root_key),
         "-CAcreateserial", "-out", str(leaf), "-days", "2", "-extfile", str(ext)],
    ]:
        subprocess.run(["openssl", *command], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    root_key.unlink()
    key_for_server = key.read_bytes()
    key.unlink()
    with tempfile.NamedTemporaryFile() as tmp_key:
        tmp_key.write(key_for_server)
        tmp_key.flush()
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.minimum_version = ssl.TLSVersion.TLSv1_3
        context.load_cert_chain(leaf, tmp_key.name)
    https = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=qa["mirror"]))
    https.socket = context.wrap_socket(https.socket, server_side=True)
    http = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=str(t)))
    for server in (dns, http, https):
        threading.Thread(target=server.serve_forever, daemon=True).start()
    overlay = t / "tls.qcow2"
    qa["create_overlay"](overlay)
    p = qa["guest"](overlay)
    helper = os.environ.get("RESOLUTE_QA_APT_HELPER", "/usr/lib/apt/apt-helper") + " download-file"
    path = f":{https.server_port}/dists/resolute/InRelease"
    cmds = [
        ("printf 'nameserver 10.0.2.2\\n' > /etc/resolv.conf", 0, None),
        (f"{helper} https://10.0.2.2{path} /tmp/archive", 100, "UnknownIssuer"),
        ("mkdir -p /etc/ssl/certs", 0, None),
        (f"{helper} http://10.0.2.2:{http.server_port}/ca.pem /etc/ssl/certs/ca-certificates.crt", 0, None),
        (f"{helper} https://10.0.2.2{path} /tmp/archive", 100, "certificate not valid for name"),
        ("printf '10.0.2.2 mirror.resolute.test\\n' >> /etc/hosts", 0, None),
        (f"{helper} https://mirror.resolute.test{path} /tmp/archive", 0, None),
        ("/usr/bin/gpgv --keyring /usr/share/keyrings/ubuntu-archive-keyring.gpg /tmp/archive", 0, "Good signature"),
        ("printf '' > /etc/hosts", 0, None),
        (f"{helper} https://mirror.resolute.test{path} /tmp/archive", 0, None),
    ]
    try:
        for cmd, rc, marker in cmds:
            print(f"$ {cmd}", flush=True)
            print(run_cmd(p, cmd, rc, marker), flush=True)
        qa["verify_archive"](p, f"https://mirror.resolute.test:{https.server_port}")
        qa["shutdown"](p)
        qa["verify_reboot"](overlay)
        qa["verify_fs"](overlay, t)
        print("PASS guest IPv4 DNS, TLS 1.3, hostname/CA validation and installation from signed Ubuntu metadata", flush=True)
    finally:
        p.close(force=True)
