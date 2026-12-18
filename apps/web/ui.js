// Only template literals are markup. Values from the API, routes, and form
// fields always become text, including inside quoted HTML attributes.
class Markup {
  constructor(value) { this.value = value; }
  toString() { return this.value; }
}
const entities = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
function escape(value) {
  if (value instanceof Markup) return value.value;
  if (Array.isArray(value)) return value.map(escape).join("");
  if (value == null || value === false) return "";
  return String(value).replace(/[&<>"']/g, c => entities[c]);
}
export function html(parts, ...values) {
  return new Markup(parts.reduce((out, p, i) => out + escape(values[i - 1]) + p, ""));
}

const paths = {
  user: "M8 7a4 4 0 1 1 8 0a4 4 0 1 1-8 0M4 21v-2a6 5 0 0 1 6-5h4a6 5 0 0 1 6 5v2",
  lock: "M7 10V7a5 5 0 1 1 10 0v3M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2M12 14v3",
  eye: "M2 12Q12-4 22 12Q12 28 2 12z M9 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0",
  hidden: "M3 3l18 18M5 8q-2 2-3 4q6 10 14 6M9 5q7-2 13 7l-3 4M9 10a3 3 0 0 0 4 5",
  arrow: "M4 12H20M14 6l6 6-6 6",
  plus: "M5 12h14M12 5v14",
  close: "M5 5l14 14M19 5L5 19",
  bot: "M5 7h14q2 0 2 2v9q0 2-2 2H5q-2 0-2-2V9q0-2 2-2M12 7V3H9M8 12v3M16 12v3M1 12v3M23 12v3",
  clock: "M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0M12 6v6l4 2",
  page: "M5 4q0-2 2-2h7l5 5v13q0 2-2 2H7q-2 0-2-2zM14 2v5h5M9 12h6M9 16h5",
  users: "M6 8a4 4 0 1 0 8 0a4 4 0 1 0-8 0M3 20v-1q0-4 5-4h4q5 0 5 4v1M17 5q5 3 0 6M19 15q3 1 3 5",
  chat: "M5 4h14q2 0 2 2v10q0 2-2 2H9l-6 4V6q0-2 2-2z",
  search: "M3 10a7 7 0 1 0 14 0a7 7 0 1 0-14 0M15 15l6 6",
  menu: "M3 6h18M3 12h18M3 18h18",
  more: "M5 11a1 1 0 1 0 0 2a1 1 0 1 0 0-2M12 11a1 1 0 1 0 0 2a1 1 0 1 0 0-2M19 11a1 1 0 1 0 0 2a1 1 0 1 0 0-2",
  play: "M6 4l14 8-14 8z",
  trash: "M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7M14 10v7",
  edit: "M5 14L16 3q1-1 2 0l3 3q1 1 0 2L10 19l-7 2zM14 5l5 5",
  share: "M3 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0M15 5a3 3 0 1 0 6 0a3 3 0 1 0-6 0M15 19a3 3 0 1 0 6 0a3 3 0 1 0-6 0M9 10l6-4M9 14l6 4",
  copy: "M10 8h9q2 0 2 2v9q0 2-2 2h-9q-2 0-2-2v-9q0-2 2-2M15 5q0-2-2-2H5q-2 0-2 2v8q0 2 2 2",
  send: "M5 11l7-7 7 7M12 5v15",
  pencil: "M4 16l12-12q1-1 2 0l2 2q1 1 0 2L8 20H4zM14 6l4 4M13 20h8",
  code: "M7 6l-6 6 6 6M17 6l6 6-6 6M14 3l-4 18",
  compass: "M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0M8 16l2-6 6-2-2 6z",
  logout: "M10 3H5q-2 0-2 2v14q0 2 2 2h5M9 12h12M16 7l5 5-5 5",
  history: "M3 4v6h6M3 10a9 9 0 1 1 1 7M12 7v5l3 2",
  refresh: "M3 4v6h6M3 10a9 9 0 0 1 16-3M21 20v-6h-6M21 14a9 9 0 0 1-16 3",
  download: "M12 3v12M7 10l5 5 5-5M4 15v5h16v-5",
  speaker: "M4 9H8L14 4V20L8 15H4ZM17 8Q21 12 17 16M20 5Q26 12 20 19",
  stop: "M5 5H19V19H5Z"
};
export const icon = (name, size = 18) => html`<svg width="${size}" height="${size}" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round"><path d="${paths[name]}"/></svg>`;
export const brand = html`<div class="brand"><img alt="" src="/icon.svg" width="36" height="36">OpenOtter</div>`;
export const button = (action, label, symbol, variant = "subtle", id = "") => html`
  <button type="button" data-action="${action}" data-id="${id}" class="${variant}" title="${label}" aria-label="${label}">
    ${symbol && icon(symbol)}${variant.includes("icon") ? "" : label}
  </button>`;
export const role = user => user.role === "superadmin" ? "超级管理员" : "普通用户";
export const avatar = (name, id = 0) => html`<span aria-hidden="true" class="avatar tone-${id % 5}">${Array.from(name)[0]}</span>`;
export const ok = text => html`<span class="tag live">${text}</span>`;
export const muted = text => html`<span class="tag">${text}</span>`;
export const errorBox = html`<p role="alert" class="error"></p>`;
let timeZone;
export function setTimezone(zone) {
  timeZone = zone === "auto" ? undefined : zone;
}
export function when(seconds) {
  const date = new Date(seconds * 1000);
  return date.toLocaleString(document.documentElement.lang, {timeZone, dateStyle: "medium", timeStyle: "short"});
}
export const shareUrl = page => location.origin + "/share/" + encodeURIComponent(page.share_id);
export const byId = (items, id) => items?.find(item => item.id === id);
