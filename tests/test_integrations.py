"""Offline integration tests. Credentials and certificates only exist in this fixture."""

import json
import shutil
import sqlite3
import ssl
import subprocess
import sys
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

from test_e2e import ServerCase, USER


KEY = "f1" * 32
TOKEN = "test-only-integration-credential"


class Sink(BaseHTTPRequestHandler):
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.server.calls.append((self.path, self.headers.get("Authorization"), body))
        if self.path == "/redirect":
            self.send_response(307)
            self.send_header("Location", "/private")
        else:
            self.send_response(200)
        self.end_headers()
        self.wfile.write(b"never-store-the-response-body")

    def log_message(self, *args):
        pass


class Integrations(ServerCase):
    def test_defaults_and_validation(self):
        self.start()
        for path in ["vault", "approvals", "integrations"]:
            self.guest(path, status=[401])
        user = self.login(web=True)
        self.assertEqual(user("integrations"), {"targets": [], "vault_ready": False})
        for name in ["", "a/..", "name/a/b", "a/%2F", "https://example.com/name/repo"]:
            user("integrations/github", {"repository": name}, status=[400])
        user("approvals", {"title": "title", "input": "message", "target": "url"}, status=[400])
        self.assertEqual(user("vault"), [])
        self.assertEqual(user("approvals"), [])

    def test_encryption_scope_and_revocation(self):
        urls = "https://example.org/secret-path,https://example.org/b,http://example.org/insecure"
        self.start(OPENOTTER_VAULT_KEY=KEY, OPENOTTER_WEBHOOK_URLS=urls)
        admin = self.login()
        admin("admin/users", dict(USER, role="user"))
        other = self.login(**USER)
        config = admin("integrations")
        self.assertTrue(config["vault_ready"])
        self.assertNotIn("secret-path", json.dumps(config))
        first, second = [target["id"] for target in config["targets"]]
        data = dict(name="example", target=first, token=TOKEN)
        admin("vault", dict(data, token="invalid\nheader"), status=[400])
        secret = admin("vault", data)
        admin("vault", data, status=[409])
        self.assertNotIn(TOKEN, json.dumps([secret, admin("vault")]))
        with sqlite3.connect(Path(self.tmp.name) / "test.sqlite") as db:
            sealed, = db.execute("SELECT sealed FROM integration_secrets").fetchone()
            self.assertNotIn(TOKEN.encode(), sealed)
            self.assertGreater(len(sealed), len(TOKEN))
        payload = dict(title="Title", input="Test", secret_id=secret["id"], target=first)
        admin("approvals", dict(payload, target=second), status=[404])
        other("approvals", payload, status=[404])
        item = admin("approvals", payload)
        self.assertEqual(item["status"], "pending")
        self.assertEqual(other("approvals"), [])
        self.assertEqual(other("vault"), [])
        secret_path = f"vault/{secret['id']}"
        route = f"approvals/{item['id']}/"
        other(secret_path, method="DELETE", status=[404])
        other(route + "reject", {}, status=[404])
        admin(secret_path, method="DELETE")
        admin(route + "approve", {}, status=[404])
        self.assertEqual(admin("approvals")[0]["status"], "pending")
        admin(route + "reject", {})
        admin(route + "approve", {}, status=[404])
        self.assertEqual(admin("approvals")[0]["status"], "rejected")

    @unittest.skipUnless(sys.platform.startswith("linux") and shutil.which("openssl"),
                         "TLS fixture requires OpenSSL and Linux SSL_CERT_FILE support")
    def test_explicit_delivery_and_redirect_refusal(self):
        root = Path(self.tmp.name)

        def openssl(*args):
            subprocess.run(["openssl", *args], cwd=root, check=True, capture_output=True)

        openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
                "-subj", "/CN=test-ca", "-addext", "basicConstraints=critical,CA:TRUE",
                "-keyout", "ca.key", "-out", "ca.pem")
        openssl("req", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=localhost",
                "-keyout", "leaf.key", "-out", "leaf.csr")
        (root / "ext").write_text("subjectAltName=IP:127.0.0.1\nbasicConstraints=CA:FALSE\n")
        openssl("x509", "-req", "-in", "leaf.csr", "-CA", "ca.pem", "-CAkey", "ca.key",
                "-CAcreateserial", "-days", "1", "-extfile", "ext", "-out", "leaf.pem")
        sink = HTTPServer(("127.0.0.1", 0), Sink)
        self.addCleanup(sink.server_close)
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(root / "leaf.pem", root / "leaf.key")
        sink.socket = context.wrap_socket(sink.socket, server_side=True)
        sink.calls = []
        threading.Thread(target=sink.serve_forever, daemon=True).start()
        self.addCleanup(sink.shutdown)
        base = f"https://127.0.0.1:{sink.server_port}"
        self.start(OPENOTTER_VAULT_KEY=KEY, SSL_CERT_FILE=str(root / "ca.pem"),
                   NO_PROXY="127.0.0.1", no_proxy="127.0.0.1",
                   OPENOTTER_WEBHOOK_URLS=f"{base}/events,{base}/redirect")
        user = self.login()
        first, second = [target["id"] for target in user("integrations")["targets"]]
        secret = user("vault", dict(name="demo", target=first, token=TOKEN))
        data = dict(title="Title", input="Body", target=first, secret_id=secret["id"])
        item = user("approvals", data)
        self.assertEqual(sink.calls, [])
        route = f"approvals/{item['id']}/approve"
        self.assertEqual(user(route, {"input": "ignored"})["status"], "success")
        user(route, {}, status=[404])
        self.assertEqual(sink.calls, [("/events", f"Bearer {TOKEN}", {"title": "Title", "text": "Body"})])
        item = user("approvals", dict(data, target=second, secret_id=None))
        status = user(f"approvals/{item['id']}/approve", {})
        self.assertEqual(status["status"], "failed")
        self.assertEqual(len(sink.calls), 2)
        self.assertIsNone(sink.calls[1][1])
        self.assertNotIn("never-store-the-response-body", json.dumps(user("approvals")))
