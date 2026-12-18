// Each recording is a single, explicitly requested utterance. The browser's
// speech service can run remotely, so ask before handing it microphone data.
let recording, active;
const recognition = () => window.SpeechRecognition || window.webkitSpeechRecognition;
const language = prefs => prefs.language === "en" ? "en-US" : "zh-CN";
const tr = (zh, en) => document.documentElement.lang === "en" ? en : zh;

export function stopVoice() {
  if (recording) {
    const old = recording;
    recording = null;
    old.engine.abort();
    old.button.removeAttribute("aria-pressed");
  }
  if (active) {
    active.button?.removeAttribute("aria-pressed");
    active = null;
    speechSynthesis.cancel();
  }
}

export function read(text, ctx, button) {
  const toggleOff = button && button === active?.button;
  stopVoice();
  if (toggleOff) return;
  if (!window.speechSynthesis || !window.SpeechSynthesisUtterance) {
    return ctx.notify(tr("浏览器不支持朗读。", "Speech synthesis is unavailable."));
  }
  const prefs = ctx.state.settings;
  const voice = speechSynthesis.getVoices().find(v => v.voiceURI === prefs.voice || v.name === prefs.voice);
  const chunks = text.replace(/[\x60*#]/g, "").match(/[^。！？.!?\n]{1,160}[。！？.!?\n]?|[。！？.!?\n]+/gu) || [];
  if (!chunks.length) return;
  const session = {button};
  active = session;
  button?.setAttribute("aria-pressed", "true");
  let index = 0;
  function advance() {
    if (active !== session) return;
    if (index >= chunks.length) return stopVoice();
    const part = new SpeechSynthesisUtterance(chunks[index++]);
    part.rate = Number(prefs.rate) || 1;
    part.lang = voice?.lang || language(prefs);
    if (voice) part.voice = voice;
    part.onend = advance;
    part.onerror = () => {
      if (active !== session) return;
      stopVoice();
      ctx.notify(tr("朗读失败，请在语音设置中选择可用声音。", "Choose an available voice in settings."));
    };
    speechSynthesis.speak(part);
  }
  advance();
}

export function listen(ctx, button, input, handsFree, complete) {
  if (recording) return stopVoice();
  const Engine = recognition();
  if (!Engine) return ctx.notify(tr("当前浏览器不支持语音识别，请使用系统听写。", "Use system dictation. Speech recognition is unavailable."));
  if (!window.isSecureContext) return ctx.notify(tr("语音输入需要 HTTPS 或本机连接。", "Use HTTPS or localhost for speech input."));
  const notice = handsFree
    ? tr("语音对话会在说完后发送识别文字，并朗读回复。", "Voice chat sends your transcript and reads the reply aloud.")
    : tr("听写仅将识别文字插入输入框。", "Dictation inserts the transcript in the composer.");
  if (!confirm(notice + "\n" + tr("浏览器可能将音频发送给语音服务。允许本次录音吗？", "The browser may send audio to its speech service. Record this utterance?"))) return;
  stopVoice();
  const engine = new Engine();
  engine.lang = language(ctx.state.settings);
  engine.continuous = false;
  engine.interimResults = false;
  const session = {engine, button};
  let transcript = "";
  engine.onresult = event => {
    if (recording !== session) return;
    for (let i = event.resultIndex; i < event.results.length; i++) {
      if (event.results[i].isFinal) transcript += event.results[i][0].transcript;
    }
  };
  engine.onerror = e => {
    if (recording !== session) return;
    stopVoice();
    ctx.notify(tr("语音识别失败", "Speech input failed") + " · " + e.error);
  };
  engine.onend = () => {
    if (recording !== session) return;
    recording = null;
    button.removeAttribute("aria-pressed");
    if (!input.isConnected || input.readOnly || !transcript.trim()) return;
    if (transcript.length + input.value.length > input.maxLength) {
      return ctx.notify(tr("听写内容超过消息长度限制。", "The transcript exceeds the message limit."));
    }
    const submit = handsFree && !input.value;
    input.setRangeText(transcript, input.selectionStart, input.selectionEnd, "end");
    input.dispatchEvent(new Event("input", {bubbles: true}));
    if (submit) complete();
    else input.focus();
  };
  engine.start();
  recording = session;
  button.setAttribute("aria-pressed","true");
  ctx.notify(tr("正在听，请说话。再点一次取消。", "Listening. Tap again to cancel."));
}
