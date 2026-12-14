"""Run after cargo build -p openotter-server with python3 -B -m unittest discover -s tests -v."""

import http.client
import json
import os
import socket
import sqlite3
import subprocess
import tempfile
import threading
import time
import unittest
from http.cookies import SimpleCookie
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.getenv("OPENOTTER_BIN", ROOT / "target/debug/openotter-server")).resolve()
PASSWORD = "test-only-passphrase"
USER = {"username": "alice", "password": PASSWORD}
BOT = {"name": "小河", "instructions": "撰写每周简报", "memory": "时区为上海"}
PAGE = {"title": "团队简报", "content": "本周的工作进展。"}
ROUTINE = {"name": "摘要", "prompt": "生成摘要", "interval_minutes": 60, "enabled": True}


class Client:
    def __init__(self, port):
        self.port = port
        self.headers = {"Content-Type": "application/json"}

    def request(self, path, body=None, *, method=None, status=range(200, 300), headers=None):
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=20)
        try:
            method = method or ("GET" if body is None else "POST")
            data = None if body is None else json.dumps(body).encode()
            conn.request(method, "/api/" + path, data, {**self.headers, **(headers or {})})
            resp = conn.getresponse()
            self.cookie = resp.getheader("Set-Cookie")
            raw = resp.read()
            if resp.status not in status:
                raise AssertionError(f"{method} {path} returned {resp.status}: {raw.decode()}")
            return json.loads(raw)
        finally:
            conn.close()


class Provider(BaseHTTPRequestHandler):
    """Respond locally and fail a selected participant, even if the server retries."""

    def do_POST(self):
        payload = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.server.calls.append((self.path, self.headers.get("Authorization"), payload))
        prompt = payload["messages"][0]["content"]
        if "故障测试" in prompt:
            self.send_response(503)
            reply = {"error": {"message": "private-provider-diagnostics"}}
        else:
            self.send_response(200)
            reply = {"choices": [{"message": {"role": "assistant", "content": "已生成"}}]}
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(reply).encode())

    def log_message(self, *args):
        pass


class ServerCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            self.port = sock.getsockname()[1]
        self.guest = Client(self.port).request

    def start(self, **provider):
        # Keep credentials, real databases and provider settings out of this test run.
        env = {k: v for k, v in os.environ.items() if not k.startswith("OPENOTTER_")}
        env.update(
            OPENOTTER_BIND=f"127.0.0.1:{self.port}",
            OPENOTTER_DB=str(Path(self.tmp.name) / "test.sqlite"),
            OPENOTTER_ADMIN_USERNAME="owner",
            OPENOTTER_ADMIN_PASSWORD=PASSWORD,
            **provider,
        )
        self.proc = subprocess.Popen([BIN], env=env, cwd=self.tmp.name)
        self.addCleanup(self.stop)
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline:
            if self.proc.poll() is not None:
                self.fail(f"Server exited with status {self.proc.returncode}")
            try:
                self.assertEqual(self.guest("health"), {"ok": True})
                return
            except ConnectionRefusedError:
                time.sleep(0.05)
        self.fail("Server did not start")

    def stop(self):
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()

    def login(self, username="owner", password=PASSWORD, *, web=False):
        client = Client(self.port)
        credentials = {"username": username, "password": password}
        info = client.request("login" if web else "token", credentials)
        self.assertEqual(info["user"]["username"], username)
        if web:
            self.assertIsNone(info.get("token"))
            (cookie,) = SimpleCookie(client.cookie).values()
            self.assertTrue(cookie["httponly"])
            self.assertEqual(cookie["samesite"].lower(), "strict")
            client.headers["Cookie"] = f"{cookie.key}={cookie.value}"
        else:
            self.assertTrue(info["token"])
            client.headers["Authorization"] = "Bearer " + info["token"]
        return client.request



