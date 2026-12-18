import {html, icon, errorBox, when, byId} from "./ui.js";
import {modal} from "./forms.js";

const t=(zh,en)=>document.documentElement.lang==="en" ? en : zh;
const bytes=text=>new TextEncoder().encode(text).length;

// Only interpret a small set of read-only operations against the records fetched
// for this bot. No current directory, subprocess, interpolation, or network IO.
function command(line,files) {
  const [name,...args]=line.trim().split(/\s+/);
  switch(name) {
    case "help": return "pwd · ls · cat FILE · head FILE · tail FILE · wc FILE · grep WORD FILE · clear";
    case "pwd": return "/files";
    case "ls": return files.map(f=>f.name).join("\n") || t("空文件夹","Empty folder");
    case "cat": case "head": case "tail": case "wc": case "grep": break;
    default: return t("不支持此命令。输入 help 查看可用命令。","Unknown command. Try help.");
  }
  const pattern=name==="grep" ? args.shift() : null;
  const path=args.join(" ").replace(/^\/files\//,"");
  const file=files.find(f=>f.name===path);
  if (!file) return t("找不到文件","File not found");
  const text=file.content;
  const lines=text.split("\n");
  if (lines.at(-1)==="") lines.pop();
  switch(name) {
    case "cat": return text;
    case "head": return lines.slice(0,10).join("\n");
    case "tail": return lines.slice(-10).join("\n");
    case "grep": return lines.filter(line=>line.includes(pattern)).join("\n");
    case "wc": return [lines.length,text.match(/\S+/g)?.length || 0,bytes(text),file.name].join("  ");
  }
}

export async function computer(ctx,bot=ctx.state.bot) {
  if (!bot) return ctx.notify(t("请先选择助手","Please select an assistant"));
  const endpoint="bots/"+bot.id+"/files";
  ctx.show(modal(bot.name+" · "+t("电脑","Computer"),html`
    <div class="bot-files">
      <div class="files-toolbar">
        <button type="button" class="secondary" data-mode="new">${icon("plus",16)}${t("新建文件","New file")}</button>
        <button type="button" class="outline" data-mode="upload">${icon("page",16)}${t("导入","Import")}</button>
        <input type="file" hidden accept="text/*,.md,.json,.csv,.toml,.yaml,.yml,.rs,.py,.js">
        <button type="button" class="outline" data-mode="terminal">${icon("code",16)}${t("终端","Terminal")}</button>
      </div>
      <small>${t("文件保存在服务器中的助手专属空间。每个文件最多 64 KiB，最多 20 个文件。","Files are stored in this assistant’s private server space. Up to 20 text files, 64 KiB each.")}</small>
      <div class="files-grid">
        <nav aria-label="${t("文件","Files")}"></nav>
        <div class="files-pane"></div>
      </div>
      ${errorBox}
    </div>`));
  const root=ctx.dialog.querySelector(".bot-files");
  const nav=root.querySelector("nav");
  const pane=root.querySelector(".files-pane");
  const upload=root.querySelector("input[type=file]");
  const alert=root.querySelector(".error");
  const files=await ctx.api(endpoint);
  if (!root.isConnected) return;

  function renderNav(selected) {
    nav.innerHTML=html`${files.length ? files.map(file=>html`
      <button type="button" data-file="${file.id}" ${file.id===selected && html`aria-current="true"`}>
        <strong>${file.name}</strong>
        <small>${file.pinned ? t("模型可读 · ","Shared · ") : ""}${bytes(file.content)} B</small>
      </button>`) : html`<small>${t("还没有文件","No files yet")}</small>`}`;
  }

  function edit(file={}) {
    renderNav(file.id);
    alert.textContent="";
    pane.innerHTML=html`<form>
      <label>${t("文件名","File name")}
        <input name="name" required maxlength="120" placeholder="notes.md" value="${file.name}">
      </label>
      <textarea name="content" aria-label="${t("文本内容","Content")}" spellcheck="false" rows="10" placeholder="${t("写下要保存的资料…","Enter text…")}">${file.content}</textarea>
      ${file.updated_at && html`<small>${t("上次保存","Saved")} · ${when(file.updated_at)}</small>`}
      <label class="switch"><input type="checkbox" name="pinned" ${file.pinned && "checked"}> ${t("允许模型读取","Share with the model")}</label>
      <small>${t("勾选后，文件内容会发送给此助手使用的模型，供聊天和例行任务参考。共享文件总计不超过 32 KiB。","Checked files are sent to this assistant’s model for chats and routines. Shared content is limited to 32 KiB in total.")}</small>
      <footer>
        ${file.id && html`<button type="button" data-mode="delete" class="danger push">${t("删除","Delete")}</button>
          <button type="button" data-mode="download" class="outline">${icon("download",16)}${t("下载","Download")}</button>`}
        <button type="submit" class="primary">${t("保存","Save")}</button>
      </footer>
    </form>`;
    const form=pane.querySelector("form");
    // The HTML textarea parser drops an initial newline. Restore the original.
    form.elements.content.value=file.content || "";
    form.addEventListener("submit",e=>{
      e.preventDefault();
      e.stopPropagation();
      save(false);
    });
    form.querySelector('[data-mode="delete"]')?.addEventListener("click",()=>{
      if (confirm(t("确定删除此文件？","Delete this file?"))) save(true);
    });
    form.querySelector('[data-mode="download"]')?.addEventListener("click",()=>{
      const url=URL.createObjectURL(new Blob([file.content],{type:"text/plain;charset=utf-8"}));
      const link=document.createElement("a");
      link.download=file.name;
      link.href=url;
      link.click();
      setTimeout(()=>URL.revokeObjectURL(url),3000);
    });

    async function save(remove) {
      if (root.hasAttribute("aria-busy")) return;
      const data={name:form.elements.name.value.trim(),content:form.elements.content.value,pinned:form.elements.pinned.checked};
      alert.textContent="";
      root.setAttribute("aria-busy","true");
      root.inert=true;
      try {
        const result=await ctx.api(file.id ? endpoint+"/"+file.id : endpoint,
          remove ? "DELETE" : file.id ? "PUT" : "POST", remove ? undefined : data);
        if (!root.isConnected) return;
        if (file.id) files.splice(files.findIndex(f=>f.id===file.id),1);
        if (!remove) files.push(result);
        files.sort((a,b)=>a.name.localeCompare(b.name));
        edit(remove ? files[0] : result);
        ctx.notify(remove ? t("已删除","Deleted") : t("已保存","Saved"));
      } catch(e) {
        alert.textContent=e.message;
      } finally {
        root.removeAttribute("aria-busy");
        root.inert=false;
      }
    }
  }

  function terminal() {
    renderNav(null);
    alert.textContent="";
    pane.innerHTML=html`<form class="files-terminal">
      <small>${t("只读工具，仅可访问上方文件，不会执行主机命令。","Read-only tools for these files. Host commands cannot be executed.")}</small>
      <pre role="log" tabindex="0"></pre>
      <label><span>$</span><input type="text" name="command" autocomplete="off" spellcheck="false" maxlength="320" aria-label="${t("命令","Command")}" placeholder="help"></label>
    </form>`;
    const form=pane.querySelector("form");
    const input=form.elements.command;
    const output=pane.querySelector("pre");
    output.textContent=command("help",files)+"\n\n$ ls\n"+command("ls",files);
    form.addEventListener("submit",e=>{
      e.preventDefault();
      e.stopPropagation();
      const line=input.value.trim();
      if (!line) return;
      output.textContent=line==="clear" ? "" : (output.textContent+"\n$ "+line+"\n"+command(line,files)).slice(-120000);
      output.scrollTop=output.scrollHeight;
      input.value="";
    });
    input.focus();
  }

  root.querySelector('[data-mode="new"]').addEventListener("click",()=>{
    edit();
    pane.querySelector("input").focus();
  });
  root.querySelector('[data-mode="upload"]').addEventListener("click",()=>upload.click());
  root.querySelector('[data-mode="terminal"]').addEventListener("click",terminal);
  nav.addEventListener("click",e=>{
    const item=e.target.closest("button[data-file]");
    if (item) edit(byId(files,Number(item.dataset.file)));
  });
  upload.addEventListener("change",async()=>{
    const file=upload.files[0];
    upload.value="";
    if (!file) return;
    if (file.size>65536) {
      alert.textContent=t("文件超过 64 KiB","File exceeds 64 KiB.");
      return;
    }
    try {
      const content=new TextDecoder("utf-8",{fatal:true}).decode(await file.arrayBuffer());
      if (content.includes("\0")) throw new Error();
      edit({name:file.name,content});
      ctx.notify(t("已载入，请确认后保存","Imported for review. Save to store it."));
    } catch {
      alert.textContent=t("请选择 UTF-8 文本文件","Choose a UTF-8 text file.");
    }
  });
  edit(files[0]);
}
