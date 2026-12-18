import { html, icon, button, byId, when, errorBox } from "./ui.js";
import { botIcon } from "./shell.js";
import { modal } from "./forms.js";
import { markdown } from "./markdown.js";
import { listen, read, stopVoice } from "./voice.js";

const drafts = new Map();
const tr = (zh, en) => document.documentElement.lang === "en" ? en : zh;
const key = s => s.me.id + "/" + s.chat.id;
const paths = {
  mic: "M9 6a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0zM5 11v1a7 7 0 0 0 14 0v-1M12 19v3M9 22h6",
  wave: "M2 10v4M7 6v12M12 3v18M17 8v8M22 10v4",
  smile: "M22 12a10 10 0 1 1-20 0a10 10 0 1 1 20 0M8 14q4 5 8 0M9 9v1M15 9v1",
  quote: "M10 6l-6 5 6 5M5 11h9q6 0 6 7",
  down: "M5 12l7 7 7-7M12 4v15",
  attach: "M8 12l7-7a4 4 0 1 1 6 6L11 21a6 6 0 0 1-8-8L14 2M7 14a2 2 0 1 0 3 3l8-8"
};
function glyph(name, size = 18) {
  return paths[name] ? html`<svg width="${size}" height="${size}" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[name]}"/></svg>` : icon(name, size);
}

function tool(action, label, symbol, id = "", extra = "") {
  return html`<button type="button" class="ot-tool ${extra}" data-action="${action}" data-id="${id}" aria-label="${label}" title="${label}">${glyph(symbol)}</button>`;
}

export function clearDrafts() {
  drafts.clear();
  stopVoice();
}

function bubble(msg, s, index) {
  const own = msg.role === "user";
  const quote = index.get(msg.reply_to);
  const target = byId(s.bots, msg.forwarded_to);
  const speaker = !own && s.chat.bot_ids.length > 1 && s.bots.find(b => b.name === msg.author);
  return html`<div class="message ${own ? "own" : "reply"}" data-message-id="${msg.id}" id="message-${msg.id}">
      <div class="ot-bubble-wrap">
        ${!own && s.chat.bot_ids.length > 1 && html`<div class="ot-by">${speaker && botIcon(speaker, 18)} ${msg.author}</div>`}
        <div class="ot-bubble" title="${when(msg.created_at)}">
          ${quote && html`<button type="button" class="ot-quote" data-action="jump" data-id="${quote.id}">
            <b>${quote.author}</b> ${quote.content.slice(0, 180)}</button>`}
          ${!own && s.settings.markdown !== false ? html`<div class="ot-md">${markdown(msg.content)}</div>` : html`<div class="ot-text">${msg.content}</div>`}
        </div>
        ${msg.reaction && html`<button type="button" data-action="react" data-id="${msg.id}" data-emoji="" class="ot-react" title="${tr("移除表情", "Remove reaction")}">${msg.reaction}</button>`}
        <div class="ot-tools" role="group" aria-label="${tr("消息操作", "Message actions")}">
          ${tool("reactions", tr("表情", "React"), "smile", msg.id)}
          ${tool("quote", tr("回复", "Reply"), "quote", msg.id)}
          ${tool("message-menu", tr("更多", "More"), "more", msg.id)}
        </div>
      </div>
    </div>
    ${target && html`<button type="button" class="ot-receipt" data-action="chat-with" data-id="${target.id}">${tr("已发给", "Sent to")} ${botIcon(target, 16)} ${target.name}</button>`}`;
}

function timeline(s) {
  if (!s.messages.length) return html`<div class="ot-intro">
    <div>${s.chat.bot_ids.map(id => botIcon(byId(s.bots, id), 48))}</div>
    <h2>${s.chat.bot_ids.length > 1 ? s.chat.title : s.bot.name}</h2>
    <p>${s.chat.bot_ids.length > 1 ? tr("所有助手依次回复，输入 @ 指定一位助手。", "Everyone replies in order. Use @ to address an assistant.") : s.bot.instructions}</p>
    <small>${s.info.demo ? tr("演示模式 · 消息将原样回显", "Demo · messages will be echoed") : s.bot.model || s.settings.model || s.info.model}</small>
    ${button("edit-chat", tr("对话设置", "Conversation settings"), "edit", "outline")}
  </div>`;
  const lookup = new Map(s.messages.map(msg => [msg.id, msg]));
  const zone = s.settings.timezone;
  const local = new Intl.DateTimeFormat(s.settings.language || "zh-CN", {
    weekday: "long", hour: "numeric", minute: "2-digit", hour12: false,
    timeZone: zone && zone !== "auto" ? zone : undefined
  });
  return s.messages.map((msg, i) => {
    const showTime = i === 0 || msg.created_at - s.messages[i - 1].created_at > 300;
    const date = msg.created_at * 1000;
    return html`${showTime && html`<time datetime="${new Date(date).toISOString()}">${Date.now() - date < 6 * 86400000 ? local.format(date) : when(msg.created_at)}</time>`}
      ${bubble(msg, s, lookup)}`;
  });
}

