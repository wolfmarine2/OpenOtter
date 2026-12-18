import { html, icon } from "./ui.js";
import { glyph, iconUrl, styleMark } from "./settings-icons.js";

const titles = {
  general: ["通用", "General"], models: ["模型", "Models"], approvals: ["审批", "Approvals"],
  vault: ["保管库", "Vault"], devices: ["电脑和手机", "Computers & phones"],
  organization: ["组织", "Organizations"], spaces: ["空间", "Spaces"],
  memory: ["记忆", "Memory"], voice: ["语音", "Voice"], usage: ["用量", "Usage"],
  labs: ["实验室", "Labs"], updates: ["更新", "Updates"]
};

function translate(prefs) {
  return (zh, en) => prefs.language === "en" ? en : zh;
}

function frame(prefs, tab) {
  const t = translate(prefs);
  return html`
    <nav class="prefs-nav" aria-label="${t("设置", "Settings")}">
      ${Object.entries(titles).map(([key, pair]) => html`
        <button type="button" data-tab="${key}" ${key === tab && html`aria-current="page"`}>
          ${glyph(key)}<span>${t(...pair)}</span>
        </button>`)}
    </nav>
    <div class="prefs-panel">
      <div class="prefs-heading">
        <h2 id="preferences-title">${t(...titles[tab])}</h2>
        <button type="button" data-intent="close" aria-label="${t("关闭", "Close")}">${icon("close", 20)}</button>
      </div>
      <div class="prefs-content"></div>
    </div>
    <div class="prefs-notice" role="status"></div>`;
}

const group = (title, children, note) => html`
  <section class="prefs-section">
    <h3>${title}</h3>
    <div class="prefs-card">${children}</div>
    ${note && html`<p class="prefs-note">${note}</p>`}
  </section>`;
const row = (label, control, cls = "") => html`
  <div class="prefs-row ${cls}"><span>${label}</span>${control}</div>`;
const action = (op, title, id = "", cls = "") => html`
  <button type="button" class="prefs-action ${cls}" data-intent="${op}" data-id="${id}">${title}</button>`;
const options = (pairs, value) => pairs.map(([id, name]) =>
  html`<option value="${id}" ${String(value) === String(id) ? "selected" : ""}>${name}</option>`);
const select = (key, label, choices, value, id) => html`
  <span class="prefs-select">
    <select aria-label="${label}" data-pref="${key}" data-id="${id}">${options(choices, value)}</select>
    ${glyph("down", 16)}
  </span>`;
const segmented = (key, choices, value, label) => html`
  <div class="prefs-segment" role="group" aria-label="${label}">${choices.map(([id, text]) => html`
    <button type="button" data-pref="${key}" value="${id}" aria-pressed="${String(id) === String(value)}">${text}</button>`)}</div>`;
const toggle = (key, label, checked) => row(label, html`
  <input type="checkbox" role="switch" class="prefs-toggle" data-pref="${key}" aria-label="${label}" ${checked ? "checked" : ""}>`);
const block = children => html`<div class="prefs-block">${children}</div>`;

