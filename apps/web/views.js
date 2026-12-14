import { html, icon, button, avatar, byId, brand, role, ok, muted, when, errorBox } from "./ui.js";
import { modal, templates } from "./forms.js";

const sections = {
  bots: ["我的助手", "bot"],
  routines: ["定时任务", "clock"],
  pages: ["页面", "page"],
  admin: ["用户管理", "users"]
};

function navItem(href, symbol, title, active) {
  return html`<a href="#${href}" ${active ? html`aria-current="page"` : ""}>${icon(symbol)} <span>${title}</span></a>`;
}

function sidebar({me, chats, tab, chat}) {
  return html`
    <button class="scrim" type="button" data-action="menu" aria-label="关闭导航"></button>
    <aside>
      <div class="row">${brand}${button("menu", "收起导航", "close", "icon mobile")}</div>
      ${button("chat", "新建对话", "plus", "primary")}
      <nav aria-label="工作区">
        ${["bots", "routines", "pages"].map(key => navItem(key, sections[key][1], sections[key][0], tab === key))}
      </nav>
      <div class="recent">
        <h3>最近对话</h3>
        ${chats.length > 0 && html`
          <div class="control">${icon("search", 16)}<input type="search" placeholder="搜索对话" aria-label="搜索对话"></div>`}
      </div>
      <nav class="chat-list" aria-label="最近对话">
        ${chats.map(c => navItem("chat/" + c.id, c.bot_ids.length > 1 ? "users" : "chat", c.title, chat?.id === c.id))}
        <small>${chats.length ? "没有匹配的对话" : "暂无对话"}</small>
      </nav>
      <nav class="account" aria-label="账号">
        ${me.role === "superadmin" && navItem("admin", "users", "用户管理", tab === "admin")}
        <button class="profile" type="button" data-action="profile" aria-label="账号设置">
          ${avatar(me.username)}<span><strong>${me.username}</strong><small>${role(me)}</small></span>${icon("more")}
        </button>
      </nav>
    </aside>`;
}

function empty(symbol, title, hint, action, label) {
  return html`
    <div class="empty">
      <span class="tile">${icon(symbol, 28)}</span>
      <h2>${title}</h2><p>${hint}</p>
      ${button(action, label, "plus", "primary")}
    </div>`;
}

function welcome() {
  return html`
    <section class="welcome">
      <img src="/icon.svg" alt="" width="72" height="72">
      <h1>创建你的第一位助手</h1>
      <p>选择一个起点，为助手设定角色和记忆。你随时可以修改这些设置。</p>
      <div class="grid">${templates.map((item, i) => html`
        <button type="button" class="template card" data-action="template" data-id="${i}">
          <span class="tile tone-${i}">${icon(item.icon, 22)}</span>
          <strong>${item.name} ${icon("arrow", 16)}</strong><span>${item.hint}</span>
        </button>`)}</div>
      ${button("bot", "自定义助手", "plus", "primary")}
    </section>`;
}

function botList({bots}) {
  if (!bots.length) return welcome();
  return html`
    <p class="intro">为不同工作设置专属助手。开始单独对话，或在新建对话时邀请多位助手。</p>
    <div class="grid">${bots.map(b => html`
      <article class="card">
        <div class="row">${avatar(b.name, b.id)}<h3>${b.name}</h3></div>
        <p class="summary">${b.instructions}</p>
        <footer>${button("bot", "编辑", "edit", "subtle", b.id)}${button("chat-with", "开始对话", "chat", "secondary", b.id)}</footer>
      </article>`)}</div>`;
}

function routineList({routines, bots}) {
  if (!routines.length) return empty("clock", "还没有定时任务", "选择一位助手，让它按设定的时间间隔自动工作。", "routine", "新建任务");
  return html`
    <div class="stack">${routines.map(item => html`
      <article class="card job">
        <div class="row"><h3>${item.name}</h3>${item.enabled ? ok("已启用") : muted("已暂停")}</div>
        <p class="summary">${item.prompt}</p>
        <div class="details">${byId(bots, item.bot_id)?.name} · 每 ${item.interval_minutes} 分钟
          ${item.enabled && html`<span>下次执行 ${when(item.next_run)}</span>`}</div>
        <footer>
          ${button("routine", "编辑", "edit", "subtle push", item.id)}
          ${button("runs", "执行记录", "history", "subtle", item.id)}
          ${button("run", "立即执行", "play", "secondary", item.id)}
        </footer>
      </article>`)}</div>`;
}

export function runHistory(item, runs) {
  const status = {success: "成功", error: "失败", running: "执行中"};
  return modal("执行记录", html`
    <div class="row"><h3>${item.name}</h3>${button("runs", "刷新", "refresh", "icon", item.id)}</div>
    ${runs.length ? runs.map(run => html`
      <details class="run" ${run === runs[0] ? "open" : ""}>
        <summary>${when(run.created_at)} ${run.status === "success" ? ok("成功") : muted(status[run.status])}</summary>
        <div class="prose">${run.output}</div>
      </details>`) : html`<p>暂无执行记录。</p>`}${errorBox}`);
}

