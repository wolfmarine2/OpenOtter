"""Run with python3 -B tests/web_smoke.py after building the server and installing Playwright."""
import os
import unittest
import sqlite3
import time
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

from test_e2e import PASSWORD, ServerCase


class Web(ServerCase):
    def test_workspace(self):
        self.start()
        with sync_playwright() as playwright:
            browser = playwright.chromium.launch(executable_path=os.getenv("CHROMIUM_BIN"))
            page = browser.new_page(viewport={"width": 1760, "height": 1024})
            page.on("pageerror", lambda e: print("Browser error", e))
            page.on("console", lambda m: print(m.text) if m.type == "error" else None)
            page.set_default_timeout(11000)
            page.goto(f"http://127.0.0.1:{self.port}/")
            page.locator('[name=username]').fill("owner")
            page.locator('[name=password]').fill(PASSWORD)
            page.locator('form button[type=submit]').click()
            page.locator('[data-action=team]').click()
            expect(page.locator(".shell-chat")).to_have_count(13, timeout=25000)
            expect(page.locator(".ot-title")).to_contain_text("系统研发主管")
            page.locator('.inspector [data-action=shell-todo]').first.click()
            page.locator('#dialog [name=title]').fill("整理首批内测反馈")
            page.locator('#dialog [name=details]').fill("按创建空间、邀请成员和新人引导三个环节分类，记录复现步骤与预期体验。")
            page.locator('#dialog button[type=submit]').click()
            done = page.locator('[data-action=shell-done]')
            expect(done).to_have_count(1)
            with page.expect_response(lambda res: "/api/todos/" in res.url and res.request.method == "PUT"):
                done.check()
            expect(done).to_be_checked()
            page.reload()
            expect(done).to_be_checked()
            page.locator('[data-action=computer]').first.click()
            page.locator('#dialog [name=name]').fill("notes.md")
            page.locator('#dialog [name=content]').fill("meeting notes")
            page.locator('#dialog button[type=submit]').click()
            expect(page.locator('#dialog [data-file]')).to_contain_text("notes.md")
            page.locator('#dialog [data-mode=terminal]').click()
            page.locator('#dialog [name=command]').fill("cat notes.md")
            page.locator('#dialog [name=command]').press("Enter")
            expect(page.locator('#dialog pre')).to_contain_text("meeting notes")
            page.locator('#dialog [data-action=close]').click()
            field = page.locator(".composer textarea")
            field.fill("**请整理** 新人引导和协作流程的内测建议")
            page.locator('[data-action=send]').click()
            expect(page.locator(".reply strong").first).to_be_visible()
            page.locator(".own").hover()
            page.locator('.own [data-action=message-menu]').click()
            page.locator('[data-action=forward]').click()
            page.locator('[data-action=forward-bot]').filter(has_text="测试工程师").click()
            expect(page.locator(".ot-receipt")).to_be_visible()
            page.locator(".reply").hover()
            page.locator('.reply [data-action=reactions]').click()
            page.locator('[data-action=react]').first.click()
            expect(page.locator(".ot-react")).to_be_visible()
            page.locator(".reply").hover()
            page.locator('.reply [data-action=quote]').click()
            field.fill("请给出具体计划")
            page.locator('[data-action=send]').click()
            expect(page.locator(".ot-quote")).to_be_visible()

            # Test-only content for layout checks and documentation captures.
            with sqlite3.connect(Path(self.tmp.name) / "test.sqlite") as db:
                db.execute("UPDATE messages SET content='请整理新人引导和协作流程的内测建议' WHERE id=1")
                db.execute("UPDATE messages SET content='已列出三条主流程和两个边界场景。' WHERE chat_id=6 AND role='assistant'")
                db.execute("UPDATE messages SET content=? WHERE chat_id=1 AND role='assistant' AND id=(SELECT min(id) FROM messages WHERE role='assistant')",
                           ("建议先让一组新成员独立走完入门流程。我会重点看他们在哪里停下来，以及哪些提示能帮助他们继续。",))
                db.execute("UPDATE messages SET content=? WHERE chat_id=1 AND role='assistant' AND id=(SELECT max(id) FROM messages WHERE chat_id=1)",
                    ("## 内测计划\n\n本次从 **首次进入工作区** 开始，记录用户顺利发出第一条消息所需的时间。\n\n"
                     "1. **创建空间**。观察用户能否找到新建入口，确认分组颜色和名称是否方便辨认。\n"
                     "2. **邀请成员**。在不同设备上接受邀请，核对组织成员列表和各自的访问范围。\n"
                     "3. **协作交接**。把一条带有上下文的消息转发给另一位助手，检查转发回执，再用引用回复追问细节。\n\n"
                     "## 记录与验收\n\n- 记录首次成功发送消息的时间和每一步的点击次数。\n"
                     "- 同步收集桌面端和移动端反馈，整理到 `feedback.md`。\n"
                     "- 给每个问题补上复现步骤、预期结果和实际表现。\n\n"
                     "**建议先试跑一次**，确认访谈提纲和记录方式后再安排下一组。",))
                db.execute("INSERT INTO todos(owner_id,bot_id,title,details,done,created_at) VALUES(1,1,?,?,0,?)",
                           ("准备工作区内测", "周五前确认参与人员，安排两轮观察。记录新成员从登录到创建第一位助手的完整流程。",int(time.time())))
            page.reload()
            expect(page.locator(".reply").last).to_contain_text("内测计划")
            expect(page.locator(".reply .ot-h2")).to_have_count(2)
            expect(page.locator(".reply ol li")).to_have_count(3)
            expect(page.locator(".reply ul li")).to_have_count(3)
            def capture(name):
                folder = os.getenv("OPENOTTER_SCREENSHOTS")
                if folder:
                    page.evaluate("document.fonts.ready")
                    page.screenshot(path=str(Path(folder)/f"otter-{name}.jpg"), quality=88, animations="disabled")
            page.mouse.move(1, 1)
            capture("workspace")
            page.locator('[data-action=shell-search]').click()
            page.locator('dialog input[type=search]').fill("访谈提纲")
            page.locator('dialog .shell-result').first.click()
            expect(page.locator(".message").last).to_be_in_viewport()
            page.locator('[data-action=shell-profile]').click()
            page.locator('[data-action=profile]').click()
            prefs = page.locator("#preferences")
            expect(prefs.locator("[data-tab]")).to_have_count(12)
            expect(prefs.locator("[data-pref=icon]")).to_have_count(12)
            page.set_viewport_size({"width":1440,"height":1140})
            capture("settings")
            prefs.locator('[data-pref=theme][value=dark]').click()
            expect(page.locator("html")).to_have_attribute("data-theme","dark")
            page.reload()
            expect(page.locator("html")).to_have_attribute("data-theme","dark")
            page.evaluate("location.hash='settings/spaces'")
            expect(page.locator("#preferences")).to_be_visible()
            for name in ("models","approvals","vault","devices","organization","spaces","memory","voice","usage","labs","updates","general"):
                prefs.locator(f'[data-tab="{name}"]').click()
            prefs.locator('[data-intent=close]').first.click()
            page.set_viewport_size({"width":390,"height":844})
            expect(page.locator(".composer")).to_be_visible()
            capture("mobile")
            self.assertTrue(page.evaluate("document.documentElement.scrollWidth<=innerWidth"))
            browser.close()

    def test_browser(self):
        self.start()
        with sync_playwright() as playwright:
            browser = playwright.chromium.launch(executable_path=os.getenv("CHROMIUM_BIN"))
            page = browser.new_page(viewport={"width": 1360, "height": 840})
            errors = []
            page.on("pageerror", lambda error: (print(error), errors.append(str(error))))
            page.set_default_timeout(12000)
            page.goto(f"http://127.0.0.1:{self.port}/")
            page.locator('[name="username"]').fill("owner")
            page.locator('[name="password"]').fill(PASSWORD)
            page.locator('form button[type="submit"]').click()

            def action(name):
                page.locator(f'[data-action="{name}"]').first.click()

            def save():
                page.locator('#dialog button[type="submit"]').click()

            expect(page.locator(".template")).to_have_count(3)
            action("template")
            save()
            expect(page.locator('main [data-action="chat-with"]')).to_have_count(1)
            page.locator(".bar [data-action=bot]").click()
            page.locator('dialog [name="name"]').fill("小河")
            page.locator('dialog [name="instructions"]').fill("整理会议纪要")
            save()
            expect(page.locator('main [data-action="chat-with"]')).to_have_count(2)
            action("chat")
            page.locator('dialog [name="title"]').fill("周例会")
            for checkbox in page.locator('dialog [name="bot_ids"]').all():
                checkbox.check()
            save()
            text = "@小河 讨论 <section> 标题"
            page.locator(".composer textarea").fill(text)
            action("send")
            expect(page.locator(".reply")).to_have_count(1)
            expect(page.locator(".reply")).to_contain_text(text)
            page.set_viewport_size({"width": 390, "height": 844})
            page.locator(".reply").hover()
            page.locator(".reply [data-action=message-menu]").click()
            action("save-message")
            save()
            expect(page.locator(".article")).to_contain_text(text)
            action("share")
            action("toggle-share")
            url = page.locator("dialog input[readonly]").input_value()
            reader = browser.new_page()
            reader.goto(url)
            expect(reader.locator(".article")).to_contain_text(text)
            action("toggle-share")
            expect(page.locator("dialog input[readonly]")).to_have_count(0)
            reader.reload()
            expect(reader.locator(".article")).to_have_count(0)
            expect(reader.get_by_text("找不到该资源")).to_be_visible()
            action("close")
            page.locator(".bar .mobile").click()
            action("shell-profile")
            page.locator('[href="#routines"]').click()
            action("routine")
            page.locator('dialog [name="name"]').fill("摘要")
            page.locator('dialog [name="prompt"]').fill("写一句话")
            save()
            action("run")
            expect(page.locator(".run")).to_contain_text("成功")
            action("close")
            page.locator(".bar .mobile").click()
            action("shell-profile")
            page.locator('[href="#admin"]').click()
            action("user")
            page.locator('dialog [name="username"]').fill("alice")
            page.locator('dialog [name="password"]').fill(PASSWORD)
            save()
            expect(page.get_by_role("heading", name="alice")).to_be_visible()
            self.assertTrue(page.evaluate("document.documentElement.scrollWidth <= innerWidth"))
            self.assertFalse(errors)
            browser.close()


if __name__ == "__main__":
    unittest.main()
