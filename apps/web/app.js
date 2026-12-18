import { html, icon, byId, button, shareUrl, setTimezone } from "./ui.js";
import * as shell from "./shell.js";
import * as chatUI from "./chat.js";
import { openSettings, applyPreferences } from "./settings.js";
import { openIntegrations } from "./integrations.js";
import { computer } from "./computer.js";
import { createTeam } from "./team.js";
import { workspace, shared, runHistory } from "./views.js";
import {
  login, modal, botForm, chatForm, routineForm, pageForm, shareForm,
  userForm, passwordForm, spaceForm, templates, confirmDelete
} from "./forms.js";

const app = document.querySelector("#app");
const dialog = document.querySelector("#dialog");
const toast = document.querySelector("#toast");
const publicView = location.pathname.startsWith("/share/");
const channel = !publicView && "BroadcastChannel" in window && new BroadcastChannel("openotter-session");
const collections = {space: "spaces", bot: "bots", chat: "chats", routine: "routines", page: "pages", user: "admin/users"};
let state = {};
let revision = 0;
let noticeTimer;
let installEvent;
let cleanup = () => {};
let runResults = [];
let loading = false;
let seenAt = 0;
let lastSnapshot = "";

function notify(message) {
  clearTimeout(noticeTimer);
  const parent = document.querySelector("dialog[open]");
  if (parent) parent.append(toast);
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
  document.querySelector("#preferences")?.close();
  cleanup();
  chatUI.clearDrafts();
  runResults = [];
  loading = false;
  seenAt = 0;
  lastSnapshot = "";
  if (state.me) history.replaceState(null, "", "/");
  state = {};
  setTimezone("auto");
  document.documentElement.lang = "zh-CN";
  delete document.documentElement.dataset.theme;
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

function context() {
  return {
    state, api, load, show, dialog, navigate, notify, copyText, install, handleClick,
    settings, integrations, refreshSettings, computer: () => computer(context())
  };
}

function settings(tab = "general") {
  dialog.close();
  return openSettings(context(), tab);
}

function integrations(tab = "apps", text = "") {
  return openIntegrations(context(), tab, text);
}

async function install() {
  if (installEvent) {
    const event = installEvent;
    installEvent = null;
    dialog.close();
    await event.prompt();
  } else {
    show(modal("安装 OpenOtter", html`
      <p>使用浏览器菜单中的“安装应用”或“添加到主屏幕”，即可独立打开工作区。</p>
      <p>桌面客户端支持连接自托管服务。可从发布页下载可用版本或按说明编译。</p>
      <a class="outline" href="https://github.com/wolfmarine2/OpenOtter/releases" target="_blank" rel="noopener">查看发布版本</a>`));
  }
}

function applySpaces({bots, spaces}) {
  const counts = new Map();
  for (const bot of [...bots].sort((a,b) => a.id-b.id)) {
    const space = spaces.find(s => s.bot_ids?.includes(bot.id));
    bot.space_id = space?.id ?? null;
    bot.space_color = space?.color || "orange";
    bot.space_index = counts.get(bot.space_id) || 0;
    counts.set(bot.space_id, bot.space_index + 1);
  }
}

function render() {
  cleanup();
  applyPreferences(state.settings);
  setTimezone(state.settings.timezone);
  applySpaces(state);
  app.innerHTML = workspace(state);
  const ctx = context();
  const mounts = [shell.mount(ctx), state.chat && chatUI.mount(ctx)];
  cleanup = () => mounts.forEach(fn => { if (typeof fn === "function") fn(); });
}

function refreshSettings() {
  if (!state.me) return;
  const thread = app.querySelector(".thread");
  const top = thread?.scrollTop;
  render();
  if (top != null && app.querySelector(".thread")) app.querySelector(".thread").scrollTop = top;
}

function activity(next, data) {
  const notices = [];
  for (const chat of next.chats) {
    if (chat.last_id) notices.push({id:"chat-"+chat.last_id, title:chat.title, body:chat.preview,
      created_at:chat.updated_at, href:"chat/"+chat.id, unread:chat.unread});
  }
  for (const run of data.activity) {
    if (run.status === "running") continue;
    notices.push({id:"run-"+run.id, title:byId(next.routines,run.routine_id)?.name || "例行任务",
      body:run.output, created_at:run.created_at, href:"routines/"+run.routine_id, unread:run.created_at>seenAt});
  }
  for (const todo of data.todos.filter(t=>!t.done)) {
    const chat = next.chats.find(c=>c.bot_ids.includes(todo.bot_id));
    notices.push({id:"todo-"+todo.id, title:todo.title, body:todo.details, created_at:todo.created_at,
      href:chat ? "chat/"+chat.id+"/"+todo.bot_id : "assistant/"+todo.bot_id, unread:todo.created_at>seenAt});
  }
  return notices.sort((a,b)=>b.created_at-a.created_at).slice(0,80);
}

async function load() {
  const version = ++revision;
  loading = true;
  dialog.close();
  document.querySelector("#preferences")?.close();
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
    const [bots, chats, info, data, prefs, routines] = await Promise.all(
      ["bots", "chats", "info", "workspace", "settings", "routines"].map(key => api(key)));
    if (version !== revision) return;
    for (const chat of chats) Object.assign(chat, byId(data.summaries, chat.id));
    const [path, query] = location.hash.slice(1).split("?");
    const [section, id, participant] = path.split("/");
    const next = {me, bots, chats, info, tab:"bots", settings:prefs, routines,
      installable:Boolean(installEvent), spaces:data.spaces, todos:data.todos,
      computer:{name:"OpenOtter",platform:"SQLite",tools:["files","terminal"],enabled:true}};
    const overlay = ["settings","apps","computer"].includes(section);
    if (!section || section === "chat" || overlay) {
      const chat = section === "chat" ? byId(chats,Number(id)) : chats[0];
      if (chat) {
        next.chat = chat;
        next.tab = "chat";
        next.bot = byId(bots, chat.bot_ids.includes(+participant) ? +participant : chat.bot_ids[0]);
        next.messages = await api("chats/" + chat.id + "/messages");
        const latest = next.messages.at(-1);
        if (latest && version === revision && (chat.unread || latest.id !== chat.last_id)) {
          await api("chats/"+chat.id+"/read","POST",{last_id:latest.id});
          Object.assign(chat,{unread:false,last_id:latest.id,preview:latest.content.slice(0,180)});
          const summary = byId(data.summaries,chat.id);
          if (summary) { summary.unread = false; summary.last_id = latest.id; }
        }
      }
    } else if (section === "pages") {
      next.tab = section;
      next.pages = await api("pages");
      next.page = byId(next.pages, Number(id));
    } else if (section === "routines") {
      next.tab = section;
    } else if (section === "admin" && me.role === "superadmin") {
      next.tab = section;
      [next.users, next.audit] = await Promise.all([api("admin/users"), api("admin/audit")]);
    }
    if (version !== revision) return;
    if (me.id !== state.me?.id) {
      try { seenAt = Number(localStorage.getItem("otter.seen."+me.id)) || 0; } catch {}
    }
    next.notifications = activity(next, data);
    state = next;
    lastSnapshot = JSON.stringify(data);
    render();
    const anchor = Number(new URLSearchParams(query).get("message"));
    if (anchor) requestAnimationFrame(() => {
      const item = document.getElementById("message-"+anchor);
      item?.scrollIntoView({block:"center"});
      item?.animate([{opacity:.4},{opacity:1}],{duration:850});
    });
    if (overlay || section === "assistant" || (section === "routines" && id)) {
      history.replaceState(null, "", "/#" + (next.chat ? "chat/"+next.chat.id : next.tab));
      if (section === "settings") await settings(id || "general");
      if (section === "apps") await integrations();
      if (section === "computer" && byId(bots,+id)) await computer(context(), byId(bots,+id));
      if (section === "assistant" && byId(bots,+id)) await handleClick({dataset:{action:"chat-with",id}});
      if (section === "routines" && byId(routines,+id)) await showRuns(+id);
    }
  } catch (error) {
    if (version !== revision) return;
    app.innerHTML = html`<main class="loading"><h1>OpenOtter</h1><p>${error.message}</p>
      <div class="row"><a class="outline" href="/">返回首页</a>${button("refresh", "重试", "refresh", "primary")}</div></main>`;
    console.error(error);
  } finally {
    if (version === revision) loading = false;
  }
}

