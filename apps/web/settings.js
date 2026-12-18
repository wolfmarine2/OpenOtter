import { html } from "./ui.js";
import { iconUrl } from "./settings-icons.js";
import { frame, translate, titles, view } from "./settings-views.js";
import { renderIntegrationTab } from "./integrations.js";

const media = matchMedia("(prefers-color-scheme: dark)");
const root = document.documentElement;
const resolvedTheme = theme => theme === "system" ? (media.matches ? "dark" : "light") : theme;

function applyPreferences(prefs) {
  root.lang = prefs.language || "zh-CN";
  root.dataset.themeChoice = prefs.theme || "system";
  root.dataset.theme = resolvedTheme(root.dataset.themeChoice);
  root.dataset.density = prefs.density || "comfortable";
  root.dataset.style = prefs.style || "original";
  // A zone saved on another device can be missing from this browser's tzdata.
  if (prefs.timezone && prefs.timezone !== "auto") {
    try { new Intl.DateTimeFormat("en", {timeZone:prefs.timezone}); }
    catch { prefs.timezone = "auto"; }
  }
  root.dataset.timezone = prefs.timezone || "auto";
  const favicon = document.querySelector('link[rel="icon"]');
  if (favicon) favicon.href = iconUrl(prefs.icon ?? 0);
}
media.addEventListener("change", () => {
  if (root.dataset.themeChoice === "system") root.dataset.theme = resolvedTheme("system");
});

