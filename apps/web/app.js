import { html, icon, byId, button, shareUrl, errorBox } from "./ui.js";
import { syncSpeechButtons, read, stopSpeech } from "./speech.js";
import { workspace, shared, runHistory } from "./views.js";
import {
  login, modal, botForm, chatForm, routineForm, pageForm, shareForm,
  userForm, passwordForm, profile, templates, confirmDelete
} from "./forms.js";

const app = document.querySelector("#app");
const dialog = document.querySelector("#dialog");
const toast = document.querySelector("#toast");
const publicView = location.pathname.startsWith("/share/");
const channel = !publicView && "BroadcastChannel" in window && new BroadcastChannel("openotter-session");
const collections = {bot: "bots", chat: "chats", routine: "routines", page: "pages", user: "admin/users"};
let state = {};
let revision = 0;
let noticeTimer;
let installEvent;

function notify(message) {
  clearTimeout(noticeTimer);
  if (dialog.open) dialog.append(toast);
  else document.body.append(toast);
  toast.textContent = message;
  noticeTimer = setTimeout(() => { toast.textContent = ""; }, 3000);
}

function show(markup) {
  dialog.innerHTML = markup;
  if (!dialog.open) dialog.showModal();
  dialog.scrollTop = 0;
  const input = dialog.querySelector("input:not([readonly]),textarea");
  if (input && matchMedia("(pointer: fine)").matches) input.focus();
}

function signedOut(message) {
  revision++;
  dialog.close();
  stopSpeech();
  state = {};
  history.replaceState(null, "", "/");
  document.title = "登录工作区 · OpenOtter";
  app.innerHTML = login;
  if (message) notify(message);
}

async function api(path, method = "GET", data) {
  const response = await fetch("/api/" + path, {
    method, credentials: "same-origin", cache: "no-store",
    headers: data ? {"Content-Type": "application/json"} : {},
    body: JSON.stringify(data)
  }).catch(() => { throw new Error("无法连接服务器，请检查网络后重试。"); });
  const result = await response.json().catch(() => null);
  if (response.status === 401 && path !== "login" && !publicView) {
    signedOut(state.me ? "登录已失效，请重新登录。" : "");
  }
  if (!response.ok || result == null) {
    throw new Error(result?.error || "请求失败，请稍后重试。");
  }
  return result;
}

function scrollToLatest() {
  const thread = app.querySelector(".thread");
  if (thread) thread.scrollTop = thread.scrollHeight;
}

// Fetch a consistent view for the current route. Ignore older responses when
// the user changes views, signs out, or follows a shared link.
async function load() {
  const version = ++revision;
  stopSpeech();
  dialog.close();
  try {
    if (publicView) {
      const shareId = location.pathname.slice("/share/".length);
      if (!/^[a-zA-Z0-9_-]+$/.test(shareId)) throw new Error("分享链接无效。");
      const page = await api("shared/" + shareId);
      if (version !== revision) return;
      document.title = page.title + " · OpenOtter";
      app.innerHTML = shared(page);
      return;
    }
    const me = await api("me");
    if (version !== revision) return;
    const [bots, chats, info] = await Promise.all(["bots", "chats", "info"].map(key => api(key)));
    const [section, id] = location.hash.slice(1).split("/");
    const next = {me, bots, chats, info, tab: "bots"};
    if (section === "chat") {
      const chat = byId(chats, Number(id));
      if (chat) {
        next.chat = chat;
        next.tab = section;
        next.messages = await api("chats/" + chat.id + "/messages");
      }
    } else if (section === "pages") {
      next.tab = section;
      next.pages = await api("pages");
      next.page = byId(next.pages, Number(id));
    } else if (section === "routines") {
      next.tab = section;
      next.routines = await api("routines");
    } else if (section === "admin" && me.role === "superadmin") {
      next.tab = section;
      [next.users, next.audit] = await Promise.all([api("admin/users"), api("admin/audit")]);
    }
    if (version !== revision) return;
    state = next;
    app.innerHTML = workspace(state);
    syncSpeechButtons();
    scrollToLatest();
  } catch (error) {
    if (version !== revision) return;
    app.innerHTML = html`<main class="loading"><h1>OpenOtter</h1><p>${error.message}</p>
      <div class="row"><a class="outline" href="/">返回首页</a>${button("refresh", "重试", "refresh", "primary")}</div></main>`;
  }
}

function navigate(route) {
  dialog.close();
  if (route && location.hash !== "#" + route) location.hash = route;
  else load();
}

