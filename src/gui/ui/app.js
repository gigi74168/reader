// Fenêtre de réglages de Reader.
// Échanges avec Rust : window.ipc.postMessage(JSON) vers Rust,
// window.reader.receive(état) depuis Rust, après chaque action.
"use strict";

const $ = (id) => document.getElementById(id);
const send = (msg) => window.ipc && window.ipc.postMessage(JSON.stringify(msg));

let state = null;
let pollTimer = null;
let capturing = false;

// ---------- Icônes Papicons ----------

function icon(name) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  svg.classList.add("icon");
  for (const [d, rule] of window.PAPICONS[name] || []) {
    const path = document.createElementNS(ns, "path");
    path.setAttribute("d", d);
    if (rule) path.setAttribute("fill-rule", rule);
    svg.appendChild(path);
  }
  return svg;
}

function setIcon(el, name) {
  el.textContent = "";
  el.appendChild(icon(name));
}

document.querySelectorAll("[data-icon]").forEach((el) => setIcon(el, el.dataset.icon));

// ---------- Signature de la voix (bande d'onde) ----------

const BARS = 46;
const wave = $("wave");
for (let i = 0; i < BARS; i++) {
  const bar = document.createElement("i");
  bar.style.setProperty("--d", ((i * 0.37) % 0.9).toFixed(2));
  bar.style.setProperty("--i", i);
  wave.appendChild(bar);
}

/** Forme d'onde propre à chaque voix : texture plus serrée pour les voix de femmes. */
function drawSignature(voice) {
  const fine = voice < 5 ? 1.6 : 1.0;
  const seed = (voice % 5) + 1;
  [...wave.children].forEach((bar, i) => {
    const x = i / (BARS - 1);
    const envelope = Math.sin(Math.PI * x) ** 0.6;
    const texture = Math.abs(Math.sin(x * 9 * fine + seed) * 0.6 + Math.sin(x * 23 * fine + seed * 2.3) * 0.4);
    bar.style.setProperty("--h", (0.12 + 0.88 * envelope * texture).toFixed(3));
  });
}

// ---------- Voix ----------

function renderVoices() {
  for (const group of ["f", "m"]) {
    const box = $("voices-" + group);
    if (!box.children.length) {
      state.voices
        .filter((v) => v.group === group)
        .forEach((v, index) => {
          const chip = document.createElement("button");
          chip.type = "button";
          chip.className = "chip";
          chip.setAttribute("role", "radio");
          chip.setAttribute("aria-label", v.label);
          chip.title = v.label;
          chip.textContent = String(index + 1);
          chip.dataset.voice = v.id;
          chip.style.setProperty("--i", v.id);
          box.appendChild(chip);
        });
      // Après l'entrée en cascade, les voix ne rejouent plus leur apparition.
      setTimeout(() => box.classList.add("ready"), 900);
    }
    for (const chip of box.children) {
      chip.setAttribute("aria-checked", String(Number(chip.dataset.voice) === state.settings.voice));
    }
  }
}

/** Rejoue une animation CSS déclenchée par une classe. */
function replay(el, cls) {
  el.classList.remove(cls);
  void el.offsetWidth; // force le navigateur à repartir de zéro
  el.classList.add(cls);
}

document.querySelector(".voices").addEventListener("click", (e) => {
  const chip = e.target.closest(".chip");
  if (!chip) return;
  const voice = Number(chip.dataset.voice);
  if (voice !== state.settings.voice) send({ type: "set", key: "voice", value: voice });
  send({ type: "test", voice });
  document.querySelectorAll(".chip.playing").forEach((c) => c.classList.remove("playing"));
  chip.classList.add("playing");
});

// Flèches du clavier dans les voix (comportement d'un groupe radio).
document.querySelector(".voices").addEventListener("keydown", (e) => {
  const delta = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
  if (delta === undefined || !e.target.classList.contains("chip")) return;
  e.preventDefault();
  const chips = [...document.querySelectorAll(".chip")];
  chips[(chips.indexOf(e.target) + delta + chips.length) % chips.length].focus();
});

// ---------- Écouter / Arrêter ----------

$("trial").addEventListener("submit", (e) => {
  e.preventDefault();
  if (state && state.speaking) return send({ type: "stop" });
  const text = $("trial-text").value.trim();
  send({ type: "test", text: text || null });
});

function pollWhileSpeaking() {
  clearTimeout(pollTimer);
  if (state.speaking) pollTimer = setTimeout(() => send({ type: "status" }), 300);
}

// ---------- Curseurs et sélecteurs ----------

const fmt = {
  speed: (v) => Number(v).toFixed(2).replace(".", ",") + "×",
  volume: (v) => Math.round(v * 100) + " %",
};