function pageList({pages, page}) {
  if (!pages.length) return empty("page", "创建你的第一个页面", "可以直接撰写，也可以把助手的回复保存为页面并分享链接。", "page", "新建页面");
  if (page) return html`
    <div class="reader">
      <div class="row">
        <a class="push subtle" href="#pages">‹ 所有页面</a>
        ${button("page", "编辑", "edit", "subtle", page.id)}
        ${button("share", page.share_id ? "分享中" : "分享", "share", "secondary", page.id)}
      </div>
      ${article(page)}
    </div>`;
  return html`
    <div class="grid">${pages.map(item => html`
      <article class="card">
        <a class="preview" href="#pages/${item.id}">
          <div class="row">${icon("page", 20)}<h3>${item.title}</h3></div>
          <p class="summary">${item.content}</p>
          <small>${when(item.updated_at)} 更新</small>
        </a>
        <footer>
          ${button("page", "编辑", "edit", "subtle", item.id)}
          ${button("share", item.share_id ? "分享中" : "分享", "share", "secondary", item.id)}
        </footer>
      </article>`)}</div>`;
}

function article(page) {
  return html`
    <article class="article">
      <h1>${page.title}</h1>
      <small>${when(page.updated_at)} 更新</small>
      <div class="prose">${page.content}</div>
    </article>`;
}
export function shared(page) {
  return html`<main class="public reader"><a href="/">${brand}</a>${article(page)}</main>`;
}

function admin({users, audit, me}) {
  return html`
    <div class="stack">
      <section><h2>账号（${users.length}）</h2>
        <div class="table">${users.map(u => html`
          <div class="row">
            ${avatar(u.username, u.id)}
            <div class="push"><h3>${u.username}</h3><small>${role(u)}</small></div>
            ${u.enabled ? ok("正常") : muted("停用")}
            ${u.id === me.id ? button("profile", "本人", "", "subtle") : button("user", "管理", "", "outline", u.id)}
          </div>`)}</div>
      </section>
      <section><h2>审计日志</h2>
        <div class="table audit">${audit.length ? audit.map(entry => html`
          <div class="row">
            <span>${when(entry.created_at)}</span>
            <strong>${entry.actor}</strong>
            <span>${entry.action}</span>
            <span>${entry.target}</span>
          </div>`) : html`<p>暂无日志。</p>`}</div>
      </section>
    </div>`;
}

export function bubble(msg, bots) {
  const isBot = msg.role === "assistant";
  const bot = isBot && bots.find(b => b.name === msg.author);
  return html`
    <div class="message ${isBot ? "reply" : "own"}">
      ${isBot && avatar(msg.author, bot?.id)}
      <div class="body">
        ${isBot && html`<strong>${msg.author}</strong>`}
        <div class="prose">${msg.content}</div>
        <div class="row">
          <small>${when(msg.created_at)}</small>
          ${button("copy-message", "复制", "copy", "icon", msg.id)}
          ${isBot && button("read", "本机朗读", "speaker", "icon", msg.id)}
          ${isBot && button("save-message", "保存为页面", "page", "icon", msg.id)}
        </div>
      </div>
    </div>`;
}

function conversation({chat, bots, messages, info}) {
  const members = chat.bot_ids.map(id => byId(bots, id)).filter(Boolean);
  const group = members.length > 1;
  const models = [...new Set(members.map(bot => bot.model || info.model))].join(" · ");
  return html`
    <section class="conversation">
      <div class="thread">
        <div class="messages" role="log" aria-label="消息">
          ${messages.length ? messages.map(msg => bubble(msg, bots)) : html`
            <div class="empty">
              <div class="row">${members.map(b => avatar(b.name, b.id))}</div>
              <h2>${group ? "开始群聊" : "与 " + members[0]?.name + " 对话"}</h2>
              <p>${group ? "默认由所有助手依次回复，点击下方名称可指定助手。" : members[0]?.instructions}</p>
            </div>`}
        </div>
      </div>
      <form data-form="send" data-id="${chat.id}" class="composer">
        ${group && html`<div class="members">${members.map(b => button("mention", "@" + b.name, "", "secondary", b.id))}</div>`}
        <div class="compose">
          <textarea aria-label="消息内容" name="content" required maxlength="12000" rows="2" placeholder="${group ? "输入消息，或 @ 指定助手…" : "输入消息…"}"></textarea>
          ${button("send", "发送", "send", "primary icon")}
        </div>
        <div class="row">
          <small class="push">${info.demo ? "演示模式 · 未连接模型" : models}</small>
          <small class="desktop">Enter 发送，Shift + Enter 换行</small>
        </div>${errorBox}
      </form>
    </section>`;
}

export function workspace(state) {
  const {tab, chat, page, bots, pages, routines} = state;
  const title = chat?.title || page?.title || sections[tab][0];
  const tools = {
    bots: bots.length > 0 && button("bot", "创建助手", "plus", "primary"),
    pages: !page && pages?.length > 0 && button("page", "新建页面", "plus", "primary"),
    routines: routines?.length > 0 && button("routine", "新建任务", "plus", "primary"),
    admin: button("user", "创建用户", "plus", "primary"),
    chat: button("edit-chat", "对话设置", "more", "icon")
  };
  const render = {bots: botList, routines: routineList, pages: pageList, admin, chat: conversation}[tab];
  document.title = title + " · OpenOtter";
  return html`
    <div class="workspace">
      ${sidebar(state)}
      <main>
        <header class="bar">
          ${button("menu", "打开导航", "menu", "icon mobile")}
          <h1>${title}</h1>
          ${button("refresh", "刷新", "refresh", "icon")}
          ${tools[tab]}
        </header>
        ${chat ? render(state) : html`<div class="scroll"><div class="content">${render(state)}</div></div>`}
      </main>
    </div>`;
}