async function showRuns(id) {
  const current = state;
  const runs = await api("routines/" + id + "/runs");
  if (current !== state) return;
  runResults = runs;
  show(runHistory(byId(state.routines,id), runs));
}

// Poll only when requested. Do not interrupt typing, recording or reading older messages.
setInterval(async () => {
  const snapshot = state;
  if (loading || !state.me || !(state.settings.experimental || state.settings.notifications)) return;
  try {
    const data = await api("workspace");
    if (state !== snapshot || loading || JSON.stringify(data) === lastSnapshot) return;
    const chats = state.chats.map(c => ({...c, ...byId(data.summaries,c.id)}));
    const notices = activity({...state,chats},data);
    const fresh = notices.find(n=>n.unread && !state.notifications.some(old=>old.id===n.id));
    if (fresh && state.settings.notifications && window.Notification?.permission==="granted") {
      new Notification("OpenOtter", {body:fresh.title, tag:fresh.id});
    }
    state.notifications = notices;
    const thread = app.querySelector(".thread");
    if (!state.settings.experimental || document.hidden || document.querySelector('dialog[open], [aria-busy], [aria-pressed=true]') ||
        app.querySelector(".composer textarea")?.value || app.contains(document.activeElement) ||
        (thread && thread.scrollHeight - thread.scrollTop - thread.clientHeight > 70)) return;
    await load();
  } catch { /* Retry on the next interval, without replacing the current view. */ }
}, 10000);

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

