import { html, icon, when } from "./ui.js";
import { modal } from "./forms.js";

const translate = ctx => (cn, en) => ctx.state.settings.language === "en" ? en : cn;
const destination = (config, id) => {
  const host = config.targets.find(item => item.id === id)?.host;
  return [host || "—", id.slice(0, 8)].join(" · ");
};

function targets(config, t) {
  return html`<label>${t("接收地址", "Destination")}
    <select name="target" required>
      ${config.targets.map(item => html`<option value="${item.id}">${destination(config, item.id)}</option>`)}
    </select></label>`;
}

function setup(t) {
  return html`<p class="ic-note">${t("管理员可配置 OPENOTTER_WEBHOOK_URLS，允许向指定 HTTPS 服务发送消息。",
    "Admins can set OPENOTTER_WEBHOOK_URLS to enable delivery to approved HTTPS endpoints.")}</p>`;
}

function appsView(config, t, text) {
  return html`<details class="ic-block" ${!text && "open"}>
    <summary>${icon("code")} GitHub <span>${t("公开仓库", "Public repositories")}</span></summary>
    <form data-connect="github">
      <label>${t("仓库名称", "Repository")}
        <input name="repository" placeholder="owner/repository" required maxlength="201" autocapitalize="off">
      </label>
      <div class="ic-row"><small>${t("将向 GitHub 查询仓库信息。", "The repository name is sent to GitHub.")}</small>
        <button class="ic-main" type="submit">${t("查询", "Look up")}</button>
      </div>
    </form>
    <div data-repository></div>
  </details>
  <details class="ic-block" ${text && "open"}>
    <summary>${icon("send")} Webhook <span>${t("需手动审批", "Approval required")}</span></summary>
    ${config.targets.length ? html`<form data-connect="propose">
      ${targets(config, t)}
      <label>${t("凭据", "Credential")}<select name="secret_id"></select></label>
      <label>${t("标题", "Title")}<input name="title" value="OpenOtter" maxlength="100" required></label>
      <label>${t("正文", "Message")}<textarea name="input" rows="6" maxlength="12000" required>${text}</textarea></label>
      <small>${t("审批记录会保留正文。请勿在正文中粘贴令牌。", "Message text is retained in approval history. Keep credentials in the vault.")}</small>
      <button class="ic-main" type="submit">${t("提交审批", "Request approval")}</button>
    </form>` : setup(t)}
  </details>`;
}

function vaultView(config, secrets, t) {
  return html`<p class="ic-note">${t("每个令牌仅能用于指定地址。保存后无法查看原文，只有你批准发送时才会使用。",
    "Each write-only token is scoped to a destination and used only for deliveries you approve.")}</p>
    ${!config.targets.length ? setup(t) : !config.vault_ready ?
      html`<p class="ic-note">${t("管理员需先配置 OPENOTTER_VAULT_KEY 加密密钥。", "An administrator must set OPENOTTER_VAULT_KEY first.")}</p>` :
      html`<details class="ic-block" ${!secrets.length && "open"}>
        <summary>${icon("plus")} ${t("添加凭据", "Add credential")}</summary>
        <form data-connect="secret" autocomplete="off">
          <label>${t("名称", "Name")}<input name="name" maxlength="80" required></label>
          ${targets(config, t)}
          <label>Bearer Token<input name="token" type="password" maxlength="4096" autocomplete="new-password" required></label>
          <button type="submit" class="ic-main">${t("加密保存", "Encrypt and save")}</button>
        </form>
      </details>`}
    ${secrets.map(item => html`<div class="ic-row ic-block">
      <div>${item.name}<small>${destination(config, item.target)} · ${when(item.created_at)}</small></div>
      <button type="button" data-connect="remove" data-id="${item.id}">${t("删除", "Delete")}</button>
    </div>`)}`;
}

function approvalsView(config, approvals, t) {
  const labels = {
    pending: t("待审批", "Pending"), running: t("发送中", "Sending"),
    success: t("已发送", "Delivered"), failed: t("未送达", "Failed"), rejected: t("已拒绝", "Rejected")
  };
  return html`<p class="ic-note">${t("批准后会立即发送下方内容。请核对接收地址与正文，已发送的消息无法撤回。",
    "Approval sends the message immediately. Check the recipient and contents before sending.")}</p>
    ${!approvals.length && html`<div class="ic-block ic-none">${icon("history", 22)}
      ${t("暂无审批记录", "No requests yet")}</div>`}
    ${approvals.map((item, i) => html`<details class="ic-block" ${i === 0 && item.status === "pending" && "open"}>
      <summary>${item.title}<span class="ic-status-${item.status}">${labels[item.status]}</span></summary>
      <small>${when(item.created_at)} · ${destination(config, item.target)} · ${item.secret_name || t("无凭据", "No credential")}</small>
      <pre>${item.input}</pre>
      ${item.result && html`<small>${item.result}</small>`}
      ${item.status === "pending" && html`<div class="ic-row">
        <button type="button" data-connect="reject" data-id="${item.id}">${t("拒绝", "Reject")}</button>
        <button type="button" class="ic-main" data-connect="approve" data-id="${item.id}">${t("批准并发送", "Approve and send")}</button>
      </div>`}
    </details>`)}`;
}

