#!/usr/bin/env python3
"""Loopback-only HTTP file bridge for one QEMU invocation."""

from contextlib import contextmanager
from hashlib import sha256
import hmac
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
import secrets
import stat
import threading

BUFFER = 64 * 1024
MAX_PATH = 200
MAX_INDEX = 256 * 1024
DIR = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW


class ShareError(Exception):
    def __init__(self, status):
        self.status = status


def metadata(fd):
    with os.fdopen(os.dup(fd), "rb") as file:
        digest = sha256()
        size = 0
        while chunk := file.read(BUFFER):
            digest.update(chunk)
            size += len(chunk)
    os.lseek(fd, 0, os.SEEK_SET)
    return size, digest.hexdigest()


@contextmanager
def parent(root, parts):
    fd = os.dup(root)
    try:
        for piece in parts[:-1]:
            child = os.open(piece, DIR, dir_fd=fd)
            os.close(fd)
            fd = child
        yield fd, parts[-1]
    finally:
        os.close(fd)


def decode_path(value):
    try:
        raw = bytes.fromhex(value)
    except ValueError as exc:
        raise ShareError(400) from exc
    parts = raw.split(b"/")
    if len(raw) > MAX_PATH or len(parts) > 24 or any(
        part in (b"", b".", b"..") or b"\0" in part for part in parts
    ):
        raise ShareError(400)
    return parts


def build_index(fd, prefix, index):
    for entry in sorted(os.listdir(fd), key=os.fsencode):
        name = os.fsencode(entry)
        path = prefix + name
        if len(path) > MAX_PATH or path.count(b"/") >= 24:
            raise ShareError(413)
        info = os.stat(name, dir_fd=fd, follow_symlinks=False)
        mode = info.st_mode & 0o777
        if stat.S_ISDIR(info.st_mode):
            index.extend(f"d {mode:o} {path.hex()}\n".encode("ascii"))
            sub = os.open(name, DIR, dir_fd=fd)
            try:
                build_index(sub, path + b"/", index)
            finally:
                os.close(sub)
        elif stat.S_ISREG(info.st_mode):
            index.extend(f"f {mode:o} {path.hex()}\n".encode("ascii"))
        if len(index) > MAX_INDEX:
            raise ShareError(413)


class Handler(BaseHTTPRequestHandler):
    def setup(self):
        self.request.settimeout(30)
        super().setup()

    def log_message(self, *_):
        pass

    def reply(self, size=0, **headers):
        self.send_response(200)
        self.send_header("Content-Length", str(size))
        for key, value in headers.items():
            self.send_header(key.replace("_", "-"), str(value))
        self.end_headers()

    def handle_request(self, method):
        authorization = self.headers.get("Authorization", "").encode("latin1")
        if not hmac.compare_digest(authorization, b"Bearer " + self.server.token):
            self.send_error(403)
            return
        try:
            method()
        except ShareError as exc:
            self.send_error(exc.status)
        except FileNotFoundError:
            self.send_error(404)
        except (BrokenPipeError, ConnectionResetError, TimeoutError):
            self.close_connection = True
        except (OSError, ValueError):
            self.send_error(409)

    def do_GET(self):
        self.handle_request(self.read_share)

    def read_share(self):
        if self.path == "/index":
            index = bytearray()
            build_index(self.server.root, b"", index)
            self.reply(len(index))
            self.wfile.write(index)
            return
        if not self.path.startswith("/file/"):
            raise ShareError(404)
        with parent(self.server.root, decode_path(self.path[6:])) as (fd, name):
            source = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=fd)
            with os.fdopen(source, "rb") as file:
                info = os.fstat(source)
                if not stat.S_ISREG(info.st_mode):
                    raise ShareError(409)
                size, digest = metadata(source)
                self.reply(size, X_SHA256=digest, X_Mode=f"{info.st_mode & 0o777:o}")
                remainder = size
                while remainder:
                    chunk = file.read(min(remainder, BUFFER))
                    if not chunk:
                        self.close_connection = True
                        break
                    self.wfile.write(chunk)
                    remainder -= len(chunk)

    def do_PUT(self):
        self.handle_request(self.write_share)

    def write_share(self):
        parts = self.path.split("/", 2)
        if len(parts) != 3 or parts[1] not in ("file", "dir"):
            raise ShareError(404)
        mode = int(self.headers.get("X-Mode", ""), 8)
        if not 0 <= mode <= 0o777:
            raise ShareError(400)
        with parent(self.server.root, decode_path(parts[2])) as (fd, name):
            if parts[1] == "dir":
                try:
                    os.mkdir(name, mode, dir_fd=fd)
                except FileExistsError:
                    pass
                directory = os.open(name, DIR, dir_fd=fd)
                try:
                    os.fchmod(directory, mode)
                finally:
                    os.close(directory)
                self.reply()
                return

            length = int(self.headers.get("Content-Length", ""))
            expected = self.headers.get("X-SHA256", "")
            if length < 0 or len(expected) != 64:
                raise ShareError(400)
            temporary = ".resolute-" + secrets.token_hex(16)
            tempfd = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600, dir_fd=fd)
            try:
                with os.fdopen(tempfd, "wb") as file:
                    digest = sha256()
                    while length:
                        chunk = self.rfile.read(min(length, BUFFER))
                        if not chunk:
                            raise ShareError(400)
                        file.write(chunk)
                        digest.update(chunk)
                        length -= len(chunk)
                    if not hmac.compare_digest(digest.hexdigest(), expected):
                        raise ShareError(422)
                    file.flush()
                    os.fchmod(tempfd, mode)
                    os.fsync(tempfd)
                os.replace(temporary, name, src_dir_fd=fd, dst_dir_fd=fd)
            finally:
                try:
                    os.unlink(temporary, dir_fd=fd)
                except FileNotFoundError:
                    pass
            self.reply()


class Server(ThreadingHTTPServer):
    daemon_threads = False
    allow_reuse_address = False


@contextmanager
def share(directory):
    root = os.open(os.path.realpath(directory), DIR)
    try:
        with Server(("127.0.0.1", 0), Handler) as server:
            server.root = root
            server.token = secrets.token_hex(32).encode("ascii")
            worker = threading.Thread(target=server.serve_forever, daemon=True)
            worker.start()
            try:
                yield server.server_port, server.token.decode("ascii")
            finally:
                server.shutdown()
                worker.join()
    finally:
        os.close(root)
