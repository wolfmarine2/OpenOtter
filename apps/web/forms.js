import { html, icon, brand, button, errorBox, avatar, shareUrl } from "./ui.js";

export const templates = [
  {icon: "pencil", name: "写作搭档", hint: "梳理想法，打磨文字", instructions: "你是一位中文编辑。先了解读者与写作目标，再给出清晰自然的改写，保留原意并解释关键修改。"},
  {icon: "compass", name: "研究助手", hint: "整理资料，比较观点", instructions: "你是一位研究助理。请基于我提供的材料整理依据、对比观点，标注推断和待核实之处，不虚构来源。"},
  {icon: "code", name: "编程伙伴", hint: "讲解代码，设计测试", instructions: "你是一位经验丰富的开发者。请解释代码的工作原理，给出简洁可读的实现及覆盖边界情况的测试。"}
];

const username = html`
  <label>用户名
    <span class="control">${icon("user")}
      <input name="username" placeholder="请输入用户名" required minlength="3" maxlength="48" autocomplete="username" spellcheck="false" autocapitalize="none">
    </span>
  </label>`;

function password(label, current = false, name = "password", optional = false) {
  return html`
    <label>${label}
      <span class="control">${icon("lock")}
        <input name="${name}" type="password" ${optional ? "" : "required"} minlength="12" maxlength="256"
          placeholder="${current ? "请输入密码" : "12 至 256 个字符"}"
          autocomplete="${current ? "current-password" : "new-password"}">
        ${button("show-password", "显示密码", "eye", "icon")}
      </span>
    </label>`;
}

export const login = html`
  <main class="login">
    <section class="art" aria-label="OpenOtter">
      ${brand}
      <div class="slogan"><h1>你的 AI 协作空间</h1>
        <p>与助手对话，安排定时任务，分享工作成果。</p>
      </div>
    </section>
    <section class="access">
      <form data-form="login">
        <header><h2>登录工作区</h2><p>使用你的 OpenOtter 账号继续</p></header>
        ${username}
        ${password("密码", true)}
        ${errorBox}
        <button type="submit" class="primary">登录 ${icon("arrow", 19)}</button>
        <p class="hint">需要账号？请联系此工作区的管理员。</p>
      </form>
    </section>
  </main>`;

export function modal(title, body) {
  return html`
    <header><h2 id="dialog-title">${title}</h2>${button("close", "关闭", "close", "icon")}</header>
    <div class="dialog-body">${body}</div>`;
}

function editor(type, fields, id, submit = "保存", canDelete = true) {
  return html`
    <form data-form="${type}" data-id="${id || ""}">
      ${fields}
      ${errorBox}
      <footer>
        ${canDelete && id && button("confirm-" + type, "删除", "trash", "danger push", id)}
        ${button("close", "取消", "", "outline")}
        <button class="primary" type="submit">${submit}</button>
      </footer>
    </form>`;
}

export function botForm(bot = {}, models = [], spaces = []) {
  return modal(bot.id ? "编辑助手" : "创建助手", editor("bot", html`
    <label>助手名称<input name="name" required maxlength="40" value="${bot.name}" placeholder="例如，写作搭档"></label>
    <small>名称需唯一，不能包含空白字符或 @。</small>
    <label>所属空间<select name="space_id"><option value="">未分配</option>
      ${spaces.map(space => html`<option value="${space.id}" ${bot.space_id === space.id ? "selected" : ""}>${space.name}</option>`)}
    </select></label>
    ${models.length > 0 && html`
      <label>模型<select name="model">
        <option value="">跟随个人设置</option>
        ${models.map(model => html`<option value="${model}" ${bot.model === model ? "selected" : ""}>${model}</option>`)}
      </select></label>`}
    <label>角色指令<textarea name="instructions" rows="5" maxlength="8000" required placeholder="描述助手的职责、回复风格和工作方式。">${bot.instructions}</textarea></label>
    <label>长期记忆（选填）<textarea name="memory" rows="3" maxlength="8000" placeholder="填写偏好或背景信息，助手在每次对话和任务中都能看到。">${bot.memory}</textarea></label>
  `, bot.id, bot.id ? "保存" : "创建助手"));
}

export function chatForm(bots, chat = {}, selected = []) {
  const members = chat.bot_ids || selected;
  return modal(chat.id ? "对话设置" : "新建对话", editor("chat", html`
    <label>对话标题<input name="title" required maxlength="100" value="${chat.title || "新对话"}"></label>
    <fieldset><legend>选择助手（1 至 8 位）</legend>
      <div class="choices">${bots.map(bot => html`
        <label class="choice">${avatar(bot.name, bot.id)} ${bot.name}
          <input type="checkbox" name="bot_ids" value="${bot.id}" ${members.includes(bot.id) ? "checked" : ""}>
        </label>`)}</div>
    </fieldset>
    <small>选择多位助手即可群聊。用 @名称 指定回复的助手。</small>
  `, chat.id, chat.id ? "保存" : "开始对话"));
}

