import { html } from "./ui.js";

const outlines = {
  general: "M10 3Q12 1 14 3L15 5L18 5Q20 5 20 8L20 9L22 11V13L20 15L20 16Q20 19 18 19L15 19L14 21Q12 23 10 21L9 19L6 19Q4 19 4 16L4 15L2 13V11L4 9V8Q4 5 6 5H9ZM8.5 12a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0-7 0",
  models: "M7 4H17Q20 4 20 7V17Q20 20 17 20H7Q4 20 4 17V7Q4 4 7 4M8 8H16V16H8ZM8 2V4M12 2V4M16 2V4M8 20V22M12 20V22M16 20V22M2 8H4M2 12H4M2 16H4M20 8H22M20 12H22M20 16H22",
  approvals: "M12 2L20 6V13Q20 19 12 22Q4 19 4 13V6ZM9 12L11 14L15 10",
  vault: "M11 8a5.5 5.5 0 1 1 4 5L12 16H9V19H6V22H2V17L11 8ZM16.5 7h.2",
  devices: "M4 3H20Q22 3 22 5V16Q22 18 20 18H4Q2 18 2 16V5Q2 3 4 3M12 18V22M8 22H16",
  organization: "M2 21V11Q2 10 3 10H6M6 21V4Q6 2 8 2H16Q18 2 18 4V21M18 7H21Q22 7 22 8V21M10 21V16H14V21M10 6H14M10 9H14M10 12H14",
  spaces: "M2 7L12 2L22 7L12 12ZM2 12L12 17L22 12M2 17L12 22L22 17",
  memory: "M12 5C12 0 5 1 6 6C2 6 2 10 4 12C0 14 3 19 6 18C6 23 12 23 12 19ZM12 5C12 0 19 1 18 6C22 6 22 10 20 12C24 14 21 19 18 18C18 23 12 23 12 19M9 8Q12 8 12 5M15 8Q12 8 12 5M9 16Q9 13 6 13M15 16Q15 13 18 13",
  voice: "M2 8H6L12 4V20L6 16H2ZM16 8Q20 12 16 16M19 5Q25 12 19 19",
  usage: "M3 18A10 10 0 1 1 21 18M12 14L17 9M11 14A1 1 0 1 0 13 14A1 1 0 1 0 11 14",
  labs: "M8 2H16M10 2V9L4 19Q3 22 6 22H18Q21 22 20 19L14 9V2M7 15H17",
  updates: "M6 17A5 5 0 0 1 6 7A7 7 0 0 1 19 9A4 4 0 0 1 18 17M12 11V22M8 18L12 22L16 18",
  expand: "M7 9L12 4L17 9M7 15L12 20L17 15",
  down: "M5 9L12 16L19 9"
};

function glyph(name, size = 20) {
  return html`<svg aria-hidden="true" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="${outlines[name]}"/></svg>`;
}