export async function renderIntegrationTab(ctx, tab, container, text = "") {
  const t = translate(ctx);
  const root = document.createElement("section");
  root.className = "ic-area";
  root.textContent = t("正在加载…", "Loading…");
  container.replaceChildren(root);
  const redraw = () => renderIntegrationTab(ctx, tab, container, text);
  let config, items;
  try {
    [config, items] = await Promise.all([ctx.api("integrations"), ctx.api(tab === "approvals" ? "approvals" : "vault")]);
  } catch (err) {
    root.textContent = err.message;
    return;
  }
  const render = {apps: () => appsView(config, t, text), vault: () => vaultView(config, items, t),
    approvals: () => approvalsView(config, items, t)};
  root.innerHTML = html`${render[tab]()}<div class="ic-row">
      ${tab !== "apps" && html`<button type="button" data-connect="apps">${icon("plus")}${t("连接应用", "Connect apps")}</button>`}
      <button type="button" data-connect="refresh">${icon("refresh", 16)}${t("刷新", "Refresh")}</button>
    </div>
    <p class="ic-error" role="alert"></p>`;

  const webhook = root.querySelector("form[data-connect=propose]");
  if (webhook) {
    const update = () => {
      const target = webhook.elements.target.value;
      webhook.elements.secret_id.innerHTML = html`<option value="">${t("无凭据", "No credential")}</option>
        ${items.filter(item => item.target === target).map(item =>
          html`<option value="${item.id}">${item.name}</option>`)}`;
    };
    webhook.elements.target.addEventListener("change", update);
    update();
  }

  let page;
  async function run(action, el) {
    if (action === "refresh") return redraw();
    if (action === "apps") return ctx.integrations("apps");
    if (action === "remove") {
      if (!confirm(t("删除后，依赖此凭据的待审批请求将无法发送。确认删除？",
        "Delete this credential? Pending requests using it will stop working."))) return;
      await ctx.api("vault/" + el.dataset.id, "DELETE");
    } else if (action === "reject" || action === "approve") {
      await ctx.api("approvals/" + el.dataset.id + "/" + action, "POST", {});
    } else if (action === "save") {
      const saved = await ctx.api("pages", "POST", page);
      if (root.isConnected) ctx.navigate("pages/" + saved.id);
      return;
    } else {
      const data = Object.fromEntries(new FormData(el));
      if (action === "github") {
        const result = root.querySelector("[data-repository]");
        result.replaceChildren();
        const repo = await ctx.api("integrations/github", "POST", {repository: data.repository.trim()});
        const meta = [repo.language, repo.branch, "★ " + repo.stars, repo.updated].filter(Boolean).join(" · ");
        const body = [repo.description, meta, "https://github.com/" + repo.repository].filter(Boolean).join("\n\n");
        page = {title: repo.repository.slice(0, 100), content: body};
        result.innerHTML = html`<h3>${repo.repository}</h3><pre>${body}</pre>
          <button type="button" data-connect="save">${icon("page")}${t("保存为页面", "Save as page")}</button>`;
        return;
      }
      if (action === "propose") {
        data.secret_id = Number(data.secret_id) || null;
        await ctx.api("approvals", "POST", data);
        if (root.isConnected) ctx.integrations("approvals");
        return;
      }
      if (action === "secret") {
        await ctx.api("vault", "POST", data);
        el.reset();
      }
    }
    if (root.isConnected) await redraw();
  }

  async function dispatch(el) {
    if (root.hasAttribute("aria-busy")) return;
    const error = root.querySelector(".ic-error");
    error.textContent = "";
    root.setAttribute("aria-busy", "true");
    try {
      await run(el.dataset.connect, el);
    } catch (err) {
      error.textContent = err.message;
    } finally {
      root.removeAttribute("aria-busy");
    }
  }
  root.addEventListener("click", event => {
    const button = event.target.closest("button[data-connect]");
    if (button) dispatch(button);
  });
  root.addEventListener("submit", event => {
    event.preventDefault();
    event.stopPropagation();
    dispatch(event.target);
  });
}

export function openIntegrations(ctx, tab = "apps", text = "") {
  const t = translate(ctx);
  const tabs = {apps: t("应用", "Apps"), approvals: t("审批", "Approvals"), vault: t("保管库", "Vault")};
  if (!Object.hasOwn(tabs, tab)) tab = "apps";
  ctx.show(modal(t("连接应用", "Connect apps"), html`<div class="ic-tabs">
    ${Object.entries(tabs).map(([name, label]) => html`<button type="button" data-ctab="${name}"
      aria-pressed="${String(name === tab)}">${label}</button>`)}
    </div><div data-connector></div>`));
  for (const button of ctx.dialog.querySelectorAll("[data-ctab]")) {
    button.onclick = () => {
      const draft = ctx.dialog.querySelector("textarea[name=input]")?.value ?? text;
      openIntegrations(ctx, button.dataset.ctab, draft);
    };
  }
  return renderIntegrationTab(ctx, tab, ctx.dialog.querySelector("[data-connector]"), text);
}