function general({me, settings: p}, edit, t) {
  const timezone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const zones = new Set([timezone, "UTC", "Asia/Shanghai", "America/New_York", "Europe/London", "Asia/Tokyo",
    ...(Intl.supportedValuesOf?.("timeZone") || []), p.timezone]);
  zones.delete("auto");
  const tz = [["auto", t("自动", "Auto") + " · " + timezone], ...Array.from(zones).sort().map(z => [z, z])];
  const names = t(["原版","墨镜","耳机","毛线帽","棒球帽","领带","领结","围巾","星星","新芽","水手","皇冠"],
    ["Original","Shades","Headphones","Beanie","Cap","Tie","Bow tie","Scarf","Star","Sprout","Sailor","Crown"]);
  const styles = [["original","Original"],["otter","Otter"],["mono","Mono"]];
  const density = t("侧栏密度", "Sidebar density");
  const theme = t("外观", "Appearance");
  const botStyle = t("Bot 风格", "Bot style");
  const language = t("语言", "Language");
  const zoneLabel = t("时区", "Time zone");
  return html`
    ${group(t("账户", "Account"), edit ? block(html`
      <form data-editor="account">
        <label>${t("显示名称", "Display name")}
          <input name="display_name" maxlength="80" value="${p.display_name}" placeholder="${me.username}"></label>
        <label>${t("联系邮箱", "Contact email")}
          <input name="email" type="email" maxlength="254" value="${p.email}" autocomplete="email"></label>
        <small>${t("登录用户名保持为", "Sign-in username remains")} ${me.username}</small>
        <footer>${action("cancel", t("取消","Cancel"))}<button class="prefs-save">${t("保存","Save")}</button></footer>
      </form>`) : row(p.email || p.display_name || me.username, action("edit",t("编辑","Edit"))))}
    ${group(t("偏好设置","Preferences"), html`
      ${row(theme, segmented("theme", [["system",t("系统","System")],["light",t("浅色","Light")],["dark",t("深色","Dark")]], p.theme, theme))}
      ${row(botStyle, html`
        <span class="prefs-style">
          ${styleMark(p.style)}${styles.find(([id]) => id === p.style)?.[1]}${glyph("expand",16)}
          <select aria-label="${botStyle}" data-pref="style">${options(styles,p.style)}</select>
        </span>`)}
      ${row(t("应用图标", "App icon"), html`
        <div class="prefs-icons">${names.map((name, i) => html`
          <button type="button" data-pref="icon" value="${i}" aria-label="${name}" title="${name}" aria-pressed="${String(i === p.icon)}">
            <img src="${iconUrl(i)}" width="44" height="44" alt="">
          </button>`)}</div>`, "prefs-icon-row")}
      ${row(density,segmented("density", [["comfortable",t("舒适","Comfortable")],["compact",t("紧凑","Compact")]], p.density, density))}
      ${row(language,select("language", language, [["zh-CN","简体中文"],["en","English"]], p.language))}
      ${row(zoneLabel,select("timezone",zoneLabel,tz,p.timezone))}
    `)}
    ${group(t("聊天","Chat"),html`
      ${toggle("enter_send",t("按 Enter 发送","Send with Enter"),p.enter_send)}
      ${toggle("markdown",t("渲染 Markdown","Render Markdown"),p.markdown)}
      ${toggle("notifications",t("桌面通知","Desktop notifications"),p.notifications)}
    `, t("应用图标会更改浏览器标签页图标。桌面通知需要此浏览器授权。","App icons update the browser tab. Desktop notifications require permission on this browser."))}
    ${group(t("账户与安全","Account & security"),html`
      ${row(me.username,action("password", t("修改密码","Change password")))}
      ${me.role === "superadmin" && row(t("超级管理员","Super administrator"), action("admin", t("用户管理","Manage users")))}
      ${row(t("当前设备","Current device"),action("logout",t("退出登录","Sign out"),"","prefs-danger"))}
    `)}`;
}

function models({settings:p,info,bots},t) {
  const defaultLabel = t("默认模型","Default model");
  const choices = [["", t("跟随服务端","Server default") + " · " + info.model], ...info.models.map(m => [m,m])];
  if(p.model && !info.models.includes(p.model)) choices.push([p.model, p.model + t("（不可用）"," (unavailable)")]);
  return html`
    ${group(t("模型服务","Model service"),html`
      ${row(t("提供方","Provider"),info.demo ? t("本地演示","Local demo") : t("OpenAI 兼容接口","OpenAI compatible"))}
      ${row(defaultLabel,select("model",defaultLabel,choices,p.model))}
    `,info.demo ? t("当前服务会回显输入。请在服务器配置模型地址和名称以启用 AI 回复。",
      "This server echoes input. Configure a provider URL and model on the server to enable AI replies.") :
      t("默认模型用于未指定模型的助手，适用于对话与例行任务。","This default applies to chats and routines unless the bot selects another model."))}
    ${bots.length > 0 && group(t("助手模型","Bot models"),bots.map(b =>
      row(b.name,action("bot", (b.model || p.model || info.model) + "  ›",b.id))))}`;
}

