"""Exercise account preferences, browser/native sessions and upgrade from v0.1.0."""
import hashlib
import json
import sqlite3
import threading
import time
from contextlib import closing
from http.server import HTTPServer
from pathlib import Path

from test_e2e import BOT, ROOT, ROUTINE, USER, Client, Provider, ServerCase


class Account(ServerCase):
    def test_update_keeps_old_session_chat_and_routine(self):
        migrations = ROOT / "apps/server/migrations"
        token = "test-session-before-migration"
        with closing(sqlite3.connect(Path(self.tmp.name) / "test.sqlite")) as db:
            for filename in ("001_auth.sql", "002_workspace.sql", "003_bot_model.sql"):
                db.executescript((migrations / filename).read_text(encoding="utf-8"))
            db.executescript("""
                PRAGMA user_version=3;
                INSERT INTO users(id,username,password_hash,role,created_at)
                    VALUES(1,'legacy','unused','superadmin',1);
                INSERT INTO bots(id,owner_id,name,instructions,memory,created_at)
                    VALUES(1,1,'editor','edit','',1);
                INSERT INTO chats(id,owner_id,title,updated_at) VALUES(1,1,'draft',2);
                INSERT INTO chat_bots(owner_id,chat_id,bot_id,position) VALUES(1,1,1,0);
                INSERT INTO messages(chat_id,role,author,content,created_at)
                    VALUES(1,'user','legacy','preserved text',2);
                INSERT INTO routines(id,owner_id,bot_id,name,prompt,interval_minutes,enabled,next_run)
                    VALUES(1,1,1,'brief','summary',60,0,3);
            """)
            db.execute(
                "INSERT INTO sessions(user_id,token_hash,expires_at) VALUES(1,?,?)",
                (hashlib.sha256(token.encode()).hexdigest(), int(time.time()) + 3600),
            )
            db.commit()
        self.start()
        client = Client(self.port)
        client.headers["Authorization"] = "Bearer " + token
        api = client.request
        self.assertEqual(api("me")["username"], "legacy")
        self.assertEqual(api("devices")[0]["kind"], "unknown")
        self.assertEqual(api("chats/1/messages")[0]["content"], "preserved text")
        self.assertEqual(api("routines")[0]["name"], "brief")
        self.assertEqual(api("routines/1/run", {})["status"], "success")
        self.assertEqual(api("settings")["theme"], "system")

    def test_personal_preferences_partial_merge_and_validation(self):
        self.start()
        api = self.login()
        api("admin/users", dict(USER, role="user"))
        user = self.login(**USER)
        before = api("settings")
        self.assertEqual(before["icon"], 0)
        updates = {
            "display_name": "River", "email": "test@example.org", "theme": "light",
            "style": "mono", "icon": 11, "density": "compact", "language": "en",
            "timezone": "America/New_York", "memory": "private notes", "voice": "local",
            "rate": 1.5, "auto_read": True, "markdown": False, "enter_send": False,
            "experimental": True, "notifications": True,
        }
        after = api("settings", updates, method="PATCH")
        self.assertEqual(after, {**before, **updates})
        self.assertEqual(user("settings"), before)
        for invalid in [
            {"version": "99"}, {"role": "superadmin"}, {"theme": "invalid"},
            {"icon": -1}, {"icon": 12}, {"model": "unknown"}, {"voice": 1},
            {"rate": 0}, {"memory": "x" * 8001}, {"notifications": 1},
            {"style": "original", "timezone": "../../traversal"},
        ]:
            api("settings", invalid, method="PATCH", status=[400])
        self.assertEqual(api("settings"), after)
        api("settings", {"theme": "dark"}, method="PATCH")
        self.stop()
        self.start()
        self.assertEqual(self.login()("settings"), dict(after, theme="dark"))

    def test_remote_logout_is_scoped_to_one_account(self):
        self.start()
        web = self.login(web=True)
        desktop = self.login()
        web("admin/users", dict(USER, role="user"))
        other = self.login(**USER)
        current, remote = web("devices")
        self.assertTrue(current["current"])
        self.assertEqual(current["kind"], "web")
        self.assertFalse(remote["current"])
        self.assertEqual(remote["kind"], "client")
        self.assertNotIn("token", json.dumps(remote))
        path = f"devices/{remote['id']}"
        other(path, method="DELETE", status=[404])
        other(path, {"name": "X"}, method="PATCH", status=[404])
        web(path, {"name": "Notebook"}, method="PATCH")
        self.assertEqual(desktop("devices")[0]["name"], "Notebook")
        web(f"devices/{current['id']}", method="DELETE", status=[404])
        web(path, method="DELETE")
        desktop("me", status=[401])
        replacement = self.login()
        web(path, method="DELETE", status=[404])
        self.assertNotEqual(replacement("devices")[0]["id"], remote["id"])

    def test_invitation_permissions_leave_and_organization_privacy(self):
        self.start()
        owner = self.login()
        member = owner("admin/users", dict(USER, role="user"))
        user = self.login(**USER)
        owner("settings", {"email": "test@example.org", "memory": "sensitive"}, method="PATCH")
        owner("bots", BOT)
        org = owner("organization", {"name": "Books"})
        path = f"organization/{org['id']}"
        user(path + "/accept", {}, status=[404])
        self.assertEqual(user("organization"), [])
        owner(path + "/members", {"username": USER["username"]})
        invite = user("organization")
        self.assertNotIn("sensitive", json.dumps(invite))
        self.assertNotIn("example.org", json.dumps(invite))
        self.assertEqual(invite[0]["members"][1]["role"], "invited")
        user(path + "/accept", {})
        self.assertEqual(owner("organization")[0]["members"][1]["role"], "member")
        for method in ("DELETE", "PATCH"):
            user(path, {"name": "no"}, method=method, status=[404])
        user(path + "/members", {"username": "owner"}, status=[404])
        self.assertEqual(user("bots"), [])
        self.assertEqual(user("usage")["bots"], 0)
        user(path + f"/members/{member['id']}", method="DELETE")
        self.assertEqual(user("organization"), [])
        owner(path, {"name": "Books 2"}, method="PATCH")
        owner(path, method="DELETE")
        self.assertEqual(owner("organization"), [])

    def test_chat_and_routine_consume_personalized_context(self):
        provider = HTTPServer(("127.0.0.1", 0), Provider)
        provider.calls = []
        self.addCleanup(provider.server_close)
        threading.Thread(target=provider.serve_forever, daemon=True).start()
        self.addCleanup(provider.shutdown)
        self.start(
            OPENOTTER_BASE_URL=f"http://127.0.0.1:{provider.server_port}/v1",
            OPENOTTER_MODEL="test-model",
            OPENOTTER_MODELS="preferred",
        )
        api = self.login()
        api("settings", {"model": "preferred", "memory": "remember this"}, method="PATCH")
        first = api("bots", BOT)
        second = api("bots", dict(BOT, name="second", model="test-model"))
        chat = api("chats", {"title": "Demo", "bot_ids": [first["id"], second["id"]]})
        task = api("routines", dict(ROUTINE, bot_id=first["id"]))
        api(f"chats/{chat['id']}/messages", {"content": "hello"})
        api(f"routines/{task['id']}/run", {})
        self.assertEqual(
            [body["model"] for _, _, body in provider.calls],
            ["preferred", "test-model", "preferred"],
        )
        for _, _, body in provider.calls:
            self.assertIn("remember this", body["messages"][0]["content"])
        self.assertEqual(api("bots")[-1], first)
        usage = api("usage")
        self.assertEqual(usage["messages"], 3)
        self.assertEqual(usage["replies"], 2)
        self.assertEqual(usage["runs"], 1)
