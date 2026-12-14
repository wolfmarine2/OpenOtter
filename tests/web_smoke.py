"""Run with python3 -B tests/web_smoke.py after building the server and installing Playwright."""
import os
import unittest

from playwright.sync_api import expect, sync_playwright

from test_e2e import PASSWORD, ServerCase


class Web(ServerCase):
    def test_browser(self):
        self.start()
        with sync_playwright() as playwright:
            browser = playwright.chromium.launch(executable_path=os.getenv("CHROMIUM_BIN"))
            page = browser.new_page(viewport={"width": 1360, "height": 840})
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.set_default_timeout(12000)
            page.goto(f"http://127.0.0.1:{self.port}/")
            page.locator('[name="username"]').fill("owner")
            page.locator('[name="password"]').fill(PASSWORD)
            page.locator('form button[type="submit"]').click()

            def action(name):
                page.locator(f'[data-action="{name}"]').first.click()

            def save():
                page.locator('dialog button[type="submit"]').click()

            expect(page.locator(".template")).to_have_count(3)
            action("template")
            save()
            expect(page.locator('[data-action="chat-with"]')).to_have_count(1)
            action("bot")
            page.locator('dialog [name="name"]').fill("小河")
            page.locator('dialog [name="instructions"]').fill("整理会议纪要")
            save()
            expect(page.locator('[data-action="chat-with"]')).to_have_count(2)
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
            page.locator('[href="#routines"]').click()
            action("routine")
            page.locator('dialog [name="name"]').fill("摘要")
            page.locator('dialog [name="prompt"]').fill("写一句话")
            save()
            action("run")
            expect(page.locator(".run")).to_contain_text("成功")
            action("close")
            page.locator(".bar .mobile").click()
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