export function conversation(s) {
  const draft = drafts.get(key(s));
  const group = s.chat.bot_ids.length > 1;
  const title = group ? s.chat.title : s.bot.name;
  const reply = byId(s.messages, draft?.reply);
  return html`<section class="conversation">
    <header class="ot-chat-head">
      ${tool("menu", tr("打开导航", "Navigation"), "menu", "", "mobile")}
      <button type="button" class="ot-title" data-action="inspector" title="${tr("查看详情", "Details")}">
        ${group ? icon("users", 20) : botIcon(s.bot, 24)}<span>${title}</span>
      </button>
    </header>
    <div class="thread"><div class="messages" role="log" aria-label="${tr("消息", "Messages")}">${timeline(s)}</div></div>
    <form class="composer" data-form="send" data-id="${s.chat.id}">
      ${tool("latest", tr("跳到最新消息", "Latest message"), "down", "", "ot-jump")}
      ${group && html`<div class="ot-members">${s.chat.bot_ids.map(id => button("mention", "@" + byId(s.bots, id).name, "", "subtle", id))}</div>`}
      <div class="ot-replying" ${reply ? "" : "hidden"} data-reply="${reply?.id}">
        <span>${reply && reply.author + " · " + reply.content.slice(0, 180)}</span>
        ${tool("cancel-quote", tr("取消回复", "Cancel reply"), "close")}
      </div>
      <div class="ot-compose">
        ${tool("compose-menu", tr("添加", "Add"), "plus", "", "ot-plus")}
        <input type="file" hidden accept="text/*,.md,.json,.csv,.toml,.yaml,.yml,.rs,.py,.js,.log" aria-label="${tr("添加文本文件", "Add text file")}">
        <textarea name="content" rows="1" required maxlength="12000" aria-label="${tr("消息内容", "Message")}" placeholder="${tr("给 " + title + " 发消息", "Message " + title)}">${draft?.value}</textarea>
        ${tool("dictate", tr("听写", "Dictate"), "mic", "", "ot-mic")}
        ${tool("voice", tr("语音对话", "Voice chat"), "wave", "", "ot-accent")}
        ${tool("send", tr("发送", "Send"), "send", "", "ot-accent")}
      </div>${errorBox}
    </form>
    <div class="ot-pop" popover="auto"></div>
  </section>`;
}

function saveDraft(s, form) {
  const value = form.elements.content.value;
  const reply = Number(form.querySelector(".ot-replying").dataset.reply);
  if (!value && !reply) drafts.delete(key(s));
  else drafts.set(key(s), {value, reply});
}

function insert(field, text) {
  if (text.length + field.value.length - (field.selectionEnd - field.selectionStart) > field.maxLength) {
    throw new Error(tr("消息最多 12000 个字符。", "Messages are limited to 12,000 characters."));
  }
  field.setRangeText(text, field.selectionStart, field.selectionEnd, "end");
  field.dispatchEvent(new Event("input", {bubbles: true}));
  field.focus();
}

async function attach(file, input) {
  if (file.size > 48000) throw new Error(tr("文件过大，请粘贴所需片段。", "File too large. Paste an excerpt."));
  const content = new TextDecoder("utf-8", {fatal: true}).decode(await file.arrayBuffer());
  if (!content.trim() || content.includes("\0")) throw new Error(tr("请选择 UTF-8 文本。", "Choose a UTF-8 text file."));
  if (input.isConnected && !input.readOnly) insert(input, "\n[" + file.name + "]\n" + content + "\n");
}