function memory({settings:p,bots},t) {
  return html`
    ${group(t("个人记忆","Personal memory"),block(html`
      <form data-editor="memory">
        <label>${t("所有助手都可以参考的偏好与背景","Preferences and background for all bots")}
          <textarea name="memory" rows="7" maxlength="8000">${p.memory}</textarea></label>
        <footer>${action("clear",t("清空输入","Clear text"))}<button class="prefs-save">${t("保存","Save")}</button></footer>
      </form>`),t("这些内容会随对话和例行任务发送给模型。请勿在此保存密码或密钥。","This text is sent to the model for chats and routines. Keep passwords and keys out of memory."))}
    ${bots.length > 0 && group(t("助手记忆","Bot memory"),bots.map(b =>
      row(b.name,action("bot", b.memory ? t("编辑","Edit") : t("添加","Add"),b.id))))}`;
}

function voice({settings:p},t) {
  const voices = window.speechSynthesis?.getVoices() || [];
  const choices = [["",t("系统默认","System default")],...voices.map(v => [v.name,v.name+" · "+v.lang])];
  if (p.voice && !voices.some(v => v.name === p.voice)) choices.push([p.voice,p.voice+t("（此设备不可用）"," (unavailable here)")]);
  const label = t("朗读声音","Reading voice");
  const speed = t("语速","Speed");
  return group(t("语音合成","Speech synthesis"),html`
    ${row(label,select("voice",label,choices,p.voice))}
    ${row(speed,html`<span class="prefs-speed">
      <input data-pref="rate" type="range" aria-label="${speed}" min="0.5" max="2" step="0.1" value="${p.rate}">
      <output>${p.rate}×</output></span>`)}
    ${toggle("auto_read",t("自动朗读新回复","Read new replies aloud"),p.auto_read)}
    ${window.speechSynthesis && row(t("本机播放","Local playback"),action("speak",t("试听","Preview")))}
  `,window.speechSynthesis ? t("声音列表由当前浏览器和操作系统提供。","Available voices depend on this browser and operating system.") :
    t("当前浏览器不支持语音合成。","This browser does not support speech synthesis."));
}

function devices({settings:p},list,t) {
  const date = ts => new Date(ts*1000).toLocaleString(p.language,{dateStyle:"medium",timeStyle:"short",timeZone:p.timezone==="auto"?undefined:p.timezone});
  return group(t("登录设备","Active sessions"),list.map(d => {
    const name = d.kind === "client" ? t("客户端","Client") : d.kind === "web" ? t("浏览器","Browser") : t("设备","Device");
    return block(html`
      <form data-editor="device" data-id="${d.id}" class="prefs-inline">
        <input aria-label="${t("设备名称","Device name")}" name="name" maxlength="80" placeholder="${name}" value="${d.name}" required>
        <button class="prefs-save">${t("重命名","Rename")}</button>
      </form>
      <div class="prefs-meta"><small>${name} · ${t("最近活动","Active")} ${date(d.last_seen)} · ${t("到期","Expires")} ${date(d.expires_at)}</small>
        ${d.current ? t("当前设备","This device") : action("revoke",t("移除","Revoke"),d.id,"prefs-danger")}</div>`);
  }),t("移除后，该设备需要重新登录。","Revoked devices must sign in again."));
}

function organization({me},orgs,t) {
  const entry = (key,id,value,placeholder,name,btn) => html`
    <form class="prefs-inline" data-editor="${key}" data-id="${id}">
      <input aria-label="${placeholder}" name="${name}" maxlength="80" value="${value}" placeholder="${placeholder}" required>
      <button class="prefs-save">${btn}</button>
    </form>`;
  return html`${group(t("新建组织","New organization"),
    block(entry("organization", "", "",t("组织名称","Organization name"),"name",t("创建","Create"))),
    t("邀请现有用户加入。组织成员的对话、文件和记忆仍然相互独立。","Invite existing users. Each member keeps their own chats, files and memory."))}
    ${orgs.map(org => {
      const owner = org.owner_id === me.id;
      const invited = org.members.find(u=>u.id===me.id)?.role==="invited";
      const roles = {owner:t("所有者","Owner"),member:t("成员","Member"),invited:t("待接受","Invited")};
      return group(org.name,html`
        ${owner && block(entry("organization",org.id,org.name,t("组织名称","Organization name"),"name",t("重命名","Rename")))}
        ${org.members.map(u=>row(html`${u.display_name || u.username} <small>@${u.username} · ${roles[u.role]}</small>`,
          owner && u.id!==me.id && action("remove-member",t("移除","Remove"),org.id+"/members/"+u.id,"prefs-danger")))}
        ${owner && block(entry("invite",org.id,"",t("用户名","Username"),"username",t("邀请","Invite")))}
        ${owner ? row(t("管理","Manage"),action("delete-org",t("解散组织","Delete organization"),org.id,"prefs-danger")) :
          row(invited && action("accept",t("接受邀请","Accept"),org.id),action("remove-member",
            invited ? t("拒绝邀请","Decline") : t("退出组织","Leave"),org.id+"/members/"+me.id,"prefs-danger"))}
      `);
    })}`;
}

