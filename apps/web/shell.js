import {html, button, icon, byId, when, errorBox} from "./ui.js";
import {modal} from "./forms.js";

const t = (zh, en) => document.documentElement.lang === "en" ? en : zh;
const paths = {
  panel: "M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2M9 4v16m7-11-3 3 3 3",
  bell: "M10 20q2 3 4 0M5 12a7 8 0 1 1 14 0l2 4q.5 1-1 1H4q-1.5 0-1-1z",
  plug: "M8 3v5m8-5v5M5 8h14v4a7 6 0 0 1-7 6 7 6 0 0 1-7-6zM12 18v4",
  chevron: "M7 14l5-5 5 5",
  layers: "M2 7l10-5 10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5",
  check: "M4 12l5 5L20 6",
};
const glyph = (symbol, size=18) => paths[symbol]
  ? html`<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${paths[symbol]}"/></svg>`
  : icon(symbol,size);
const round = (action,label,symbol,extra="") => html`<button type="button" data-action="${action}" title="${label}" aria-label="${label}" class="shell-round ${extra}">${glyph(symbol)}</button>`;

// Small silhouettes stay legible in both the compact rail and the title pill.
const shapes = [
  "M8 27Q1 27 1 22Q1 16 7 16Q8 9 15 11Q22 4 26 13Q31 14 31 21Q31 27 23 27Z",
  "M14 3Q16 1 18 3C23 9 28 14 28 20C28 34 4 34 4 20Q4 14 14 3Z",
  "M4 15C5 4 15 1 24 9C31 15 30 24 24 28C16 35 2 27 4 15Z",
  "M4 12Q2 6 10 6L17 4Q23 1 25 9Q33 14 27 19L25 24Q24 31 17 28L9 27Q2 27 4 20Z",
  "M6 11Q5 2 12 5Q16 8 20 5Q27 2 26 11Q26 13 29 15Q33 19 27 22Q25 23 25 27Q25 31 19 29Q16 27 13 29Q6 32 6 24Q5 22 3 21Q-2 17 5 14Z",
  "M10 5H22Q29 5 29 13V22Q29 29 22 29H10Q3 29 3 22V13Q3 5 10 5Z",
  "M16 4Q25 4 26 19Q26 23 29 27Q17 32 3 27Q6 23 6 19Q7 4 16 4Z"
];

export function botIcon(bot={}, size=32) {
  const shape = shapes[(bot?.space_index ?? bot?.id ?? 0) % shapes.length];
  return html`<svg class="bot-mark hue-${bot?.space_color || (bot?.space_id ? "blue" : "orange")}" width="${size}" height="${size}" viewBox="0 0 32 32" aria-hidden="true">
    <path class="bot-form" d="${shape}" fill="currentColor"/>
    <g class="bot-otter" fill="currentColor"><circle cx="6" cy="10" r="5"/><circle cx="26" cy="10" r="5"/><ellipse cx="16" cy="17" rx="14" ry="13"/><ellipse cx="16" cy="23" rx="7" ry="5" fill="white" opacity=".75"/><path d="M13 21q3-2 6 0l-3 3z"/></g>
    <path d="M13 15v5m6-5v5" fill="none" stroke="white" stroke-width="1.9" stroke-linecap="round"/>
  </svg>`;
}

function stamp(seconds,prefs) {
  if (!seconds) return "";
  const locale = prefs.language || "zh-CN";
  const timeZone = prefs.timezone && prefs.timezone !== "auto" ? prefs.timezone : undefined;
  const date = new Date(seconds*1000);
  function calendarDay(d) {
    const parts = Object.fromEntries(new Intl.DateTimeFormat("en-US",{timeZone,year:"numeric",month:"2-digit",day:"2-digit"})
      .formatToParts(d).map(p=>[p.type, p.value]));
    return Date.UTC(+parts.year, +parts.month-1, +parts.day);
  }
  const days = (calendarDay(new Date()) - calendarDay(date))/86400000;
  if (days===1) return t("昨天","Yesterday");
  return date.toLocaleString(locale, {timeZone,...(days===0
    ? {hour:"2-digit",minute:"2-digit",hour12:false}
    : days<7 ? {weekday:"short"} : {month:"numeric",day:"numeric"})});
}

