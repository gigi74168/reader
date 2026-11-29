// Fenêtre de réglages de Reader.
// Échanges avec Rust : window.ipc.postMessage(JSON) vers Rust,
// window.reader.receive(état) depuis Rust, après chaque action.
"use strict";

const $ = (id) => document.getElementById(id);
const send = (msg) => window.ipc && window.ipc.postMessage(JSON.stringify(msg));

let state = null;
let pollTimer = null;
let capturing = false;

// ---------- Signature de voix (bande d'onde de l'en-tête) ----------

const BARS = 44;
const wave = $("wave");
for (let i = 0; i < BARS; i++) {
  const bar = document.createElement("i");
  // Décalage d'animation propre à chaque barre, pour un mouvement non uniforme.
  bar.style.setProperty("--d", ((i * 0.37) % 0.9).toFixed(2));
  wave.appendChild(bar);
}

/** Forme d'onde déterministe pour une voix : texture plus serrée pour les voix féminines. */
function drawSignature(voice) {
  const fine = voice < 5 ? 1.6 : 1.0;
  const seed = (voice % 5) + 1;
  [...wave.children].forEach((bar, i) => {
    const x = i / (BARS - 1);
    const envelope = Math.sin(Math.PI * x) ** 0.6;
    const texture =
      Math.abs(Math.sin(x * 9 * fine + seed) * 0.6 + Math.sin(x * 23 * fine + seed * 2.3) * 0.4);
    bar.style.setProperty("--h", (0.12 + 0.88 * envelope * texture).toFixed(3));
  });
}

// ---------- Voix ----------

function renderVoices() {
  for (const group of ["f", "m"]) {
    const box = $("voices-" + group);
    box.textContent = "";
    state.voices
      .filter((v) => v.group === group)
      .forEach((v, index) => {
        const chip = document.createElement("button");
        chip.type = "button";
        chip.className = "chip";
        chip.setAttribute("role", "radio");
        chip.setAttribute("aria-label", v.label);
        chip.setAttribute("aria-checked", String(v.id === state.settings.voice));
        chip.tabIndex = v.id === state.settings.voice ? 0 : -1;
        chip.title = v.label;
        chip.textContent = String(index + 1);
        chip.dataset.voice = v.id;
        box.appendChild(chip);
      });
  }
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

// Flèches du clavier dans le groupe de voix (comportement d'un groupe radio).
document.querySelector(".voices").addEventListener("keydown", (e) => {
  const delta = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
  if (delta === undefined || !e.target.classList.contains("chip")) return;
  e.preventDefault();
  const chips = [...document.querySelectorAll(".chip")];
  const next = chips[(chips.indexOf(e.target) + delta + chips.length) % chips.length];
  next.focus();
});

// ---------- Écouter / Arrêter ----------

$("trial").addEventListener("submit", (e) => {
  e.preventDefault();
  if (state && state.speaking) {
    send({ type: "stop" });
    return;
  }
  const text = $("trial-text").value.trim();
  send({ type: "test", text: text || null });
});

function pollWhileSpeaking() {
  clearTimeout(pollTimer);
  if (state.speaking) pollTimer = setTimeout(() => send({ type: "status" }), 300);
}

// ---------- Curseurs et langue ----------

const fmt = {
  speed: (v) => Number(v).toFixed(2).replace(".", ",") + "×",
  volume: (v) => Math.round(v * 100) + " %",
  quality: (v) => (v <= 5 ? "rapide" : v >= 10 ? "naturelle" : "équilibrée"),
};

function bindRange(id, key, format) {
  const input = $(id);
  const update = () => {
    $(id + "-out").textContent = format(input.value);
    const fill = ((input.value - input.min) / (input.max - input.min)) * 100;
    input.style.setProperty("--fill", fill + "%");
  };
  input.addEventListener("input", update);
  input.addEventListener("change", () => send({ type: "set", key, value: Number(input.value) }));
  return update;
}
const updateSpeed = bindRange("speed", "speed", fmt.speed);
const updateVolume = bindRange("volume", "volume", fmt.volume);
const updateQuality = bindRange("quality", "quality_steps", fmt.quality);

$("language").addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (b) send({ type: "set", key: "language", value: b.dataset.value });
});

$("unload").addEventListener("change", (e) =>
  send({ type: "set", key: "unload_after_minutes", value: Number(e.target.value) })
);

$("autostart").addEventListener("change", (e) => send({ type: "autostart", value: e.target.checked }));

document.querySelectorAll("[data-open]").forEach((b) =>
  b.addEventListener("click", () => send({ type: "open", what: b.dataset.open }))
);