function spaces({spaces,bots},t) {
  const colors = ["blue","purple","orange","green","pink","teal"];
  const labels = t(["蓝色","紫色","橙色","绿色","粉色","青色"],["Blue","Purple","Orange","Green","Pink","Teal"]);
  const editor = (s={}) => block(html`
    <form class="prefs-inline" data-editor="space" data-id="${s.id}">
      <input name="name" aria-label="${t("空间名称","Space name")}" maxlength="60" value="${s.name}" placeholder="${t("空间名称","Space name")}" required>
      <select name="color" aria-label="${t("空间颜色","Color")}">${options(colors.map((c,i)=>[c,labels[i]]),s.color)}</select>
      <button class="prefs-save">${s.id?t("保存","Save"):t("创建","Create")}</button>
      ${s.id && action("delete-space",t("删除","Delete"),s.id,"prefs-danger")}
    </form>`);
  const choices = [["",t("未分配","Unassigned")], ...spaces.map(s=>[s.id,s.name])];
  return html`
    ${group(t("新建空间","New space"), editor())}
    ${spaces.length>0 && group(t("管理空间","Manage spaces"),spaces.map(s=>editor(s)),t("删除空间会保留助手和对话。","Deleting a space keeps its bots and chats."))}
    ${bots.length>0 && group(t("分配助手","Assign bots"),bots.map(b=>row(b.name,select("assignment",b.name,choices,b.space_id||"",b.id))))}`;
}

function usage(data,t) {
  const labels = {
    bots:t("助手","Bots"),chats:t("对话","Chats"),messages:t("全部消息","All messages"),replies:t("助手回复","Bot replies"),
    characters:t("消息字符","Message characters"),pages:t("页面","Pages"),routines:t("例行任务","Routines"),runs:t("执行记录","Runs")
  };
  return group(t("当前账户","Current account"),Object.entries(labels).map(([key,label])=>row(label,
    html`<strong>${data[key].toLocaleString()}</strong>`)),t("统计当前保留的数据，字符数不代表模型计费量。","Counts reflect retained data. Character totals do not measure billable tokens."));
}

function view(state,tab,data,edit,t) {
  switch(tab) {
    case "general": return general(state,edit,t);
    case "models": return models(state,t);
    case "memory": return memory(state,t);
    case "voice": return voice(state,t);
    case "devices": return devices(state,data,t);
    case "organization": return organization(state,data,t);
    case "spaces": return spaces(state,t);
    case "usage": return usage(data,t);
    case "labs": return group(t("实验性功能","Experimental features"),
      toggle("experimental",t("实时刷新","Live refresh"),state.settings.experimental),
      t("每 10 秒检查其他设备上的新消息和任务变更。","Check for messages and task changes from other devices every 10 seconds."));
    case "updates": return group("OpenOtter",html`
      ${row(t("当前版本","Current version"),"v"+state.settings.version)}
      ${row(t("GitHub 发布","GitHub releases"),action("updates",t("检查更新","Check for updates")))}
      ${data && row(data.available?t("有新版本","Update available"):t("最新发布","Latest release"),
        html`<a href="https://github.com/wolfmarine2/OpenOtter/releases" target="_blank" rel="noreferrer">${data.latest || t("暂无","None")} ↗</a>`)}
      ${row(t("Web 客户端","Web client"),action("reload",t("重新加载","Reload")))}
    `,t("服务端由部署管理员升级，升级前请备份数据。","The deployment administrator updates the server. Back up data before upgrading."));
  }
}

export { titles, translate, frame, view };