// The favicon and selector share an original set of scalable illustrations.
const accents = [
  "",
  '<path fill="#25242b" stroke="#fff" stroke-width="1.4" d="M13 24h17l-1 9q-6 6-13 0ZM34 24h17l-3 9q-7 6-13 0Z"/><path d="M30 26h4M20 27l-2 3M41 27l-2 3" stroke="#fff" stroke-width="2"/>',
  '<path fill="none" stroke="#cac6c1" stroke-width="4" d="M9 32C7 0 57 0 55 32"/><path d="M12 28v9M52 28v9" stroke="#292725" stroke-linecap="round" stroke-width="10"/><path d="M9 28v8M55 28v8" stroke="#b5aaa1" stroke-linecap="round" stroke-width="5"/>',
  '<circle cx="32" cy="6" r="5" fill="#f7e7d2"/><path fill="#c5ad99" d="M12 20Q32-11 52 20Z"/><path d="M13 19Q32 14 51 19" fill="none" stroke="#f8eadb" stroke-width="7" stroke-linecap="round"/>',
  '<path fill="#fbf3eb" d="M14 19Q17 8 30 6Q38 5 42 8Q48 7 50 15Q56 17 60 21L38 18Q24 19 14 19Z"/><path d="M32 7Q26 10 26 18M38 18Q50 14 55 18" fill="none" stroke="#dccdc4"/>',
  '<path fill="#202229" d="M26 45h12l-4 6 3 9-5 4-5-4 3-9Z"/>',
  '<path fill="#d33420" d="M22 43l10 4 10-4q4 5 0 12l-10-5-10 5q-4-4 0-12"/><circle cx="32" cy="49" r="3" fill="#fd6250"/>',
  '<path fill="none" d="M16 43Q30 50 47 43M22 46L20 60" stroke="#ffedcf" stroke-width="8" stroke-linecap="round"/><path d="M14 43Q32 50 49 43M22 46L20 60" stroke="#d4ae83" stroke-width="6" stroke-dasharray="1.6 2" fill="none"/>',
  '<path fill="#ffe572" d="M48 7l3 5 6 1-4 4 1 7-6-3-6 3 1-7-4-4 6-1Z"/>',
  '<path fill="#87d74c" d="M32 11Q19 13 22 2Q30 1 32 11Q35 0 44 3Q41 13 32 11"/>',
  '<circle cx="32" cy="16" r="4.5" fill="#b7ecff"/><path fill="#f7f1dc" d="M6 24Q14-2 33 6Q50 4 58 24Q32 15 6 24"/><path fill="#268ddd" d="M8 20Q31 11 56 20L58 26Q32 19 6 26Z"/>',
  '<path fill="#ffd84f" stroke="#ed982d" stroke-width="1.3" d="M17 18L13 5L24 11L32 2L40 11L51 5L47 18Z"/><circle fill="#f2653e" cx="32" cy="11" r="2.5"/>'
];

function iconUrl(index) {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
    <defs><radialGradient id="fur" cx=".48" cy=".37" r=".7"><stop stop-color="#ffad3a"/><stop offset=".6" stop-color="#fc7907"/><stop offset="1" stop-color="#a63800"/></radialGradient>
    <linearGradient id="paw" x2=".6" y2=".8"><stop stop-color="#ffab42"/><stop offset="1" stop-color="#ed6200"/></linearGradient></defs>
    <rect width="64" height="64" rx="15" fill="#101010"/>
    <path fill="url(#fur)" d="M8 64Q0 62 6 52Q10 44 11 35Q11 9 32 9Q53 9 53 35Q54 44 59 52Q66 63 55 64"/>
    <path fill="url(#paw)" d="M5 50C17 47 23 59 13 64C4 64 1 58 5 50M59 50C47 47 41 59 51 64C60 64 63 58 59 50"/>
    <g fill="#211b19"><ellipse cx="25.5" cy="30" rx="3.1" ry="5.5"/><ellipse cx="38.5" cy="30" rx="3.1" ry="5.5"/></g>
    <g fill="#fff9" opacity=".9"><circle cx="25" cy="28" r=".95"/><circle cx="38" cy="28" r=".95"/></g>
    ${accents[index] || ""}
  </svg>`;
  return "data:image/svg+xml;charset=UTF-8," + encodeURIComponent(svg);
}

function styleMark(style) {
  if (style === "otter") return html`<img width="26" height="26" src="${iconUrl(0)}" alt="">`;
  return html`<svg width="28" height="28" viewBox="0 0 32 32" aria-hidden="true">
    <path fill="${style === "mono" ? "currentColor" : "#ff7916"}" d="M14 3Q16 5 18 3Q25-1 25 8Q25 10 28 12Q33 16 28 20Q25 21 25 24Q25 31 19 29Q16 27 13 29Q6 31 7 23Q7 21 4 20Q-2 16 4 12Q7 11 7 8Q7-1 14 3"/>
    <path d="M13 13v6M19 13v6" stroke="${style === "mono" ? "var(--bg)" : "white"}" stroke-width="2.2" stroke-linecap="round"/>
  </svg>`;
}

export { glyph, iconUrl, styleMark };