// ---------- Raccourci ----------

function renderKeys(label) {
  const box = $("keys");
  box.textContent = "";
  label.split("+").forEach((k, i) => {
    if (i) {
      const plus = document.createElement("span");
      plus.className = "plus";
      plus.textContent = "+";
      box.appendChild(plus);
    }
    const kbd = document.createElement("kbd");
    kbd.textContent = k === "Super" ? "Windows" : k === "Space" ? "Espace" : k;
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
  if (m) return "F" + m[1];
  return null;
}

const ORDER = ["Ctrl", "Alt", "AltGr", "Shift", "Super"];
let down = new Map(); // code → { name, time }
let seen = new Map(); // nom → heure d'appui

/** Combinaison capturée. Sous Windows, AltGr envoie aussi un faux Ctrl gauche juste avant : on l'écarte. */
function chordFromSeen() {
  const names = new Map(seen);
  if (names.has("AltGr") && names.has("Ctrl") && Math.abs(names.get("AltGr") - names.get("Ctrl")) < 60) {
    names.delete("Ctrl");
  }
  const mods = ORDER.filter((n) => names.has(n));
  const others = [...names.keys()].filter((n) => !ORDER.includes(n));
  return [...mods, ...others].join("+");
}

function startCapture() {
  capturing = true;
  down = new Map();
  seen = new Map();
  $("keys").classList.add("capturing");
  $("keys").textContent = "Appuyez sur la combinaison voulue…";
  $("change-key").textContent = "Annuler";
  $("key-help").textContent = "Maintenez les touches puis relâchez-les. Échap pour annuler.";
}

function endCapture(value) {
  capturing = false;
  $("keys").classList.remove("capturing");
  $("change-key").textContent = "Modifier";
  $("key-help").textContent =
    "Sélectionnez un texte n'importe où, puis appuyez sur ce raccourci. Appuyez à nouveau pour arrêter.";
  if (value !== undefined) send({ type: "hotkey", value });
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
  if (!state.running) s.textContent = "Reader démarre… Si rien ne se passe, relancez-le depuis le menu Démarrer.";
  else if (state.speaking) s.textContent = "Lecture en cours";
  else s.textContent = "Prêt. Sélectionnez un texte puis appuyez sur " + state.settings.hotkey.replaceAll("+", " + ") + ".";
}

function showMessage(text, isError) {
  const m = $("message");
  m.hidden = !text;
  m.textContent = text || "";
  m.classList.toggle("error", !!isError);
  clearTimeout(showMessage.timer);
  if (text) showMessage.timer = setTimeout(() => (m.hidden = true), isError ? 6000 : 3000);
}

window.reader = {
  receive(next) {
    const first = state === null;
    state = next;
    const s = state.settings;

    renderVoices();
    drawSignature(s.voice);
    wave.classList.toggle("speaking", state.speaking);
    if (!state.speaking) document.querySelectorAll(".chip.playing").forEach((c) => c.classList.remove("playing"));
    $("listen").textContent = state.speaking ? "Arrêter" : "Écouter";

    if (!$("speed").matches(":active")) $("speed").value = s.speed;
    if (!$("volume").matches(":active")) $("volume").value = s.volume;
    $("quality").value = s.quality_steps;
    updateSpeed();
    updateVolume();
    updateQuality();
    document.querySelectorAll("#language button").forEach((b) => {
      const on = b.dataset.value === s.language;
      b.setAttribute("aria-checked", String(on));
    });
    const unload = $("unload");
    if (![...unload.options].some((o) => Number(o.value) === s.unload_after_minutes)) {
      unload.add(new Option(`après ${s.unload_after_minutes} min sans lecture`, s.unload_after_minutes));
    }
    unload.value = String(s.unload_after_minutes);
    $("autostart").checked = state.autostart;
    if (!capturing) renderKeys(s.hotkey);
    $("version").textContent = "Reader " + state.version;

    setStatus();
    // Erreur ou confirmation : affichée. Sinon, une ancienne erreur disparaît
    // (l'action suivante a réussi) mais une confirmation récente reste visible.
    if (state.error) showMessage(state.error, true);
    else if (state.notice) showMessage(state.notice, false);
    else if (first || $("message").classList.contains("error")) showMessage("");

    pollWhileSpeaking();
    // L'appli principale vient peut-être d'être lancée par la fenêtre : on revérifie.
    if (!state.running) setTimeout(() => send({ type: "status" }), 1500);
  },
};

send({ type: "init" });