async function handleClick(target) {
  const {action} = target.dataset;
  const id = Number(target.dataset.id);
  const {me, info, bots, chat, pages, routines, messages, users} = state;
  if (state.me) {
    if (action === "shell-bell") {
      seenAt = Math.floor(Date.now()/1000);
      try { localStorage.setItem("otter.seen."+me.id, String(seenAt)); } catch {}
      state.notifications.forEach(n=>{if (!n.id.startsWith("chat-")) n.unread = false;});
      if (!state.notifications.some(n=>n.unread)) app.querySelector(".has-news")?.classList.remove("has-news");
    }
    const ctx = context();
    if (await shell.click(ctx,action,id,target) || await chatUI.click(ctx,action,id,target)) return;
  }
  if (action.startsWith("confirm-")) return show(confirmDelete(action.slice(8), id));
  switch (action) {
    case "refresh": return load();
    case "close": return dialog.close();
    case "profile":
    case "settings": return settings(target.dataset.tab);
    case "apps": return integrations();
    case "install": return install();
    case "bots":
    case "admin":
    case "pages":
    case "routines": return navigate(action);
    case "team":
      if (bots.length && !confirm("添加三个空间和最多 13 位示例助手？已有的同名助手会保留。")) return;
      try { await createTeam(context()); }
      catch (e) { await load(); throw e; }
      return;
    case "space": return show(spaceForm(byId(state.spaces,id)));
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
    case "template": return show(botForm(templates[id], info.models, state.spaces));
    case "bot": return show(botForm(byId(bots, id), info.models, state.spaces));
    case "chat":
      if (!needBot()) show(chatForm(bots, {}, bots.length === 1 ? [bots[0].id] : []));
      return;
    case "chat-with": {
      const result = state.chats.find(c=>c.bot_ids.length===1 && c.bot_ids[0]===id) || await api("chats", "POST", {title: "与 " + byId(bots, id).name + " 的对话", bot_ids: [id]});
      if (me === state.me) navigate("chat/" + result.id);
      return;
    }
    case "edit-chat": return show(chatForm(bots, chat));
    case "save-run": {
      const run = byId(runResults,id);
      return show(pageForm({title:byId(routines,run.routine_id).name,content:run.output}));
    }
    case "save-message": return show(pageForm({title: chat.title, content: byId(messages, id).content}));
    case "copy-message": return copyText(byId(messages, id).content);
    case "page": return show(pageForm(byId(pages, id)));
    case "share": return show(shareForm(byId(pages, id)));
    case "copy-link": return copyText(shareUrl(byId(pages, id)));
    case "toggle-share": {
      const page = await api("pages/" + id + "/share", "PUT", {shared: !byId(pages, id).share_id});
      if (me !== state.me) return;
      Object.assign(byId(pages, id), page);
      render();
      if (dialog.open) show(shareForm(page));
      return;
    }
    case "routine":
      if (!needBot()) show(routineForm(bots, byId(routines, id) || {bot_id:state.bot?.id}));
      return;
    case "run":
    case "runs": {
      const base = "routines/" + id;
      if (action === "run") {
        target.textContent = "执行中…";
        await api(base + "/run", "POST", {});
      }
      if (me === state.me && target.isConnected) await showRuns(id);
      return;
    }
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
    case "send": return chatUI.sendMessage(context(), form);
    case "delete": {
      const key = form.dataset.type;
      await api(collections[key] + "/" + id, "DELETE");
      notify("已删除");
      if (key === "space") return load();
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
  const assignment = data.space_id ? Number(data.space_id) : null;
  delete data.space_id;
  if (type === "bot") data.memory ||= "";
  const result = await api(path, id ? (type === "user" ? "PATCH" : "PUT") : "POST", data);
  if (!form.isConnected) return;
  if (type === "bot" && (byId(state.bots,Number(id))?.space_id ?? null) !== assignment) {
    await api("bots/"+result.id+"/space","PUT",{space_id:assignment});
  }
  notify(id ? "已保存" : "已创建");
  if (type === "space" || (state.chat && (type === "routine" || type === "bot" && id))) return load();
  const routes = {chat: "chat/" + result.id, bot: "bots", page: "pages/" + result.id, routine: "routines", user: "admin"};
  navigate(routes[type]);
}

function report(error, container) {
  const box = container?.querySelector(".error");
  if (box && box.isConnected) box.textContent = error.message;
  else if (state.me) notify(error.message);
}

document.addEventListener("submit", async event => {
  const form = event.target;
  if (!collections[form.dataset.form] && !["send","login","password","delete"].includes(form.dataset.form)) return;
  event.preventDefault();
  if (form.hasAttribute("aria-busy")) return;
  form.setAttribute("aria-busy", "true");
  const error = form.querySelector(".error");
  if (error) error.textContent = "";
  try { await submit(form); }
  catch (error) { report(error, form); }
  finally { form.removeAttribute("aria-busy"); }
});

document.addEventListener("click", async event => {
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

dialog.addEventListener("cancel", event => {
  if (dialog.querySelector("form[aria-busy]")) event.preventDefault();
});
dialog.addEventListener("close", () => { if (!dialog.open) dialog.replaceChildren(); });
window.addEventListener("hashchange", load);
window.addEventListener("beforeinstallprompt", event => { event.preventDefault(); installEvent = event; });
if (channel) channel.onmessage = () => location.reload();
if ("serviceWorker" in navigator) navigator.serviceWorker.register("/sw.js").catch(() => {});
load();