function bindRange(id, key, format) {
  const input = $(id);
  const update = () => {
    $(id + "-out").textContent = format(input.value);
    input.style.setProperty("--fill", ((input.value - input.min) / (input.max - input.min)) * 100 + "%");
  };
  input.addEventListener("input", () => {
    update();
    replay($(id + "-out"), "bump");
    clearTimeout(input.bumpTimer);
    input.bumpTimer = setTimeout(() => $(id + "-out").classList.remove("bump"), 140);
  });
  input.addEventListener("change", () => send({ type: "set", key, value: Number(input.value) }));
  return update;
}
const updateSpeed = bindRange("speed", "speed", fmt.speed);
const updateVolume = bindRange("volume", "volume", fmt.volume);

/** Sélecteur segmenté relié à un réglage. `numeric` : la valeur est un nombre. */
function bindSegmented(id, key, numeric) {
  $(id).addEventListener("click", (e) => {
    const b = e.target.closest("button");
    if (b) send({ type: "set", key, value: numeric ? Number(b.dataset.value) : b.dataset.value });
  });
}
bindSegmented("language", "language", false);
bindSegmented("quality", "quality_steps", true);
bindSegmented("unload", "unload_after_minutes", true);

document.querySelectorAll(".segmented").forEach((seg) => {
  const thumb = document.createElement("span");
  thumb.className = "thumb";
  thumb.setAttribute("aria-hidden", "true");
  seg.prepend(thumb);
  seg.classList.add("no-anim"); // première position sans glissement
});

function moveThumb(seg) {
  const active = seg.querySelector('button[aria-pressed="true"]');
  const thumb = seg.querySelector(".thumb");
  if (!active || !thumb || !active.offsetWidth) return;
  thumb.style.width = active.offsetWidth + "px";
  thumb.style.transform = `translateX(${active.offsetLeft}px)`;
  requestAnimationFrame(() => seg.classList.remove("no-anim"));
}
window.addEventListener("resize", () => document.querySelectorAll(".segmented").forEach(moveThumb));

/** Marque le segment actif ; pour une valeur numérique, le plus proche. */
function selectSegment(id, value, numeric) {
  const buttons = [...$(id).querySelectorAll("button")];
  let best = buttons[0];
  if (numeric) {
    for (const b of buttons) if (Math.abs(b.dataset.value - value) < Math.abs(best.dataset.value - value)) best = b;
    if (value === 0) best = buttons.find((b) => b.dataset.value === "0") || best;
  } else best = buttons.find((b) => b.dataset.value === value) || best;
  buttons.forEach((b) => b.setAttribute("aria-pressed", String(b === best)));
  moveThumb($(id));
}

$("autostart").addEventListener("click", () => send({ type: "autostart", value: !state.autostart }));

document.querySelectorAll("[data-open]").forEach((b) =>
  b.addEventListener("click", () => send({ type: "open", what: b.dataset.open }))
);

$("h-advanced").addEventListener("click", (e) => {
  const open = e.currentTarget.getAttribute("aria-expanded") !== "true";
  const wrap = $("advanced-wrap");
  e.currentTarget.setAttribute("aria-expanded", String(open));
  wrap.classList.toggle("open", open);
  wrap.inert = !open;
  if (open) {
    document.querySelectorAll("#advanced .segmented").forEach(moveThumb);
    setTimeout(() => wrap.scrollIntoView({ behavior: "smooth", block: "nearest" }), 200);
  }
});

// ---------- Raccourci ----------

function keyLabel(k) {
  return k === "Super" ? "Windows" : k === "Space" ? "Espace" : k;
}

function renderKeys(label) {
  const box = $("keys");
  box.textContent = "";
  box.classList.remove("capturing");
  label.split("+").forEach((k) => {
    const kbd = document.createElement("kbd");
    kbd.textContent = keyLabel(k);
    box.appendChild(kbd);
  });
}

/** Traduit un KeyboardEvent.code en nom de touche compris par Reader. */
function keyName(code) {
  if (/^Shift/.test(code)) return "Shift";
  if (/^Control/.test(code)) return "Ctrl";
  if (code === "AltLeft") return "Alt";
  if (code === "AltRight") return "AltGr";
  if (/^(Meta|OS)/.test(code)) return "Super";
  if (code === "Space") return "Space";
  let m = /^Key([A-Z])$/.exec(code) || /^Digit([0-9])$/.exec(code);
  if (m) return m[1];
  m = /^F([0-9]{1,2})$/.exec(code);
  return m ? "F" + m[1] : null;
}

const ORDER = ["Ctrl", "Alt", "AltGr", "Shift", "Super"];
let down = new Map();
let seen = new Map(); // nom → heure d'appui

/** Combinaison capturée. AltGr envoie aussi un faux Ctrl gauche juste avant : on l'écarte. */
function chordFromSeen() {
  const names = new Map(seen);
  if (names.has("AltGr") && names.has("Ctrl") && Math.abs(names.get("AltGr") - names.get("Ctrl")) < 60) {
    names.delete("Ctrl");
  }
  const mods = ORDER.filter((n) => names.has(n));
  const others = [...names.keys()].filter((n) => !ORDER.includes(n));
  return [...mods, ...others].join("+");
}