export function routineForm(bots, routine = {}) {
  return modal(routine.id ? "编辑任务" : "新建定时任务", editor("routine", html`
    <label>任务名称<input name="name" required maxlength="100" value="${routine.name}" placeholder="例如，英语学习计划"></label>
    <label>执行助手<select name="bot_id" required>${bots.map(bot => html`
      <option value="${bot.id}" ${bot.id === routine.bot_id ? "selected" : ""}>${bot.name}</option>`)}</select></label>
    <label>任务内容<textarea name="prompt" rows="4" maxlength="8000" required placeholder="告诉助手每次要做什么。">${routine.prompt}</textarea></label>
    <label>执行间隔（分钟）<input type="number" name="interval_minutes" min="1" max="525600" required value="${routine.interval_minutes || 1440}"></label>
    <label class="switch"><input type="checkbox" name="enabled" ${routine.enabled === false ? "" : "checked"}> 启用定时执行</label>
  `, routine.id, routine.id ? "保存" : "创建任务"));
}

export function pageForm(page = {}) {
  return modal(page.id ? "编辑页面" : "新建页面", editor("page", html`
    <label>标题<input name="title" required maxlength="100" value="${page.title}" placeholder="页面标题"></label>
    <label>正文<textarea name="content" rows="13" required maxlength="100000" placeholder="写下你的工作成果…">${page.content}</textarea></label>
    <small>${page.share_id ? "保存后，持有链接的人可以看到更新。" : "页面仅自己可见。保存后可开启链接分享。"}</small>
  `, page.id));
}

export function shareForm(page) {
  return modal("分享页面", html`
    <h3>${page.title}</h3>
    ${page.share_id ? html`
      <p>知道链接的任何人均可阅读此页面，包含后续的修改。停止分享后，此链接将失效。</p>
      <label>公开链接<input readonly value="${shareUrl(page)}"></label>
      ${errorBox}
      <footer>
        ${button("toggle-share", "停止分享", "", "danger push", page.id)}
        <a class="outline" href="${shareUrl(page)}" target="_blank" rel="noopener">查看</a>
        ${button("copy-link", "复制链接", "copy", "primary", page.id)}
      </footer>` : html`
      <p>当前仅你可见。开启分享后，知道链接的任何人无需登录即可阅读本页及后续的修改。请先确认正文不包含敏感信息。</p>
      ${errorBox}
      <footer>${button("close", "取消", "", "outline")}${button("toggle-share", "开启链接分享", "share", "primary", page.id)}</footer>`}
  `);
}

export function userForm(user = {}) {
  return modal(user.id ? "管理用户" : "创建用户", editor("user", html`
    ${user.id ? html`<h3>${user.username}</h3>` : html`${username}<small>使用 3 至 48 个英文字母、数字、点、下划线或短横线。</small>`}
    <label>角色<select name="role">
      <option value="user">普通用户</option>
      <option value="superadmin" ${user.role === "superadmin" ? "selected" : ""}>超级管理员</option>
    </select></label>
    <small>超级管理员可管理所有账号和查看审计日志。</small>
    ${password(user.id ? "重置密码（留空则不修改）" : "初始密码", false, "password", Boolean(user.id))}
    ${user.id && html`<label class="switch"><input type="checkbox" name="enabled" ${user.enabled ? "checked" : ""}> 启用账号</label>`}
  `, user.id, user.id ? "保存" : "创建用户", false));
}

export const passwordForm = modal("修改密码", editor("password", html`
  ${password("当前密码", true, "current_password")}${password("新密码")}
  <small>修改后，所有设备都需要重新登录。</small>
`, null, "修改密码"));

export function spaceForm(space = {}) {
  const colors = {blue:"蓝色", purple:"紫色", orange:"橙色", green:"绿色", pink:"粉色", teal:"青色"};
  return modal(space.id ? "编辑空间" : "新建空间", editor("space", html`
    <label>空间名称<input name="name" required maxlength="60" value="${space.name}"></label>
    <label>颜色<select name="color">${Object.entries(colors).map(([key,label]) => html`
      <option value="${key}" ${space.color===key?"selected":""}>${label}</option>`)}
    </select></label>
    <small>删除空间会保留助手和会话。</small>`,space.id));
}

export function confirmDelete(type, id) {
  const names = { space:"空间", chat:"对话和所有消息", bot:"助手及其记忆、文件和待办", routine:"定时任务和执行记录", page:"页面和分享链接" };
  return modal("确认删除", html`
    <form data-form="delete" data-type="${type}" data-id="${id}">
      <p>确定要删除此${names[type]}吗？此操作无法撤销。</p>
      ${errorBox}
      <footer>${button("close", "取消", "", "outline")}<button type="submit" class="destructive">确认删除</button></footer>
    </form>`);
}