function needBot() {
  if (state.bots.length) return false;
  show(modal("先创建一位助手", html`
    <p>你需要至少一位助手才能开始对话或安排任务。</p>
    <footer>${button("close", "取消", "", "outline")}${button("bot", "创建助手", "plus", "primary")}</footer>`));
  return true;
}

async function copyText(text) {
  try {
    await navigator.clipboard.writeText(text);
    notify("已复制");
  } catch {
    show(modal("请手动复制", html`<textarea aria-label="复制内容" rows="6" readonly>${text}</textarea>`));
    dialog.querySelector("textarea").select();
  }
}

function menu(open) {
  const workspace = app.querySelector(".workspace");
  if (!workspace) return;
  workspace.classList.toggle("expanded", open);
  workspace.querySelector("main").inert = open;
  workspace.querySelector(open ? "aside .mobile" : "main .mobile").focus();
}

async function handleClick(target) {
  const {action} = target.dataset;
  const id = Number(target.dataset.id);
  const {me, info, bots, chat, pages, routines, messages, users} = state;
  if (action.startsWith("confirm-")) return show(confirmDelete(action.slice(8), id));
  switch (action) {
    case "menu": return menu(!app.querySelector(".expanded"));
    case "refresh": return load();
    case "close": return dialog.close();
    case "profile": return show(profile(me, info, Boolean(installEvent)));
    case "install":
      if (installEvent) await installEvent.prompt();
      installEvent = null;
      return dialog.close();
    case "password": return show(passwordForm);
    case "show-password": {
      const input = target.previousElementSibling;
      const masked = input.type === "password";
      input.type = masked ? "text" : "password";
      target.innerHTML = icon(masked ? "hidden" : "eye");
      target.title = masked ? "隐藏密码" : "显示密码";
      target.setAttribute("aria-label", target.title);
      return;
    }
    case "logout":
      await api("logout", "POST", {});
      if (channel) channel.postMessage("logout");
      return signedOut("已退出登录");
    case "user": return show(userForm(byId(users, id)));
    case "template": return show(botForm(templates[id], info.models));
    case "bot": return show(botForm(byId(bots, id), info.models));
    case "chat":
      if (!needBot()) show(chatForm(bots, {}, bots.length === 1 ? [bots[0].id] : []));
      return;
    case "chat-with": {
      const result = await api("chats", "POST", {title: "与 " + byId(bots, id).name + " 的对话", bot_ids: [id]});
      if (me === state.me) navigate("chat/" + result.id);
      return;
    }
    case "edit-chat": return show(chatForm(bots, chat));
    case "mention": {
      const input = app.querySelector(".composer textarea");
      const at = input.selectionStart;
      const prefix = at && !/\s/.test(input.value[at - 1]) ? " " : "";
      input.setRangeText(prefix + "@" + byId(bots, id).name + " ", at, input.selectionEnd, "end");
      input.focus();
      return;
    }
    case "send": return target.form.requestSubmit();
    case "read": return read(target, byId(messages, id).content, notify);
    case "save-message": return show(pageForm({title: chat.title, content: byId(messages, id).content}));
    case "copy-message": return copyText(byId(messages, id).content);
    case "page": return show(pageForm(byId(pages, id)));
    case "share": return show(shareForm(byId(pages, id)));
    case "copy-link": return copyText(shareUrl(byId(pages, id)));
    case "toggle-share": {
      const page = await api("pages/" + id + "/share", "PUT", {shared: !byId(pages, id).share_id});
      if (me !== state.me) return;
      Object.assign(byId(pages, id), page);
      app.innerHTML = workspace(state);
      if (dialog.open) show(shareForm(page));
      return;
    }
    case "routine":
      if (!needBot()) show(routineForm(bots, byId(routines, id)));
      return;
    case "run":
    case "runs": {
      const base = "routines/" + id;
      if (action === "run") {
        target.textContent = "执行中…";
        await api(base + "/run", "POST", {});
      }
      const runs = await api(base + "/runs");
      if (me === state.me && target.isConnected && (action === "run" || !target.closest("dialog") || dialog.open)) {
        show(runHistory(byId(routines, id), runs));
      }
      return;
    }
  }
}