function chatEntry(state, bot, chat) {
  const title = bot?.name || chat.title;
  const selected = chat && state.chat?.id === chat.id;
  const label = chat?.preview?.replace(/^#{1,6}\s+|\*\*|`/g, "").replace(/\s+/g, " ") || bot?.instructions || t("开始群聊","Start a group chat");
  const action = chat
    ? html`href="#chat/${chat.id}"`
    : html`type="button" data-action="chat-with" data-id="${bot.id}"`;
  const body = html`${bot ? botIcon(bot,36) : html`<span class="shell-group">${icon("users")}</span>`}
    <span class="shell-label">
      <span class="shell-name"><strong>${title}</strong><time>${stamp(chat?.updated_at,state.settings)}</time>${chat?.unread && html`<i class="shell-dot" aria-label="${t("未读","Unread")}"></i>`}</span>
      <small>${label}</small>
    </span>`;
  return chat
    ? html`<a class="shell-chat" ${action} ${selected && html`aria-current="page"`}>${body}</a>`
    : html`<button class="shell-chat" ${action}>${body}</button>`;
}

function rail(state) {
  const {bots,spaces,chats,me,settings,notifications=[]}=state;
  const groups = [...spaces,{id:null,name:t("未分配","Unassigned"),color:"orange"}];
  const shown = new Set();
  const sections = groups.map(group=>{
    const members = bots.filter(b=>(b.space_id || null)===group.id).sort((a,b)=>a.id-b.id);
    if (!group.id && !members.length) return "";
    return html`<section>
      <div class="shell-section">
        <button type="button" data-action="shell-spaces">${group.name}</button>
        <button type="button" title="${t("创建助手","New assistant")}" aria-label="${t("创建助手","New assistant")}" data-action="shell-add" data-id="${group.id || 0}">${icon("plus",15)}</button>
      </div>
      ${members.map(bot=>{
        const chat = chats.find(c=>c.bot_ids.length===1 && c.bot_ids[0]===bot.id);
        if (chat) shown.add(chat.id);
        return chatEntry(state,bot,chat);
      })}
    </section>`;
  });
  const extra = chats.filter(c=>!shown.has(c.id));
  const name = settings.display_name || me.username;
  return html`<aside class="rail" aria-label="${t("工作区","Workspace")}">
    <div class="shell-tools">
      ${round("menu",t("收起导航","Hide sidebar"),"panel","push")}
      ${round("shell-search",t("搜索","Search"),"search")}
      ${round("shell-bell",t("通知","Notifications"),"bell",notifications.some(n=>n.unread)?"has-news":"")}
      ${round("shell-new",t("新建","New"),"plus")}
    </div>
    <nav class="chat-list" aria-label="${t("我的助手","Assistants")}">
      ${extra.length>0 && html`<section><div class="shell-section">${t("其他对话","Other chats")}</div>${extra.map(c=>chatEntry(state,null,c))}</section>`}
      ${sections}
      ${!bots.length && html`<div class="shell-blank">
        ${botIcon({space_color:"blue",space_index:0},42)}
        <strong>OpenOtter</strong>
        <p>${t("添加助手开始对话","Add an assistant to start chatting")}</p>
        ${button("bot",t("创建助手","Add assistant"),"plus","outline")}
      </div>`}
    </nav>
    <div class="shell-foot">
      <button type="button" class="profile" title="${name}" aria-label="${t("账号设置","Account settings")}" data-action="shell-profile">${Array.from(name)[0].toUpperCase()}</button>
      <button type="button" class="shell-apps" data-action="apps">${glyph("plug")}${t("连接应用","Connect apps")}</button>
      ${round("install",t("下载客户端","Get the app"),"download")}
    </div>
  </aside>`;
}

function inspector(state) {
  const {bot,chat,routines,todos}=state;
  const tasks = routines.filter(r=>r.bot_id===bot.id);
  const items = todos.filter(r=>r.bot_id===bot.id);
  const peers = chat.bot_ids.map(id=>byId(state.bots,id)).filter(Boolean);
  return html`<aside class="inspector" aria-label="${t("助手详情","Assistant details")}">
    <div class="shell-tools">
      ${round("shell-more",t("更多","More"),"more")}
      ${round("inspector",t("关闭详情","Close details"),"close")}
    </div>
    <div class="shell-bio">${botIcon(bot,72)}<h2>${bot.name}</h2>
      ${peers.length>1 && html`<nav>${peers.map(other=>html`<a href="#chat/${chat.id}/${other.id}" title="${other.name}" aria-label="${other.name}" ${other.id===bot.id && html`aria-current="true"`}>${botIcon(other,28)}</a>`)}</nav>`}
    </div>
    <section>
      <h3>${t("电脑","Computer")}</h3>
      <button type="button" class="shell-machine" data-action="computer">
        ${icon("code",25)}
        <span>${t("此助手使用独立的文件空间。打开文件和终端，选择模型可以读取的资料。","Open this assistant’s private files and terminal. Choose what the model can read.")}</span>
        <strong>${t("管理文件","Manage files")} ${icon("arrow",14)}</strong>
      </button>
    </section>
    <section>
      <h3>${t("例行任务","Routines")}</h3>
      <div class="shell-card">
        ${tasks.map(task=>html`<div class="shell-task">
          <button type="button" data-action="routine" data-id="${task.id}"><span>${task.name}</span><small>${task.enabled ? when(task.next_run) : t("已暂停","Paused")}</small></button>
          ${button("run",t("立即执行","Run now"),"play","icon",task.id)}
          ${button("runs",t("执行记录","Run history"),"history","icon",task.id)}
        </div>`)}
        <button type="button" data-action="routine" class="shell-cta">${t("新建例行任务","New routine")}${icon("plus")}</button>
      </div>
    </section>
    <section>
      <h3><button type="button" data-action="shell-fold" aria-expanded="true">${t("待办","To-dos")} ${glyph("chevron",15)}</button>${button("shell-todo",t("新建待办","New to-do"),"plus","icon")}</h3>
      <div class="shell-card shell-todos">
        ${items.map(item=>html`<div class="shell-todo">
          <input type="checkbox" aria-label="${item.title}" data-action="shell-done" data-id="${item.id}" ${item.done && "checked"}>
          <button type="button" data-action="shell-todo" data-id="${item.id}"><span>${item.title}</span><small>${item.details}</small></button>
        </div>`)}
        ${!items.length && html`<button type="button" class="shell-cta" data-action="shell-todo">${t("添加待办","Add a to-do")} ${icon("plus")}</button>`}
      </div>
    </section>
  </aside>`;
}

function readPref(key) {
  try { return localStorage.getItem(key)==="true"; } catch { return false; }
}
function savePref(key,on) {
  try { localStorage.setItem(key,String(on)); } catch { /* Optional on locked-down browsers. */ }
}
const small = () => matchMedia("(max-width: 820px)").matches;
const drawer = () => matchMedia("(max-width: 1099px)").matches;

export function shell(state, centerMarkup) {
  const hasDetails = Boolean(state.chat && state.bot);
  const folded = readPref("rail."+state.me.id);
  const closed = readPref("details."+state.me.id);
  return html`<div class="workspace ${folded?"rail-closed":""} ${closed?"inspector-closed":""} ${hasDetails?"has-inspector":""}">
    ${rail(state)}
    <main>${centerMarkup}</main>
    ${hasDetails && inspector(state)}
    ${round("menu",t("打开导航","Open sidebar"),"panel","rail-open")}
    <button class="shell-scrim" type="button" aria-label="${t("关闭面板","Close panel")}" data-action="shell-scrim"></button>
  </div>`;
}

function actionRow(action,title,symbol,id="") {
  return html`<button type="button" data-action="${action}" data-id="${id}">${glyph(symbol)}${title}</button>`;
}

function menu(ctx,kind) {
  const {bot,me,settings}=ctx.state;
  const link=(path,label,symbol)=>html`<a href="#${path}" data-action="shell-nav">${glyph(symbol)}${label}</a>`;
  const navigation=html`<hr>
    ${link("bots",t("我的助手","My assistants"),"bot")}
    ${link("pages",t("页面","Pages"),"page")}
    ${link("routines",t("定时任务","Routines"),"clock")}`;
  const rows = kind==="profile"
    ? html`${actionRow("profile",t("账号设置","Settings"),"user")}
        ${me.role==="superadmin" && link("admin",t("用户管理","User management"),"users")}
        ${navigation}<hr>${actionRow("logout",t("退出登录","Sign out"),"logout")}`
    : kind==="new"
      ? html`${actionRow("bot",t("创建助手","New assistant"),"bot")}
        ${actionRow("chat",t("新建对话","New chat"),"chat")}
        ${actionRow("space",t("新建空间","New space"),"layers")}
        ${actionRow("routine",t("新建例行任务","New routine"),"clock")}
        ${actionRow("page",t("新建页面","New page"),"page")}
        ${navigation}`
      : html`${actionRow("bot",t("编辑助手","Edit assistant"),"edit",bot.id)}
        ${actionRow("edit-chat",t("对话设置","Chat settings"),"chat")}
        ${actionRow("shell-spaces",t("管理空间","Manage spaces"),"layers")}
        ${actionRow("computer",t("电脑","Computer"),"code")}
        ${actionRow("shell-todo",t("新建待办","New to-do"),"plus")}
        ${actionRow("routine",t("新建例行任务","New routine"),"clock")}`;
  ctx.show(modal(kind==="profile" ? settings.display_name || me.username : kind==="new" ? t("新建","New") : bot.name,
    html`<nav class="shell-options">${rows}</nav>`));
}

function resultLink(href,title,body,mark=false) {
  return html`<a class="shell-result" href="#${href.replace(/^#/,"")}" data-action="shell-nav">
    <strong>${mark && html`<i class="shell-dot"></i>`}${title}</strong>
    <small>${body}</small>
  </a>`;
}

function search(ctx) {
  const {bots,chats}=ctx.state;
  ctx.show(modal(t("搜索","Search"),html`<div class="control">${icon("search")}<input type="search" maxlength="200" aria-label="${t("搜索","Search")}" placeholder="${t("搜索助手、对话和消息","Search assistants, chats and messages")}"></div>
    <div class="shell-results" aria-live="polite"></div>`));
  const input=ctx.dialog.querySelector('input[type="search"]');
  const results=ctx.dialog.querySelector(".shell-results");
  let timer;
  async function update() {
    const q=input.value.trim().toLowerCase();
    const match=text=>text.toLowerCase().includes(q);
    const hits=[
      ...bots.filter(b=>match(b.name)).map(b=>html`<button type="button" data-action="chat-with" data-id="${b.id}">${botIcon(b,27)}${b.name}</button>`),
      ...chats.filter(c=>match(c.title)).map(c=>resultLink("chat/"+c.id,c.title,c.preview)),
    ];
    results.innerHTML=html`${hits}`;
    if (!q) return;
    try {
      const messages=await ctx.api("search?q="+encodeURIComponent(q));
      if (!input.isConnected || q!==input.value.trim().toLowerCase()) return;
      for (const m of messages) {
        hits.push(resultLink("chat/"+m.chat_id+"?message="+m.id,m.author+" · "+when(m.created_at),m.content));
      }
      results.innerHTML=html`${hits.length ? hits : t("没有找到结果","No results")}`;
    } catch(e) {
      if (input.isConnected) ctx.notify(e.message);
    }
  }
  input.addEventListener("input",()=>{
    clearTimeout(timer);
    timer=setTimeout(update,180);
  });
  update();
  input.focus();
}

function todoEditor(ctx,item) {
  const {state,dialog}=ctx;
  ctx.show(modal(item ? t("编辑待办","Edit to-do") : t("新建待办","New to-do"),html`
    <form class="shell-edit">
      <label>${t("标题","Title")}<input name="title" value="${item?.title}" required maxlength="200"></label>
      <label>${t("详情","Details")}<textarea name="details" rows="6" maxlength="8000">${item?.details}</textarea></label>
      <label>${t("助手","Assistant")}<select name="bot_id">${state.bots.map(bot=>html`<option value="${bot.id}" ${(item?.bot_id || state.bot.id)===bot.id && "selected"}>${bot.name}</option>`)}</select></label>
      <label class="switch"><input type="checkbox" name="done" ${item?.done && "checked"}> ${t("已完成","Done")}</label>
      ${errorBox}
      <footer>${item && html`<button type="button" class="danger push">${t("删除","Delete")}</button>`}
        ${button("close",t("取消","Cancel"),"","outline")}
        <button class="primary" type="submit">${t("保存","Save")}</button>
      </footer>
    </form>`));
  const form=dialog.querySelector(".shell-edit");
  async function save(remove) {
    if (form.hasAttribute("aria-busy")) return;
    form.setAttribute("aria-busy","true");
    try {
      const data=Object.fromEntries(new FormData(form));
      data.bot_id=Number(data.bot_id);
      data.done=form.elements.done.checked;
      await ctx.api(item ? "todos/"+item.id : "todos", remove ? "DELETE" : item ? "PUT" : "POST",remove ? undefined : data);
      if (form.isConnected) await reloadDetails(ctx);
    } catch(e) {
      form.querySelector(".error").textContent=e.message;
    } finally {
      form.removeAttribute("aria-busy");
    }
  }
  form.addEventListener("submit",e=>{e.preventDefault(); e.stopPropagation(); save(false);});
  form.querySelector(".danger")?.addEventListener("click",()=>{
    if (confirm(t("确定删除这条待办？","Delete this to-do?"))) save(true);
  });
}

function panels(root,side) {
  const rail = side==="rail";
  const details = side==="details";
  root.classList.toggle("expanded",rail);
  root.classList.toggle("details-open",details);
  root.querySelector("main").inert=rail || details;
  root.querySelector(".rail").inert=details;
  const panel=root.querySelector(".inspector");
  if (panel) panel.inert=rail;
  if (rail || details) root.querySelector(rail ? ".rail button" : ".inspector button")?.focus();
}

async function reloadDetails(ctx) {
  const previous=document.querySelector(".workspace");
  const open=previous.classList.contains("details-open");
  const scroll=previous.querySelector(".inspector")?.scrollTop || 0;
  const chat=ctx.state.chat?.id;
  await ctx.load();
  const next=document.querySelector(".workspace");
  if (!next?.querySelector(".inspector") || next.querySelector('.shell-chat[aria-current="page"]')?.hash!=="#chat/"+chat) return;
  if (open && drawer()) panels(next,"details");
  next.querySelector(".inspector").scrollTop=scroll;
}

export async function click(ctx,action,id,target) {
  const root=document.querySelector(".workspace");
  if (!root) return false;
  const {state}=ctx;
  switch(action) {
    case "menu":
      if (small()) panels(root,root.classList.contains("expanded") ? "" : "rail");
      else savePref("rail."+state.me.id, root.classList.toggle("rail-closed"));
      break;
    case "inspector":
      if (drawer()) panels(root,root.classList.contains("details-open")?"":"details");
      else savePref("details."+state.me.id,root.classList.toggle("inspector-closed"));
      break;
    case "shell-scrim": panels(root,""); break;
    case "shell-new": menu(ctx,"new"); break;
    case "shell-more": menu(ctx,"more"); break;
    case "shell-profile": menu(ctx,"profile"); break;
    case "shell-spaces": await ctx.settings("spaces"); break;
    case "shell-add": {
      await ctx.handleClick({dataset:{action:"bot"}});
      const field=ctx.dialog.querySelector('select[name="space_id"]');
      if (field && id) field.value=String(id);
      break;
    }
    case "apps": await ctx.integrations("apps"); break;
    case "computer": await ctx.computer(); break;
    case "shell-search": search(ctx); break;
    case "shell-nav": ctx.dialog.close(); panels(root,""); break;
    case "shell-bell": {
      const items=state.notifications || [];
      ctx.show(modal(t("通知","Notifications"),html`<div class="shell-results">
        ${items.length ? items.map(n=>resultLink(n.href,n.title+" · "+when(n.created_at),n.body,n.unread)) : t("暂无通知","No notifications")}
      </div>`));
      break;
    }
    case "shell-fold": {
      const list=root.querySelector(".shell-todos");
      list.hidden=!list.hidden;
      target.setAttribute("aria-expanded",String(!list.hidden));
      break;
    }
    case "shell-todo": todoEditor(ctx,byId(state.todos,id)); break;
    case "shell-done": {
      const item=byId(state.todos,id);
      target.disabled=true;
      try {
        await ctx.api("todos/"+id,"PUT",{bot_id:item.bot_id,title:item.title,details:item.details,done:target.checked});
        if(target.isConnected) await reloadDetails(ctx);
      } catch(e) {
        target.checked=item.done;
        throw e;
      } finally {
        target.disabled=false;
      }
      break;
    }
    default: return false;
  }
  return true;
}

export function mount(ctx) {
  const root=document.querySelector(".workspace");
  if (!root) return;
  const abort=new AbortController();
  const options={signal:abort.signal};
  const list=root.querySelector(".chat-list");
  const selected=list.querySelector('[aria-current="page"]');
  if (selected && selected.offsetTop+selected.offsetHeight>list.clientHeight) {
    list.scrollTop=selected.offsetTop-list.clientHeight/2;
  }
  root.addEventListener("click",e=>{
    if (e.target.closest("a[href]")) panels(root,"");
  },options);
  for (const query of ["(max-width: 820px)","(max-width: 1099px)"]) {
    matchMedia(query).addEventListener("change",()=>panels(root,""),options);
  }
  document.addEventListener("keydown",e=>{
    if (ctx.dialog.open) return;
    if (e.key==="Escape") panels(root,"");
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase()==="k") {
      e.preventDefault();
      search(ctx);
    }
  },options);
  return ()=>abort.abort();
}
