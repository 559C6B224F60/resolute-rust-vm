#!/usr/bin/env python3
"""Supervise an x86 QEMU session and its optional loopback file bridge."""

from contextlib import contextmanager
from functools import partial
import hashlib
import hmac
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
import re
import secrets
import signal
import stat
import subprocess
import sys
import tempfile
import threading

CHUNK = 64 * 1024
DIR_FLAGS = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW


def digest(stream):
    sha = hashlib.sha256()
    while chunk := stream.read(CHUNK):
        sha.update(chunk)
    return sha.hexdigest()


@contextmanager
def directory(root, parts, create=False):
    fd = os.dup(root)
    try:
        for part in parts:
            if create:
                try:
                    os.mkdir(part, dir_fd=fd)
                except FileExistsError:
                    pass
            next_fd = os.open(part, DIR_FLAGS, dir_fd=fd)
            os.close(fd)
            fd = next_fd
        yield fd
    finally:
        os.close(fd)


class Bridge(BaseHTTPRequestHandler):
    def __init__(self, *args, root, token, **kwargs):
        self.root = root
        self.token = token
        super().__init__(*args, **kwargs)

    def setup(self):
        self.request.settimeout(30)
        super().setup()

    def log_message(self, *_):
        pass

    def response(self, length, sha=None, executable=False):
        self.send_response(200)
        self.send_header('Content-Length', str(length))
        if sha is not None:
            self.send_header('X-SHA256', sha)
            self.send_header('X-Executable', str(int(executable)))
        self.end_headers()

    def handle_request(self, method):
        if not hmac.compare_digest(self.headers.get('Authorization', ''), f'Bearer {self.token}'):
            self.send_error(403)
            return
        try:
            operation, encoded = self.path.removeprefix('/').split('/', 1)
            # Hex-encoded filesystem bytes allow spaces and newlines without URL ambiguity.
            if len(encoded) > 8192 or not re.fullmatch('[0-9a-f]*', encoded):
                raise ValueError('invalid encoding')
            path = bytes.fromhex(encoded)
            parts = path.split(b'/') if path else []
            if any(p in (b'', b'.', b'..') or b'\x00' in p for p in parts):
                raise ValueError('invalid path')
            if method == 'GET' and operation == 'list':
                with directory(self.root, parts) as parent:
                    body = bytearray()
                    for name in sorted(os.listdir(parent)):
                        mode = os.stat(name, dir_fd=parent, follow_symlinks=False).st_mode
                        if stat.S_ISDIR(mode) or stat.S_ISREG(mode):
                            kind = b'd' if stat.S_ISDIR(mode) else b'f'
                            body += kind + b' ' + os.fsencode(name).hex().encode() + b'\n'
                self.response(len(body))
                self.wfile.write(body)
            elif method == 'GET' and operation == 'file' and parts:
                with directory(self.root, parts[:-1]) as parent:
                    fd = os.open(parts[-1], os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=parent)
                    with os.fdopen(fd, 'rb') as stream:
                        info = os.fstat(fd)
                        if not stat.S_ISREG(info.st_mode):
                            raise ValueError('expected a regular file')
                        sha = digest(stream)
                        stream.seek(0)
                        self.response(info.st_size, sha, info.st_mode & 0o111 != 0)
                        remaining = info.st_size
                        while remaining and (chunk := stream.read(min(CHUNK, remaining))):
                            self.wfile.write(chunk)
                            remaining -= len(chunk)
            elif method == 'PUT' and operation == 'directory' and parts:
                with directory(self.root, parts, create=True):
                    self.response(0)
            elif method == 'PUT' and operation == 'file' and parts:
                self.upload(parts)
            else:
                self.send_error(404)
        except (BrokenPipeError, ConnectionResetError, TimeoutError):
            pass
        except (FileNotFoundError, NotADirectoryError):
            self.send_error(404)
        except (OSError, ValueError):
            self.send_error(400)

    def upload(self, parts):
        remaining = int(self.headers.get('Content-Length', '-1'))
        expected = self.headers.get('X-SHA256', '')
        executable = self.headers.get('X-Executable', '')
        if remaining < 0 or not re.fullmatch('[0-9a-f]{64}', expected) or executable not in ('0', '1'):
            raise ValueError('invalid upload headers')
        with directory(self.root, parts[:-1], create=True) as parent:
            temp = '.resolute-' + secrets.token_hex(16)
            fd = os.open(temp, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600, dir_fd=parent)
            try:
                with os.fdopen(fd, 'wb') as stream:
                    sha = hashlib.sha256()
                    while remaining:
                        chunk = self.rfile.read(min(CHUNK, remaining))
                        if not chunk:
                            raise ValueError('truncated upload')
                        stream.write(chunk)
                        sha.update(chunk)
                        remaining -= len(chunk)
                    if not hmac.compare_digest(expected, sha.hexdigest()):
                        raise ValueError('checksum mismatch')
                    os.fchmod(fd, 0o755 if executable == '1' else 0o644)
                    stream.flush()
                    os.fsync(fd)
                os.replace(temp, parts[-1], src_dir_fd=parent, dst_dir_fd=parent)
            finally:
                try:
                    os.unlink(temp, dir_fd=parent)
                except FileNotFoundError:
                    pass
        self.response(0, expected)

    def do_GET(self):
        self.handle_request('GET')

    def do_PUT(self):
        self.handle_request('PUT')


