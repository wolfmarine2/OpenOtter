import { html } from "./ui.js";

// Keep untrusted text out of HTML and link attributes by construction. A small
// Markdown subset is preferable to interpreting model-supplied HTML or images.
function inline(line) {
  const out = [];
  const tokens = /\x60([^\x60]+)\x60|\*\*([^*\n]+)\*\*|~~([^~\n]+)~~|\*([^*\n]+)\*|\[([^\]\n]{1,500})\]\((https?:\/\/[^\s()<>"']{1,2048})\)/gi;
  let start = 0;
  for (const match of line.matchAll(tokens)) {
    const [raw, code, bold, strike, italic, label, link] = match;
    out.push(line.slice(start, match.index));
    if (code) out.push(html`<code>${code}</code>`);
    else if (bold) out.push(html`<strong>${bold}</strong>`);
    else if (strike) out.push(html`<del>${strike}</del>`);
    else if (italic) out.push(html`<em>${italic}</em>`);
    else if (link) {
      try {
        const url = new URL(link);
        if (url.username || url.password) throw new Error("credentials");
        out.push(html`<a target="_blank" rel="noopener noreferrer nofollow" href="${url.href}">${label}</a>`);
      } catch {
        out.push(raw);
      }
    }
    start = match.index + raw.length;
  }
  return [...out, line.slice(start)];
}

function cells(line) {
  return line.trim().replace(/^\||\|$/g, "").split("|").map(cell => cell.trim());
}

export function markdown(source) {
  const lines = source.replace(/\r\n?/g, "\n").split("\n");
  const out = [];
  let list, ordered;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const item = line.match(/^\s*(?:(\d{1,6})[.)]|[-+*])\s+(.+)$/);
    if (item) {
      if (!list || ordered !== Boolean(item[1])) {
        ordered = Boolean(item[1]);
        list = [];
        out.push({ordered, start: Number(item[1]), list});
      }
      list.push(html`<li>${inline(item[2])}</li>`);
      continue;
    }
    list = null;
    if (!line.trim()) continue;
    const fence = line.match(/^\s*\x60{3,}([^ \t]*)/);
    const heading = line.match(/^ {0,3}(#{1,6})\s+(.+)/);
    if (fence) {
      const code = [];
      while (++i < lines.length && !/^\s*\x60{3,}\s*$/.test(lines[i])) code.push(lines[i]);
      out.push(html`<div class="ot-code"><div>${fence[1].slice(0, 32)}
        <button type="button" data-action="copy-code">Copy</button></div><pre><code>${code.join("\n")}</code></pre></div>`);
    } else if (heading) {
      out.push(html`<h3 class="ot-h${heading[1].length}">${inline(heading[2])}</h3>`);
    } else if (/^>\s?/.test(line)) {
      out.push(html`<blockquote>${inline(line.replace(/^>\s?/, ""))}</blockquote>`);
    } else if (/^(-{3,}|\*{3,}|_{3,})$/.test(line.trim())) {
      out.push(html`<hr>`);
    } else if (line.includes("|") && lines[i+1]?.includes("|") && cells(lines[i+1]).every(c => /^:?-{3,}:?$/.test(c))) {
      const columns = cells(line);
      const rows = [];
      i++;
      while (lines[i+1]?.includes("|")) {
        rows.push(html`<tr>${cells(lines[++i]).map(c => html`<td>${inline(c)}</td>`)}</tr>`);
      }
      out.push(html`<div class="ot-table"><table><thead><tr>${columns.map(c => html`<th>${inline(c)}</th>`)}</tr></thead><tbody>${rows}</tbody></table></div>`);
    } else {
      out.push(html`<p>${inline(line)}</p>`);
    }
  }
  return out.map(block => !block.list ? block : block.ordered
    ? html`<ol start="${block.start}">${block.list}</ol>`
    : html`<ul>${block.list}</ul>`);
}