const HELP = "Un second appui arrête la lecture.";
let lastHotkeyAttempt = 0;

function startCapture() {
  capturing = true;
  down = new Map();
  seen = new Map();
  $("keys").textContent = "Appuie sur la combinaison…";
  $("keys").classList.add("capturing");
  $("change-key").textContent = "Annuler";
  $("key-help").textContent = "Maintiens les touches, puis relâche-les. Échap pour annuler.";
}

function endCapture(value) {
  capturing = false;
  $("change-key").textContent = "Modifier";
  $("key-help").textContent = HELP;
  if (value !== undefined) {
    lastHotkeyAttempt = Date.now();
    send({ type: "hotkey", value });
  }
  else renderKeys(state.settings.hotkey);
}

$("change-key").addEventListener("click", () => (capturing ? endCapture() : startCapture()));

window.addEventListener(
  "keydown",
  (e) => {
    if (!capturing) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.code === "Escape") return endCapture();
    const name = keyName(e.code);
    if (!name || down.has(e.code)) return;
    down.set(e.code, name);
    if (!seen.has(name)) seen.set(name, e.timeStamp);
    renderKeys(chordFromSeen());
    $("keys").classList.add("capturing");
  },
  true
);

window.addEventListener(
  "keyup",
  (e) => {
    if (!capturing) return;
    e.preventDefault();
    down.delete(e.code);
    if (down.size === 0 && seen.size > 0) endCapture(chordFromSeen());
  },
  true
);

// ---------- Réception de l'état ----------

function setStatus() {
  const s = $("status");
  s.classList.toggle("speaking", state.speaking);
  s.classList.toggle("offline", !state.running);
  const text = !state.running ? "Démarrage" : state.speaking ? "Lecture" : "Prêt";
  if ($("status-text").textContent !== text) {
    $("status-text").textContent = text;
    replay($("status-text"), "swap");
  }
  $("hint").textContent = state.running
    ? "Sélectionne un texte, puis appuie sur " + state.settings.hotkey.split("+").map(keyLabel).join(" + ") + "."
    : "Reader démarre. Si ça dure, relance-le depuis le menu Démarrer.";
}

function showToast(text, isError) {
  const t = $("toast");
  clearTimeout(showToast.timer);
  if (!text) {
    t.hidden = true;
    return;
  }
  $("toast-text").textContent = text;
  setIcon($("toast-icon"), isError ? "alert" : "check");
  t.classList.toggle("error", !!isError);
  t.classList.remove("leaving");
  t.hidden = false;
  replay(t, isError ? "error" : "ok");
  showToast.timer = setTimeout(() => {
    t.classList.add("leaving");
    showToast.timer = setTimeout(() => (t.hidden = true), 240);
  }, isError ? 6000 : 3000);
}

window.reader = {
  receive(next) {
    const first = state === null;
    state = next;
    const s = state.settings;
    const voice = state.voices.find((v) => v.id === s.voice);

    renderVoices();
    const name = voice ? voice.label.replace(/ \(.*\)$/, "") : "";
    if ($("voice-name").textContent !== name) {
      $("voice-name").textContent = name;
      if (!first) {
        replay($("voice-name"), "swap");
        replay(wave, "morph");
        setTimeout(() => wave.classList.remove("morph"), 1200);
      }
    }
    drawSignature(s.voice);
    wave.classList.toggle("speaking", state.speaking);
    if (!state.speaking) document.querySelectorAll(".chip.playing").forEach((c) => c.classList.remove("playing"));
    const listen = $("listen");
    const wasSpeaking = listen.classList.contains("speaking");
    if (first || wasSpeaking !== state.speaking) {
      setIcon(listen, state.speaking ? "pause" : "play");
      listen.classList.toggle("speaking", state.speaking);
      if (!first) replay(listen, "swap");
    }
    listen.setAttribute("aria-label", state.speaking ? "Arrêter" : "Écouter");

    if (!$("speed").matches(":active")) $("speed").value = s.speed;
    if (!$("volume").matches(":active")) $("volume").value = s.volume;
    updateSpeed();
    updateVolume();
    selectSegment("language", s.language, false);
    selectSegment("quality", s.quality_steps, true);
    selectSegment("unload", s.unload_after_minutes, true);
    $("autostart").setAttribute("aria-pressed", String(state.autostart));
    if (!capturing) renderKeys(s.hotkey);
    $("version").textContent = "Reader " + state.version;

    setStatus();
    if (state.error && Date.now() - lastHotkeyAttempt < 1500) replay($("keys").closest(".item"), "shake");
    if (state.error) showToast(state.error, true);
    else if (state.notice) showToast(state.notice, false);
    else if (first) showToast("");

    pollWhileSpeaking();
    // L'appli principale vient peut-être d'être lancée par la fenêtre : on revérifie.
    if (!state.running) setTimeout(() => send({ type: "status" }), 1500);
  },
};

send({ type: "init" });