export function mount(ctx) {
  const form = document.querySelector("#app .composer");
  if (!form) return;
  const field = form.elements.content;
  const thread = document.querySelector("#app .thread");
  const jump = form.querySelector(".ot-jump");
  const updateJump = () => { jump.hidden = thread.scrollHeight - thread.scrollTop - thread.clientHeight < 80; };
  const resize = () => {
    field.style.height = "auto";
    field.style.height = field.scrollHeight + "px";
    form.querySelector('[data-action="send"]').hidden = !field.value.trim();
    form.querySelector('[data-action="voice"]').hidden = Boolean(field.value.trim());
    updateJump();
  };
  const prefs = ctx.state.settings;
  field.addEventListener("input", () => {
    resize();
    saveDraft(ctx.state, form);
    form.querySelector(".error").textContent = "";
  });
  field.addEventListener("keydown", event => {
    if (event.key !== "Enter" || event.isComposing || event.shiftKey || event.keyCode === 229) return;
    if (event.ctrlKey || event.metaKey || (prefs.enter_send !== false && matchMedia("(pointer: fine)").matches)) {
      event.preventDefault();
      if (!field.readOnly) form.requestSubmit();
    }
  });
  const picker = form.querySelector('[type=file]');
  picker.addEventListener("change", async () => {
    const file = picker.files[0];
    picker.value = "";
    if (file) try { await attach(file, field); }
    catch (error) { ctx.notify(error.message); }
  });
  thread.addEventListener("scroll", updateJump, {passive: true});
  const observer = new ResizeObserver(updateJump);
  observer.observe(thread);
  resize();
  thread.scrollTop = thread.scrollHeight;
  updateJump();
  return () => { observer.disconnect(); stopVoice(); };
}

function popup(target, items) {
  const pop = document.querySelector(".conversation .ot-pop");
  pop.innerHTML = items;
  pop.showPopover();
  const anchor = target.getBoundingClientRect();
  const margin = 8;
  const clamp = (value, max) => Math.max(margin, Math.min(value, max - margin));
  pop.style.left = clamp(anchor.left, innerWidth - pop.offsetWidth) + "px";
  pop.style.top = clamp(anchor.top > pop.offsetHeight + margin ? anchor.top - pop.offsetHeight - 4 : anchor.bottom + 4, innerHeight - pop.offsetHeight) + "px";
  pop.querySelector("button")?.focus({preventScroll:true});
}

function menuItem(action, title, glyphName, id) {
  return html`<button type="button" data-action="${action}" data-id="${id}">${glyph(glyphName, 17)} ${title}</button>`;
}