class OpenOtter(ServerCase):
    def test_admin_controls_and_revocation(self):
        self.start()
        self.guest("admin/users", status=[401])
        admin = self.login(web=True)
        owner = admin("me")
        self.assertEqual(owner["role"], "superadmin")
        for change in ({"enabled": False}, {"role": "user"}):
            admin(f"admin/users/{owner['id']}", change, method="PATCH", status=[400, 403, 409])

        member = admin("admin/users", dict(USER, role="user"))
        account = f"admin/users/{member['id']}"
        user = self.login(**USER)
        user("admin/users", status=[403])
        user("admin/audit", status=[403])
        user(account, {"role": "superadmin"}, method="PATCH", status=[403])
        admin(account, {"enabled": False}, method="PATCH")
        user("me", status=[401])
        self.guest("token", USER, status=[401, 403])
        admin(account, {"enabled": True, "role": "superadmin"}, method="PATCH")
        user("me", status=[401])
        promoted = self.login(**USER)
        self.assertEqual(len(promoted("admin/users")), 2)
        admin(account, {"role": "user"}, method="PATCH")
        promoted("admin/users", status=[401, 403])

        audit = admin("admin/audit")
        self.assertTrue(any(event["actor"] == "owner" for event in audit))
        self.assertNotIn(PASSWORD, json.dumps(audit))

    def test_password_change_survives_bootstrap_and_revokes_sessions(self):
        self.start()
        desktop = self.login()
        web = self.login(web=True)
        new_password = PASSWORD + "-changed"
        web("password", {"current_password": PASSWORD, "password": new_password})
        desktop("me", status=[401])
        web("me", status=[401])
        self.stop()
        self.start()
        self.guest("login", {"username": "owner", "password": PASSWORD}, status=[401])
        session = self.login(password=new_password)
        session("logout", {})
        session("me", status=[401])

    def test_private_workspaces_and_page_sharing(self):
        self.start()
        admin = self.login()
        admin("admin/users", dict(USER, role="user"))
        user = self.login(**USER, web=True)
        bot_id = user("bots", BOT)["id"]
        chat = {"title": "私聊", "bot_ids": [bot_id]}
        routine = dict(ROUTINE, bot_id=bot_id)
        chat_id = user("chats", chat)["id"]
        task_id = user("routines", routine)["id"]
        page_id = user("pages", PAGE)["id"]
        share = f"pages/{page_id}/share"

        # Admin authority covers account management, not reading private content.
        for collection in ("bots", "chats", "routines", "pages"):
            self.assertEqual(admin(collection), [])
        admin("chats", chat, status=[400, 403, 404])
        admin("routines", routine, status=[400, 403, 404])
        admin(f"bots/{bot_id}", BOT, method="PUT", status=[403, 404])
        admin(f"chats/{chat_id}/messages", status=[403, 404])
        admin(f"routines/{task_id}/run", {}, status=[403, 404])
        admin(share, {"shared": True}, method="PUT", status=[403, 404])

        shared = user(share, {"shared": True}, method="PUT")
        public_url = "shared/" + shared["share_id"]
        self.assertEqual(self.guest(public_url)["content"], PAGE["content"])
        user(share, {"shared": False}, method="PUT")
        self.guest(public_url, status=[404])
        renewed = user(share, {"shared": True}, method="PUT")
        self.assertNotEqual(renewed["share_id"], shared["share_id"])
        self.guest(public_url, status=[404])
        user(f"pages/{page_id}", method="DELETE")
        self.guest("shared/" + renewed["share_id"], status=[404])
        self.assertEqual(user("pages"), [])

    def test_demo_chat_and_bot_dependencies(self):
        self.start()
        api = self.login()
        self.assertTrue(api("info")["demo"])
        bot_id = api("bots", BOT)["id"]
        chat = api("chats", {"title": "演示", "bot_ids": [bot_id]})
        api(f"bots/{bot_id}", method="DELETE", status=[400, 409])
        messages = f"chats/{chat['id']}/messages"
        turn = api(messages, {"content": "你好"})
        self.assertEqual([m["role"] for m in turn], ["user", "assistant"])
        self.assertIn("你好", turn[1]["content"])
        self.stop()
        self.start()
        api = self.login()
        self.assertEqual(api(messages), turn)
        api(f"chats/{chat['id']}", method="DELETE")
        api(f"bots/{bot_id}", method="DELETE")
        self.assertEqual(api("bots"), [])

    def test_scheduler_recovers_overdue_job_once_across_restart(self):
        self.start()
        api = self.login()
        bot = api("bots", BOT)
        routine = api("routines", dict(ROUTINE, bot_id=bot["id"]))
        self.stop()
        # Move the deadline back while offline to avoid waiting an hour in CI.
        with sqlite3.connect(Path(self.tmp.name) / "test.sqlite") as db:
            db.execute("UPDATE routines SET next_run=1 WHERE id=?", (routine["id"],))
        db.close()
        self.start()
        api = self.login()
        deadline = time.monotonic() + 12
        while True:
            runs = api(f"routines/{routine['id']}/runs")
            if runs and runs[0]["status"] != "running":
                break
            self.assertLess(time.monotonic(), deadline)
            time.sleep(0.2)
        self.assertEqual(len(runs), 1)
        self.assertEqual(runs[0]["status"], "success")
        self.assertGreater(api("routines")[0]["next_run"], time.time())
        self.stop()
        self.start()
        self.assertEqual(self.login()(f"routines/{routine['id']}/runs"), runs)

    def test_cli_shares_web_data_and_revokes_its_session(self):
        executable = BIN.with_name("openotter.exe" if os.name == "nt" else "openotter")
        if not executable.exists():
            self.skipTest("build openotter-cli for the CLI integration test")
        self.start()

        def cli(*args, stdin=""):
            env = dict(os.environ, OPENOTTER_USER="owner", OPENOTTER_PASSWORD=PASSWORD,
                       OPENOTTER_SERVER=f"http://127.0.0.1:{self.port}")
            result = subprocess.run([executable, "--json", *args], env=env, input=stdin,
                                    capture_output=True, text=True, check=True, timeout=20)
            return json.loads(result.stdout)

        self.assertTrue(cli("info")["demo"])
        bot = cli("bot", "create", BOT["name"], BOT["instructions"], "--memory", BOT["memory"])
        chat = cli("chat", "create", "跨端测试", str(bot["id"]))
        turn = cli("ask", str(chat["id"]), "-", stdin="请归纳要点")
        with sqlite3.connect(Path(self.tmp.name) / "test.sqlite") as db:
            self.assertEqual(db.execute("SELECT COUNT(*) FROM sessions").fetchone()[0], 0)
        db.close()
        self.assertEqual(self.login(web=True)(f"chats/{chat['id']}/messages"), turn)

    def test_invalid_inputs_and_private_share(self):
        self.start()
        api = self.login(web=True)
        self.assertIn("error", api("bots", {"name": 123}, status=[422]))
        self.assertIn("error", api("chats/bad/messages", status=[400]))
        api("bots", dict(BOT, name="two names"), status=[400])
        bot = api("bots", BOT)
        api("bots", BOT, status=[409])
        api("chats", {"title": "重复", "bot_ids": [bot["id"], bot["id"]]}, status=[400])
        api("routines", dict(ROUTINE, bot_id=bot["id"], interval_minutes=0), status=[400])
        page = api("pages", PAGE)
        self.assertIsNone(page["share_id"])
        self.guest("shared/unknown", status=[404])
        api("pages", PAGE, status=[403], headers={"Sec-Fetch-Site": "cross-site"})
        self.assertEqual(api("pages"), [page])

    def test_provider_groups_failure_atomicity_and_routine_history(self):
        provider = HTTPServer(("127.0.0.1", 0), Provider)
        provider.calls = []
        self.addCleanup(provider.server_close)
        threading.Thread(target=provider.serve_forever, daemon=True).start()
        self.addCleanup(provider.shutdown)
        self.start(
            OPENOTTER_BASE_URL=f"http://127.0.0.1:{provider.server_port}/v1",
            OPENOTTER_MODEL="test-model",
            OPENOTTER_MODELS="editor-model,test-model",
            OPENOTTER_API_KEY="test-key",
        )
        api = self.login()
        self.assertFalse(api("info")["demo"])
        self.assertEqual(api("info")["models"], ["test-model", "editor-model"])
        api("bots", dict(BOT, model="not-approved"), status=[400])
        a = api("bots", dict(BOT, model="editor-model"))["id"]
        second = {"name": "海獭", "instructions": "整理日程", "memory": "偏好短句"}
        b = api("bots", second)["id"]
        chat = api("chats", {"title": "工作群", "bot_ids": [a, b]})
        messages = f"chats/{chat['id']}/messages"
        group = api(messages, {"content": "今天的安排"})
        self.assertEqual([m["author"] for m in group[1:]], [BOT["name"], second["name"]])
        one = api(messages, {"content": "@海獭 请继续"})
        self.assertEqual(len(one), 2)
        self.assertEqual(one[-1]["author"], second["name"])
        self.assertEqual(len(provider.calls), 3)
        self.assertEqual(provider.calls[0][2]["model"], "editor-model")
        path, auth, body = provider.calls[-1]
        self.assertEqual(path, "/v1/chat/completions")
        self.assertEqual(auth, "Bearer test-key")
        self.assertEqual(body["model"], "test-model")
        context = body["messages"]
        self.assertEqual(context[0]["role"], "system")
        self.assertIn(second["instructions"], context[0]["content"])
        self.assertIn(second["memory"], context[0]["content"])
        self.assertTrue(any("今天的安排" in m["content"] for m in context))
        self.assertIn("请继续", context[-1]["content"])

        api(f"bots/{b}", dict(second, instructions="故障测试"), method="PUT")
        error = api(messages, {"content": "模拟失败"}, status=[502])
        self.assertNotIn("private-provider-diagnostics", error["error"])
        self.assertEqual(api(messages), group + one)

        for bot, expected in [(a, "success"), (b, "error")]:
            task = api("routines", dict(ROUTINE, bot_id=bot, name=f"摘要{bot}"))
            resource = f"routines/{task['id']}"
            run = api(resource + "/run", {})
            self.assertEqual(run["status"], expected)
            if expected == "success":
                self.assertEqual(run["output"], "已生成")
            else:
                self.assertNotIn("private-provider-diagnostics", run["output"])
            self.assertEqual(api(resource + "/runs"), [run])


if __name__ == "__main__":
    unittest.main()
