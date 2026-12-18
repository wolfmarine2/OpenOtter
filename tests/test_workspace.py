"""Workspace features are private even when the other user is a superadmin."""
import json
import threading
from http.server import HTTPServer

from test_e2e import BOT, ROUTINE, USER, Provider, ServerCase


class Workspace(ServerCase):
    def users(self):
        admin = self.login()
        admin("admin/users", dict(USER, role="user"))
        return self.login(**USER, web=True), admin

    def test_spaces_todos_and_activity(self):
        self.start()
        user, admin = self.users()
        bot = user("bots", BOT)["id"]
        other = admin("bots", BOT)["id"]
        space = user("spaces", {"name": "Editorial", "color": "purple"})
        path = f"spaces/{space['id']}"
        user("spaces", {"name": "editorial", "color": "blue"}, status=[409])
        user("spaces", {"name": "Draft", "color": "not-a-color"}, status=[400])
        user(f"bots/{bot}/space", {"space_id": space["id"]}, method="PUT")
        changed = user(path, {"name": "Planning", "color": "teal"}, method="PUT")
        self.assertEqual(changed["bot_ids"], [bot])
        self.assertEqual(user("spaces"), [changed])
        draft = {"title": "Check notes", "details": "私有资料", "bot_id": bot}
        item = user("todos", draft)
        task = user("routines", dict(ROUTINE, bot_id=bot))
        run = user(f"routines/{task['id']}/run", {})
        data = user("workspace")
        self.assertFalse(item["done"])
        self.assertEqual(data["todos"], [item])
        self.assertEqual(data["activity"][0]["id"], run["id"])
        self.assertEqual(data["spaces"], [changed])
        for key in ("spaces", "todos", "activity"):
            self.assertEqual(admin("workspace")[key], [])
        admin(path, method="DELETE", status=[404])
        admin(f"bots/{other}/space", {"space_id": space["id"]}, method="PUT", status=[404])
        admin(f"bots/{bot}/space", {"space_id": None}, method="PUT", status=[404])
        admin("todos", draft, status=[404])
        todo = f"todos/{item['id']}"
        admin(todo, dict(draft, bot_id=other), method="PUT", status=[404])
        admin(todo, method="DELETE", status=[404])
        self.assertTrue(user(todo, dict(draft, done=True), method="PUT")["done"])
        self.assertTrue(user("todos")[0]["done"])
        user(path, method="DELETE")
        self.assertEqual(user("spaces"), [])
        self.assertEqual(user("bots")[0]["id"], bot)
        user(todo, method="DELETE")
        self.assertEqual(user("todos"), [])

    def test_search_read_reaction_reply_and_forward(self):
        self.start()
        user, admin = self.users()
        bot = user("bots", BOT)["id"]
        destination = user("bots", dict(BOT, name="Reviewer"))["id"]
        outsider = admin("bots", BOT)["id"]
        chat = user("chats", {"title": "Planning", "bot_ids": [bot]})["id"]
        messages = f"chats/{chat}/messages"
        first = user(messages, {"content": "Proposal for launch"})
        mid = first[-1]["id"]
        self.assertTrue(user("workspace")["summaries"][0]["unread"])
        self.assertEqual(user("search?q=proposal")[0]["id"], mid)
        self.assertEqual(admin("search?q=proposal"), [])
        admin(f"chats/{chat}/read", {"last_id": mid}, status=[404])
        user(f"chats/{chat}/read", {"last_id": mid})
        self.assertFalse(user("workspace")["summaries"][0]["unread"])
        user(f"chats/{chat}/read", {"last_id": 0})
        self.assertTrue(user("workspace")["summaries"][0]["unread"])
        reaction = f"messages/{mid}/reaction"
        admin(reaction, {"reaction": "✏️"}, method="PUT", status=[404])
        user(reaction, {"reaction": "👍"}, method="PUT")
        self.assertEqual(user(messages)[-1]["reaction"], "👍")
        user(reaction, {"reaction": ""}, method="PUT")
        self.assertEqual(user(messages)[-1]["reaction"], "")
        followup = user(messages, {"content": "Review", "reply_to": mid})
        self.assertEqual(followup[0]["reply_to"], mid)
        self.assertEqual(user(messages)[-2:], followup)
        forward = f"messages/{mid}/forward"
        user(forward, {"bot_id": outsider}, status=[404])
        admin(forward, {"bot_id": outsider}, status=[404])
        self.assertIsNone(user(messages)[1]["forwarded_to"])
        dest = user(forward, {"bot_id": destination})["chat_id"]
        self.assertNotEqual(dest, chat)
        target = f"chats/{dest}/messages"
        sent = user(target)
        self.assertEqual(sent[0]["content"], first[-1]["content"])
        self.assertEqual(user(messages)[1]["forwarded_to"], destination)
        self.assertEqual(user(forward, {"bot_id": destination})["chat_id"], dest)
        self.assertEqual(len(user(target)), 4)
        user(f"chats/{dest}/read", {"last_id": mid}, status=[404])
        user(target, {"content": "No cross-chat reply", "reply_to": mid}, status=[404])

    def test_private_files_and_model_context(self):
        provider = HTTPServer(("127.0.0.1", 0), Provider)
        provider.calls = []
        self.addCleanup(provider.server_close)
        threading.Thread(target=provider.serve_forever, daemon=True).start()
        self.addCleanup(provider.shutdown)
        self.start(
            OPENOTTER_BASE_URL=f"http://127.0.0.1:{provider.server_port}/v1",
            OPENOTTER_MODEL="test-model",
        )
        user, admin = self.users()
        bot = user("bots", BOT)["id"]
        path = f"bots/{bot}/files"
        document = {"name": "minutes.txt", "content": "approved reference", "pinned": True}
        item = user(path, document)
        file_path = f"{path}/{item['id']}"
        admin(path, status=[404])
        admin(path, document, status=[404])
        admin(file_path, document, method="PUT", status=[404])
        admin(file_path, method="DELETE", status=[404])
        user(path, document, status=[409])
        user(path, dict(document, name="../escape"), status=[400])
        user(path, dict(document, name="second", content="a" * 32768), status=[400])
        user(path, {"name": "invalid", "content": "x" * 65537}, status=[400])
        user(path, {"name": "unshared.txt", "content": "withheld reference"})
        chat = user("chats", {"title": "Planning", "bot_ids": [bot]})["id"]
        messages = f"chats/{chat}/messages"
        user(messages, {"content": "Outline"})
        task = user("routines", dict(ROUTINE, bot_id=bot))
        user(f"routines/{task['id']}/run", {})
        self.assertEqual(len(provider.calls), 2)
        for _, _, body in provider.calls:
            self.assertIn("approved reference", body["messages"][-1]["content"])
            self.assertNotIn("approved reference", body["messages"][0]["content"])
            self.assertNotIn("withheld reference", json.dumps(body))
        self.assertNotIn("approved reference", json.dumps(user(messages)))
        user(file_path, dict(document, pinned=False), method="PUT")
        user(messages, {"content": "Review"})
        self.assertNotIn("approved reference", json.dumps(provider.calls[-1]))
        user(file_path, method="DELETE")
        self.assertEqual(len(user(path)), 1)