export async function click(ctx, action, id, target) {
  const s = ctx.state;
  if (s.tab !== "chat") return false;
  const form = document.querySelector("#app .composer");
  if (!form) return false;
  const field = form.elements.content;
  const widget = form.querySelector(".ot-replying");
  const thread = document.querySelector("#app .thread");
  const msg = byId(s.messages, id);
  const pop = target.closest?.(".ot-pop");
  if (pop?.matches(":popover-open")) pop.hidePopover();
  switch (action) {
    case "jump": {
      const original = document.getElementById("message-" + id);
      original?.scrollIntoView({block:"center"});
      original?.animate([{opacity:.4}, {opacity:1}], {duration:500});
      break;
    }
    case "latest": thread.scrollTop = thread.scrollHeight; break;
    case "compose-menu":
      popup(target, html`
        ${menuItem("attach", tr("插入文本文件", "Insert text file"), "attach")}
        ${menuItem("computer", tr("助手文件", "Assistant files"), "page")}
        ${menuItem("apps", tr("连接应用", "Connect apps"), "share")}
        ${menuItem("edit-chat", tr("对话设置", "Conversation settings"), "edit")}`);
      break;
    case "attach": form.querySelector('[type=file]').click(); break;
    case "message-menu":
      popup(target, html`
        ${menuItem("copy-message", tr("复制", "Copy"), "copy", id)}
        ${menuItem("read", tr("朗读 / 停止", "Read / stop"), "speaker", id)}
        ${menuItem("save-message", tr("保存为页面", "Save as page"), "page", id)}
        ${menuItem("forward", tr("发给助手", "Forward to assistant"), "arrow", id)}
        ${menuItem("connected-send", tr("发送至应用", "Share with app"), "share", id)}
        <small>${when(msg.created_at)}</small>`);
      break;
    case "connected-send": await ctx.integrations("apps", msg.content); break;
    case "copy-code": await ctx.copyText(target.closest(".ot-code").querySelector("code").textContent); break;
    case "quote":
    case "cancel-quote": {
      const selected = action === "quote" ? msg : null;
      widget.dataset.reply = selected?.id || "";
      widget.hidden = !selected;
      widget.querySelector("span").textContent = selected ? selected.author + " · " + selected.content.slice(0,180) : "";
      saveDraft(s,form);
      field.focus();
      break;
    }
    case "reactions":
      popup(target, html`<div class="ot-emojis">${["👍", "❤️", "😂", "👏", "🤔", "👎"].map(emoji =>
        html`<button type="button" data-action="react" data-id="${id}" data-emoji="${msg.reaction === emoji ? "" : emoji}" aria-pressed="${String(msg.reaction === emoji)}">${emoji}</button>`)}</div>`);
      break;
    case "react": {
      const reaction = target.dataset.emoji;
      await ctx.api("messages/" + id + "/reaction", "PUT", {reaction});
      if (!form.isConnected) break;
      msg.reaction = reaction;
      const original = document.getElementById("message-" + id);
      const updated = document.createElement("template");
      updated.innerHTML = bubble(msg, s, new Map(s.messages.map(m => [m.id, m])));
      original.replaceWith(updated.content.firstElementChild);
      break;
    }
    case "forward": {
      const options = s.bots.filter(b => s.chat.bot_ids.length > 1 || b.id !== s.bot.id);
      ctx.show(modal(tr("发给助手", "Forward to assistant"), html`
        <p class="ot-excerpt">${msg.content.slice(0, 220)}</p>
        <small>${tr("将整条消息发到该助手的单独对话，助手会生成回复。", "Send this message in a direct chat and request a reply.")}</small>
        <div class="ot-destinations">${options.length ? options.map(b => html`<button data-action="forward-bot" data-id="${id}" data-bot="${b.id}" type="button">${botIcon(b, 28)} ${b.name}</button>`)
          : button("bot", tr("创建助手", "Create assistant"), "plus", "outline")}</div>${errorBox}`));
      break;
    }
    case "forward-bot": {
      const list = target.closest(".ot-destinations");
      if (list.inert) break;
      list.inert = true;
      try {
        await ctx.api("messages/" + id + "/forward", "POST", {bot_id:Number(target.dataset.bot)});
        if (form.isConnected && target.isConnected) await ctx.load();
      } finally { list.inert = false; }
      break;
    }
    case "read": {
      const current = document.querySelector(".message [aria-pressed=true][data-action=message-menu]");
      const more = document.querySelector("#message-" + id + " [data-action=message-menu]");
      if (current === more) stopVoice();
      else read(msg.content, ctx, more);
      break;
    }
    case "dictate":
    case "voice":
      listen(ctx, target, field, action === "voice", () => {
        form.dataset.speak = "yes";
        form.requestSubmit();
      });
      break;
    case "mention": {
      const prefix = field.selectionStart && !/\s/.test(field.value[field.selectionStart - 1]) ? " " : "";
      insert(field, prefix + "@" + byId(s.bots, id).name + " ");
      break;
    }
    case "send": form.requestSubmit(); break;
    default: return false;
  }
  return true;
}

export async function sendMessage(ctx, form) {
  const s = ctx.state;
  const input = form.elements.content;
  const content = input.value.trim();
  if (input.readOnly) return;
  if (!content) throw new Error(tr("请输入消息内容。", "Enter your message."));
  const reply_to = Number(form.querySelector(".ot-replying").dataset.reply) || null;
  const aloud = form.dataset.speak === "yes" || s.settings.auto_read;
  delete form.dataset.speak;
  stopVoice();
  input.readOnly = true;
  const pending = document.createElement("div");
  pending.innerHTML = html`<div class="message own"><div class="ot-bubble-wrap"><div class="ot-bubble ot-text">${content}</div></div></div>
    <div role="status" class="ot-wait">${tr("正在回复", "Thinking")}<i></i><i></i><i></i></div>`;
  const thread = document.querySelector("#app .thread");
  const intro = thread.querySelector(".ot-intro");
  if (intro) intro.hidden = true;
  thread.querySelector(".messages").append(pending);
  thread.scrollTop = thread.scrollHeight;
  try {
    const turn = await ctx.api("chats/" + s.chat.id + "/messages", "POST", {content, reply_to});
    if (drafts.get(key(s))?.value === input.value) drafts.delete(key(s));
    if (!form.isConnected) return;
    await ctx.load();
    const fresh = document.querySelector("#app .composer");
    if (fresh?.dataset.id !== String(s.chat.id)) return;
    if (matchMedia("(pointer: fine)").matches) fresh.elements.content.focus({preventScroll:true});
    if (aloud) read(turn.filter(m => m.role === "assistant").map(m => m.content).join("\n"), ctx);
  } finally {
    pending.remove();
    if (intro) intro.hidden = false;
    input.readOnly = false;
  }
}