async function sendMessage(form, id, data) {
  const field = form.elements.content;
  if (!data.content.trim()) throw new Error("请输入消息内容。");
  const thread = app.querySelector(".messages");
  const pending = document.createElement("div");
  pending.innerHTML = html`
    <div class="message own"><div class="prose">${data.content}</div></div>
    <p class="waiting" role="status">助手正在回复…</p>`;
  thread.append(pending);
  thread.querySelector(".empty")?.setAttribute("hidden", "");
  scrollToLatest();
  field.readOnly = true;
  try {
    await api("chats/" + id + "/messages", "POST", data);
    if (!form.isConnected) return;
    await load();
    if (matchMedia("(pointer: fine)").matches) app.querySelector(".composer textarea")?.focus();
  } finally {
    pending.remove();
    thread.querySelector(".empty")?.removeAttribute("hidden");
    field.readOnly = false;
  }
}

async function submit(form) {
  const {form: type, id} = form.dataset;
  const fields = new FormData(form);
  const data = Object.fromEntries(fields);
  switch (type) {
    case "login":
      await api("login", "POST", data);
      if (channel) channel.postMessage("login");
      return load();
    case "password":
      await api("password", "POST", data);
      if (channel) channel.postMessage("logout");
      return signedOut("密码已修改，请重新登录。");
    case "send": return sendMessage(form, id, data);
    case "delete": {
      const key = form.dataset.type;
      await api(collections[key] + "/" + id, "DELETE");
      notify("已删除");
      return navigate(key === "chat" ? "bots" : collections[key]);
    }
    case "bot":
      data.model ||= "";
      break;
    case "chat":
      data.bot_ids = fields.getAll("bot_ids").map(Number);
      if (!data.bot_ids.length || data.bot_ids.length > 8) throw new Error("请选择 1 至 8 位助手。");
      break;
    case "routine":
      data.interval_minutes = Number(data.interval_minutes);
      data.bot_id = Number(data.bot_id);
      data.enabled = fields.has("enabled");
      break;
    case "user":
      if (id) {
        if (!data.password) delete data.password;
        data.enabled = fields.has("enabled");
      }
      break;
  }
  const path = collections[type] + (id ? "/" + id : "");
  const result = await api(path, id ? (type === "user" ? "PATCH" : "PUT") : "POST", data);
  if (!form.isConnected) return;
  notify(id ? "已保存" : "已创建");
  const routes = {chat: "chat/" + result.id, bot: "bots", page: "pages/" + result.id, routine: "routines", user: "admin"};
  navigate(routes[type]);
}

function report(error, container) {
  const box = container?.querySelector(".error");
  if (box && box.isConnected) box.textContent = error.message;
  else if (state.me) notify(error.message);
}

document.addEventListener("submit", async event => {
  event.preventDefault();
  const form = event.target;
  if (form.hasAttribute("aria-busy")) return;
  form.setAttribute("aria-busy", "true");
  form.querySelector(".error").textContent = "";
  try { await submit(form); }
  catch (error) { report(error, form); }
  finally { form.removeAttribute("aria-busy"); }
});

document.addEventListener("click", async event => {
  if (event.target.closest("aside a") && app.querySelector(".expanded")) menu(false);
  const target = event.target.closest("[data-action]");
  if (!target || target.hasAttribute("aria-busy")) return;
  if (target.closest("form[aria-busy]")) return;
  const original = target.innerHTML;
  target.setAttribute("aria-busy", "true");
  try { await handleClick(target); }
  catch (error) { report(error, target.closest("dialog")); }
  finally {
    target.removeAttribute("aria-busy");
    if (target.dataset.action === "run") target.innerHTML = original;
  }
});

document.addEventListener("keydown", event => {
  if (event.key === "Escape" && !dialog.open && app.querySelector(".expanded")) menu(false);
  if (event.key === "Enter" && !event.shiftKey && !event.isComposing && event.target.matches(".composer textarea") && matchMedia("(pointer: fine)").matches) {
    event.preventDefault();
    event.target.form.requestSubmit();
  }
});
document.addEventListener("input", event => {
  if (!event.target.matches('input[type="search"]')) return;
  const query = event.target.value.trim().toLowerCase();
  for (const link of app.querySelectorAll(".chat-list a")) link.hidden = !link.textContent.toLowerCase().includes(query);
});
dialog.addEventListener("cancel", event => {
  if (dialog.querySelector("form[aria-busy]")) event.preventDefault();
});
dialog.addEventListener("close", () => { if (!dialog.open) dialog.replaceChildren(); });
matchMedia("(min-width: 821px)").addEventListener("change", () => menu(false));
window.addEventListener("hashchange", load);
window.addEventListener("beforeinstallprompt", event => { installEvent = event; });
if (channel) channel.onmessage = () => location.reload();
if ("serviceWorker" in navigator) navigator.serviceWorker.register("/sw.js").catch(() => {});
load();