@contextmanager
def share_server(folder):
    if not folder:
        yield None
        return
    root = os.open(os.path.realpath(folder), DIR_FLAGS)
    try:
        token = secrets.token_hex(32)
        handler = partial(Bridge, root=root, token=token)
        with ThreadingHTTPServer(('127.0.0.1', 0), handler) as server:
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                yield server.server_port, token
            finally:
                server.shutdown()
                thread.join()
    finally:
        os.close(root)


def launch(arguments, share, serial):
    settings = []
    command = os.environ.get('VM_RUN')
    nonce = secrets.token_hex(16)
    if command is not None:
        data = os.fsencode(command)
        if len(data) > 1500:
            raise ValueError('VM_RUN is limited to 1500 bytes')
        settings += [f'RESOLUTE_RUN={data.hex()}', f'RESOLUTE_RUN_ID={nonce}']
        device = arguments.index('-chardev') + 1
        arguments[device] += f',logfile={serial}'
    if share:
        port, token = share
        settings += [f'RESOLUTE_SHARE_PORT={port}', f'RESOLUTE_SHARE_TOKEN={token}']
    if os.environ.get('VM_INIT_DATA_DISK') == '1':
        settings.append('RESOLUTE_INIT_DATA_DISK=1')
    arguments[arguments.index('-append') + 1] += ' ' + ' '.join(settings)

    child = None
    stopped = None

    def stop(signum, _frame):
        nonlocal stopped
        stopped = signum
        if child is not None:
            child.terminate()

    for signum in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(signum, stop)
    child = subprocess.Popen(arguments)
    if stopped:
        child.terminate()
    try:
        while True:
            try:
                code = child.wait(timeout=1)
                break
            except subprocess.TimeoutExpired:
                if stopped:
                    child.kill()
    finally:
        if child.poll() is None:
            child.kill()
            child.wait()
    if stopped:
        return 128 + stopped
    if code != 33:
        return code if code > 0 else 128 - code
    if command is None:
        return 0
    with open(serial, 'rb') as stream:
        stream.seek(max(0, stream.seek(0, os.SEEK_END) - 8192))
        matches = re.findall(rb'(?m)^RESOLUTE-RUN ' + nonce.encode() + rb' ([0-9]{1,3})\r*$', stream.read())
    if len(matches) == 1 and int(matches[0]) <= 255:
        return int(matches[0])
    raise ValueError('guest shut down without a valid command result')


def main():
    try:
        with tempfile.TemporaryDirectory(prefix='resolute-') as temp:
            with share_server(os.environ.get('VM_SHARE')) as share:
                return launch(sys.argv[1:], share, os.path.join(temp, 'serial'))
    except (OSError, ValueError) as error:
        print(f'Resolute launcher: {error}', file=sys.stderr)
        return 125


if __name__ == '__main__':
    sys.exit(main())
