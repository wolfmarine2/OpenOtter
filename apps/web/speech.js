import { icon } from "./ui.js";

// Use only installed voices. A remote synthesizer could disclose private replies.
const engine = window.speechSynthesis;
let active;

function voice() {
  return engine?.getVoices().find(v => v.localService && /^zh(-|_|$)/i.test(v.lang));
}

export function syncSpeechButtons() {
  const available = Boolean(voice());
  for (const control of document.querySelectorAll('[data-action="read"]')) {
    control.hidden = !available;
  }
}

function setControl(control, playing) {
  control.title = playing ? "停止朗读" : "本机朗读";
  control.setAttribute("aria-label", control.title);
  control.innerHTML = icon(playing ? "stop" : "speaker");
}

export function stopSpeech() {
  if (!active) return;
  setControl(active, false);
  active = null;
  engine.cancel();
}

export function read(control, text, notify) {
  const stopping = active === control;
  stopSpeech();
  if (stopping) return;
  const local = voice();
  if (!local) return syncSpeechButtons();
  active = control;
  setControl(control, true);
  const chunks = text.match(/[\s\S]{1,180}/gu) || [];
  function next() {
    if (active !== control) return;
    if (!chunks.length) return stopSpeech();
    const part = new SpeechSynthesisUtterance(chunks.shift());
    part.voice = local;
    part.lang = local.lang;
    part.onend = next;
    part.onerror = () => {
      if (active !== control) return;
      stopSpeech();
      notify("无法使用本机语音，请检查设备的语音设置。");
    };
    engine.speak(part);
  }
  next();
}

engine?.addEventListener("voiceschanged", syncSpeechButtons);
window.addEventListener("pagehide", stopSpeech);
