import { html, icon, button, avatar, byId, brand, role, ok, muted, when, errorBox } from "./ui.js";
import { shell, botIcon } from "./shell.js";
import { conversation } from "./chat.js";
import { modal, templates } from "./forms.js";

const sections = {
  bots: ["我的助手", "bot"],
  routines: ["定时任务", "clock"],
  pages: ["页面", "page"],
  admin: ["用户管理", "users"]
};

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
      <div class="row starter">
        ${button("team", "创建示例团队", "users", "primary")}
        ${button("bot", "自定义助手", "plus", "outline")}
      </div><small>示例团队包含研发、日常工作和生活三个空间。不会创建历史消息。</small>
    </section>`;
}

function botList({bots}) {
  if (!bots.length) return welcome();
  return html`
    <div class="row starter intro">${button("chat", "新建对话", "chat", "outline")}${button("team", "添加示例团队", "users", "outline")}</div>
    <div class="grid">${bots.map(b => html`
      <article class="card">
        <div class="row">${botIcon(b, 36)}<h3>${b.name}</h3></div>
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
        ${run.output && button("save-run", "保存为页面", "page", "secondary", run.id)}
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
  if (chat) return shell(state, conversation(state));
  return shell(state, html`
        <header class="bar">
          ${button("menu", "打开导航", "menu", "icon mobile")}
          <h1>${title}</h1>
          ${button("refresh", "刷新", "refresh", "icon")}
          ${tools[tab]}
        </header>
        <div class="scroll"><div class="content">${render(state)}</div></div>`);
}