function openSettings(ctx, initial = "general") {
  document.querySelector("#preferences")?.close();
  ctx.dialog.close();
  const dialog = document.createElement("dialog");
  dialog.id = "preferences";
  dialog.setAttribute("aria-labelledby", "preferences-title");
  document.body.append(dialog);
  const state = ctx.state;
  const t = (zh, en) => translate(state.settings)(zh, en);
  let tab = Object.hasOwn(titles,initial) ? initial : "general";
  let editing = false, busy = false, generation = 0, timer, preview;
  let release;
  const notify = message => {
    const slot = dialog.querySelector(".prefs-notice");
    if (!slot) return;
    clearTimeout(timer);
    slot.textContent = message;
    timer = setTimeout(() => { slot.textContent = ""; }, 4000);
  };

  function paintFrame() {
    dialog.innerHTML = frame(state.settings,tab);
    const active = dialog.querySelector('[aria-current="page"]');
    active.scrollIntoView({block:"nearest",inline:"nearest"});
  }

  async function display(reset = false) {
    const serial = ++generation;
    const pane = dialog.querySelector(".prefs-content");
    const top = reset ? 0 : pane.scrollTop;
    const valid = () => dialog.open && serial === generation;
    if (reset) pane.textContent = t("加载中…","Loading…");
    try {
      if (tab === "approvals" || tab === "vault") {
        const inner = document.createElement("div");
        pane.replaceChildren(inner);
        await renderIntegrationTab({...ctx, notify, integrations(...args) {
          dialog.close();
          return ctx.integrations(...args);
        }},tab,inner);
      } else {
        const data = ["devices","organization","usage"].includes(tab) ? await ctx.api(tab) : release;
        if (!valid()) return;
        pane.innerHTML = view(state,tab,data,editing,t);
        if (editing && tab === "general") pane.querySelector("input")?.focus({preventScroll:true});
      }
      if (valid()) pane.scrollTop = top;
    } catch(error) {
      if (valid()) pane.innerHTML = html`<p>${error.message}</p><button type="button" data-intent="retry">${t("重试","Retry")}</button>`;
    }
  }

  async function perform(fn) {
    if (busy || !dialog.open) return;
    busy = true;
    dialog.setAttribute("aria-busy","true");
    try { await fn(); }
    catch(error) {
      if(dialog.open) {
        notify(error.message);
        for (const input of dialog.querySelectorAll("input[data-pref],select[data-pref]")) {
          const key = input.dataset.pref;
          const value = key === "assignment" ?
            state.bots.find(b => b.id === Number(input.dataset.id))?.space_id || "" : state.settings[key];
          if (input.type === "checkbox") input.checked = value;
          else input.value = value;
          if (key === "rate") input.nextElementSibling.textContent = value + "×";
        }
      } else ctx.notify(error.message);
    } finally {
      busy = false;
      dialog.removeAttribute("aria-busy");
    }
  }

  async function update(changes) {
    if (changes.notifications) {
      if (!("Notification" in window) || await Notification.requestPermission() !== "granted") {
        throw new Error(t("请先允许此网站发送通知。","Allow notifications for this site first."));
      }
    }
    if (!dialog.open) return;
    // Preserve unsubmitted account edits when changing language or appearance.
    const account = editing && !Object.hasOwn(changes,"display_name") ?
      dialog.querySelector("form[data-editor=account]") : null;
    const draft = account && new FormData(account);
    const prefs = await ctx.api("settings","PATCH",changes);
    state.settings = prefs;
    editing = Boolean(draft);
    applyPreferences(prefs);
    ctx.refreshSettings();
    if (!dialog.open) return;
    const top = dialog.querySelector(".prefs-content").scrollTop;
    if (changes.language) paintFrame();
    await display();
    if (draft) {
      const form = dialog.querySelector("form[data-editor=account]");
      if (form) for (const [key,value] of draft) form.elements.namedItem(key).value = value;
    }
    dialog.querySelector(".prefs-content").scrollTop = top;
  }

  async function syncSpaces() {
    state.spaces = await ctx.api("spaces");
    for (const b of state.bots) {
      const space = state.spaces.find(s => s.bot_ids.includes(b.id));
      b.space_id = space?.id ?? null;
      b.space_color = space?.color;
      b.space_index = space ? space.bot_ids.indexOf(b.id) :
        state.bots.filter(other => !state.spaces.some(s => s.bot_ids.includes(other.id))).indexOf(b);
    }
    ctx.refreshSettings();
    if (dialog.open) await display();
  }

  function change(control) {
    const key = control.dataset.pref;
    const value = control.type === "checkbox" ? control.checked :
      ["icon","rate"].includes(key) ? Number(control.value) : control.value;
    if (key === "assignment") {
      return perform(async () => {
        await ctx.api("bots/"+control.dataset.id+"/space","PUT",{space_id:Number(value)||null});
        await syncSpaces();
      });
    }
    return perform(() => update({[key]:value}));
  }

  function speak() {
    const p = state.settings;
    speechSynthesis.cancel();
    preview = new SpeechSynthesisUtterance(t("你好，我是你的 OpenOtter 助手。","Hello, I'm your OpenOtter assistant."));
    const voice = speechSynthesis.getVoices().find(v => v.name === p.voice);
    if (voice) preview.voice = voice;
    preview.lang = voice?.lang || p.language;
    preview.rate = p.rate;
    preview.onerror = event => {
      if (!["canceled","interrupted"].includes(event.error)) notify(t("此设备暂时无法朗读。","Speech unavailable on this device."));
    };
    preview.onend = () => { preview = null; };
    speechSynthesis.speak(preview);
  }

  async function intent(action,id) {
    switch(action) {
      case "edit": editing = true; return display();
      case "cancel": editing = false; return display();
      case "retry": return display(true);
      case "password": case "logout": case "bot":
        dialog.close();
        return ctx.handleClick({dataset:{action,id}});
      case "admin": dialog.close(); return ctx.navigate("admin");
      case "speak": return speak();
      case "clear": {
        const area = dialog.querySelector("textarea[name=memory]");
        area.value = "";
        area.focus();
        return;
      }
      case "updates":
        release = await ctx.api("updates");
        return display();
      case "reload": location.reload(); return;
      case "accept":
        await ctx.api("organization/"+id+"/accept","POST",{});
        return display();
      case "delete-space":
        if (!confirm(t("删除空间并保留助手和对话？","Delete this space and keep its bots and chats?"))) return;
        await ctx.api("spaces/"+id,"DELETE");
        return syncSpaces();
      case "delete-org": case "remove-member": case "revoke": {
        const questions = {
          "delete-org":t("解散组织并移除所有成员？","Delete this organization and remove all members?"),
          "remove-member":t("确认移除成员或退出此组织？","Remove this membership or invitation?"),
          revoke:t("让此设备退出登录？","Sign out this device?")
        };
        if(!confirm(questions[action])) return;
        await ctx.api((action === "revoke" ? "devices/" : "organization/")+id,"DELETE");
        return display();
      }
    }
  }

  // Workspace shortcuts must not open another dialog over this editor.
  dialog.addEventListener("keydown", e => e.stopPropagation());
  dialog.addEventListener("click", event => {
    const button = event.target.closest("button");
    if (!button) {
      if (event.target === dialog) {
        const box = dialog.getBoundingClientRect();
        if (event.clientX < box.left || event.clientX > box.right || event.clientY < box.top || event.clientY > box.bottom) dialog.close();
      }
      return;
    }
    const {tab:next,intent:op,id,pref} = button.dataset;
    if (op === "close") return dialog.close();
    if (busy) return;
    if (next && next!==tab) {
      tab = next;
      editing = false;
      paintFrame();
      dialog.querySelector('[aria-current="page"]').focus({preventScroll:true});
      display(true);
    } else if (op) perform(() => intent(op,id));
    else if (pref) change(button);
  });

  dialog.addEventListener("change", e => {
    if (e.target.matches("select[data-pref],input[data-pref]")) change(e.target);
  });
  dialog.addEventListener("input", e => {
    if (e.target.dataset.pref === "rate") e.target.nextElementSibling.textContent = e.target.value + "×";
  });

  dialog.addEventListener("submit", e => {
    const form = e.target;
    const {editor,id} = form.dataset;
    if (!editor) return;
    e.preventDefault();
    e.stopPropagation();
    const data = Object.fromEntries(new FormData(form));
    perform(async () => {
      switch(editor) {
        case "account": case "memory": await update(data); break;
        case "space":
          await ctx.api("spaces"+(id?"/"+id:""),id?"PUT":"POST",data);
          await syncSpaces();
          break;
        case "device": await ctx.api("devices/"+id,"PATCH",data); await display(); break;
        case "organization":
          await ctx.api("organization"+(id?"/"+id:""),id?"PATCH":"POST",data);
          await display();
          break;
        case "invite": await ctx.api("organization/"+id+"/members","POST",data); await display(); break;
      }
      notify(t("已保存","Saved"));
    });
  });

  const voicesChanged = () => { if (dialog.open && tab === "voice" && !busy) display(); };
  window.speechSynthesis?.addEventListener("voiceschanged",voicesChanged);
  dialog.addEventListener("close",() => {
    clearTimeout(timer);
    window.speechSynthesis?.removeEventListener("voiceschanged",voicesChanged);
    if (preview) speechSynthesis.cancel();
    dialog.remove();
  }, {once:true});
  paintFrame();
  dialog.showModal();
  dialog.querySelector('[aria-current="page"]').scrollIntoView({block:"nearest",inline:"nearest"});
  return display(true);
}

export { applyPreferences, openSettings };
