"use strict";
// NJ-Wallpaper settings page. State lives in Rust (config.toml); every control sends one "set" and the
// window repaints from the config Rust sends back.
const S = { cfg: null, screens: [], files: [], autoAr: false, running: false, sel: null, sec: "library", sub: "wallhaven",
  thumbs: {}, asked: new Set(), wh: { q: "", page: 1, last: 1, items: [], state: "idle" }, nasa: { items: [], state: "idle", own: false }, open: { src: "wikimedia", by: {}, seq: 0 }, we: { data: null, state: "idle" }, used: {} };
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const send = m => window.ipc.postMessage(JSON.stringify(m));
const isAr = () => S.cfg && (S.cfg.lang === "Ar" || (S.cfg.lang === "Auto" && S.autoAr));
function L(k, v) {
  const e = I18N[k]; let s = e ? (isAr() ? e.ar : e.en) : k;
  for (const x in v || {}) s = s.replace("{" + x + "}", v[x]);
  return s;
}
function h(tag, attrs, ...kids) {
  const e = document.createElement(tag);
  for (const k in attrs || {}) { if (attrs[k] == null || attrs[k] === false) continue; if (k === "class") e.className = attrs[k]; else if (k.startsWith("on")) e.addEventListener(k.slice(2), attrs[k]); else e.setAttribute(k, attrs[k]); }
  for (const c of kids.flat()) if (c != null) e.append(c.nodeType ? c : document.createTextNode(c));
  return e;
}
const same = (a, b) => (a || "").toLowerCase() === (b || "").toLowerCase();
const screen = () => S.screens.find(s => s.id === S.sel) || S.screens[0];
const screenName = s => L("screen", { n: s.n });
const setCfg = (path, value) => send({ cmd: "set", path, value });
const getK = (o, k) => k.split(".").reduce((x, p) => x && x[p], o);

// ---- static text ----
function applyStatic() {
  const ar = isAr();
  document.documentElement.dir = ar ? "rtl" : "ltr";
  document.documentElement.lang = ar ? "ar" : "en";
  $$("[data-i]").forEach(e => { e.textContent = L(e.dataset.i); });
  $$("[data-ph]").forEach(e => { e.placeholder = L(e.dataset.ph); });
  $$("#lang button").forEach(b => b.setAttribute("aria-pressed", b.dataset.v === S.cfg.lang));
  $("#pill").textContent = L(S.running ? "pill_run" : "pill_off");
  $("#pill").classList.toggle("off", !S.running);
  $("#ver").textContent = "v" + S.version;
}

// ---- screens, sections ----
function renderScreens() {
  const box = $("#screens");
  box.hidden = S.sec === "pet";
  box.replaceChildren(...S.screens.map(s => h("button", { class: "tab", role: "tab", "aria-selected": String(s.id === S.sel), onclick: () => { S.sel = s.id; S.wh.state = "idle"; S.nasa.state = "idle"; S.open.by = {}; render(); if (S.sec === "online") onlineOpened(); } },
    screenName(s), h("small", { class: "ltr" }, `${s.w}×${s.h}`), s.primary && S.screens.length > 1 ? h("small", {}, "· " + L("screen_main")) : null)));
}
function renderSections() {
  $$("#sections .tab").forEach(b => b.setAttribute("aria-selected", String(b.dataset.sec === S.sec)));
  for (const n of ["library", "online", "pet"]) $("#s-" + n).hidden = S.sec !== n;
  $$("#onsub .tab").forEach(b => b.setAttribute("aria-selected", String(b.dataset.sub === S.sub)));
  for (const n of ["wallhaven", "nasa", "open", "anim", "we"]) $("#o-" + n).hidden = S.sub !== n;
}

// ---- library ----
let gridSig = "";
function currentFile() { const s = screen(); return s && S.cfg.screens[s.id] && S.cfg.screens[s.id].file; }
function renderGrid() {
  const cur = currentFile() || "";
  const sig = S.files.map(f => f.path).join("|") + "#" + cur + "#" + S.cfg.lang;
  $("#libpath").textContent = S.cfg.library;
  $("#empty").hidden = S.files.length > 0;
  $("#grid").hidden = S.files.length === 0;
  if (sig === gridSig) return;
  gridSig = sig;
  const cards = S.files.map(f => {
    const th = h("div", { class: "th" }, S.thumbs[f.path] ? h("img", { src: S.thumbs[f.path], alt: "" }) : f.kind === "video" ? "▶" : "▣");
    const b = h("button", { class: "item", "data-path": f.path, "aria-pressed": String(same(f.path, cur)), title: f.name, onclick: () => applyFile(f) },
      th, h("div", { class: "cap" }, h("span", {}, f.name), h("span", {}, f.kind === "video" ? "▶" : "")));
    return b;
  });
  $("#grid").replaceChildren(...cards);
  cards.forEach(c => io.observe(c));
}
const io = new IntersectionObserver(es => es.forEach(e => {
  if (!e.isIntersecting) return;
  const p = e.target.dataset.path; io.unobserve(e.target);
  if (!S.thumbs[p] && !S.asked.has(p)) { S.asked.add(p); send({ cmd: "thumb", path: p }); }
}), { root: null, rootMargin: "200px" });
function applyFile(f) { const s = screen(); if (s) setCfg(["screens", s.id, "file"], f.path); }

function renderControls() {
  const s = screen(), cfg = S.cfg, f = currentFile();
  $("#nowon").textContent = L("now_on", { screen: s ? screenName(s) : "" }) + " · " + (cfg.paused ? L("paused") : f ? f.split(/[\\/]/).pop() : L("now_none"));
  $("#b-pause").textContent = L(cfg.paused ? "resume" : "pause");
  const fit = $("#fit"), cur = s && cfg.screens[s.id] ? cfg.screens[s.id].fit || "Fill" : "Fill";
  fit.replaceChildren(...["Fill", "Fit", "Stretch", "Center"].map(v => h("option", { value: v }, L("fit_" + v))));
  fit.value = cur;
  const q = $("#quality");
  q.replaceChildren(...["Low", "Balanced", "High"].map(v => h("button", { type: "button", "aria-pressed": String(cfg.quality === v), onclick: () => setCfg(["quality"], v) }, L("q_" + v))));
  $$("input[data-k]").forEach(i => { i.checked = !!getK(cfg, i.dataset.k); });
  $("#petkind").replaceChildren(...["Auto", "Frog", "Penguin", "Lizard", "Cricket"].map(v => h("button", { type: "button", "aria-pressed": String(cfg.pet.kind === v), onclick: () => setCfg(["pet", "kind"], v) }, L("pet_" + v))));
  $$("#s-pet .tog input").forEach(i => { if (i.dataset.k !== "pet.enabled") i.closest(".tog").classList.toggle("dis", !cfg.pet.enabled); });
  $("#petkind").closest(".tog").classList.toggle("dis", !cfg.pet.enabled);
}

// ---- online: shared card ----
function onlineCard(source, it) {
  const key = source + ":" + it.id, st = S.used[key] || {};
  const credit = [it.small ? L("small_pic") : "", licText(it.licence), it.credit].filter(Boolean).join(" · ");
  const card = h("div", { class: "item biz", "data-key": key },
    h("div", { class: "th" }, h("img", { src: it.thumb, alt: it.title || "", loading: "lazy", referrerpolicy: "no-referrer" })),
    h("div", { class: "cap" }, h("span", { dir: "auto", style: "overflow:hidden;text-overflow:ellipsis;min-width:0" }, it.title || it.id), h("span", { class: "ltr", style: "flex:none" }, it.res || "")),
    credit ? h("div", { class: "mut", dir: "auto", title: credit, style: "padding:0 10px 6px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap" }, credit) : null,
    h("div", { class: "acts" },
      h("button", { class: "btn pri", disabled: st.busy ? "" : null, onclick: () => useOnline(source, it) }, L(st.busy ? "using" : st.ok ? "in_library" : "use")),
      h("a", { onclick: () => send({ cmd: "open", url: it.page }) }, L("open_page") + " ↗")),
    st.err ? h("div", { class: "err" }, L("err_dl")) : null);
  if (st.ok) $("button", card).classList.remove("pri");
  return card;
}
const licText = l => (l && l.startsWith("lic_") ? L(l) : l || "");
function useOnline(source, it) {
  const s = screen(), key = source + ":" + it.id;
  S.used[key] = { busy: true }; renderOnline();
  send({ cmd: "use", source, id: it.id, url: it.full, screen: s ? s.id : "", title: it.title || "", credit: it.credit || "", licence: licText(it.licence), page: it.page || "" });
}
const errKey = c => (c === "timeout" ? "err_timeout" : c === "refused" ? "err_refused" : "err_net");
function stateBox(el, st, retry, code) {
  el.replaceChildren(...(st === "loading" ? [h("div", { class: "msg" }, L("loading"))] : st === "err" ? [h("div", { class: "msg bad" }, L(errKey(code)), h("div", { style: "margin-top:10px" }, h("button", { class: "btn", onclick: retry }, L("retry"))))] : st === "empty" ? [h("div", { class: "msg" }, L("no_results"))] : []));
}
function renderOnline() {
  const w = S.wh, s = screen();
  $("#whnote").textContent = (w.q ? L("wh_results", { q: w.q }) : L("wh_top")) + (s ? " · " + L("wh_note", { res: s.w + "×" + s.h }) : "");
  $("#whgrid").replaceChildren(...w.items.map(i => onlineCard("wallhaven", i)));
  stateBox($("#whstate"), w.items.length ? "" : w.state === "ok" ? "empty" : w.state === "idle" ? "" : w.state, () => loadWh(), w.err);
  $("#whpager").hidden = !w.items.length || w.last < 2;
  $("#whprev").disabled = w.page <= 1; $("#whnext").disabled = w.page >= w.last;
  $("#whpage").textContent = L("page_of", { n: w.page, m: w.last });
  const na = S.nasa, shown = na.own ? na.items : na.items.filter(i => i.pd), hidden = na.items.length - shown.length;
  $("#nasaown").checked = na.own;
  $("#nasanote").textContent = [hidden ? L("nasa_hidden", { n: hidden }) : "", na.state === "ok" && !na.items.some(i => i.pd) ? L("nasa_try_lib") : ""].filter(Boolean).join(" ");
  $("#nasagrid").replaceChildren(...shown.map(i => onlineCard("nasa", i)));
  stateBox($("#nasastate"), shown.length || (hidden && na.state === "ok") ? "" : na.state === "ok" ? "empty" : na.state === "idle" ? "" : na.state, () => loadNasa(), na.err);
  renderOpen();
}
// ---- Wikimedia Commons, NASA Image Library, Cleveland Museum of Art: one search box, one source switch ----
const OPEN = ["wikimedia", "nasalib", "cleveland"];
const os = () => S.open.by[S.open.src] || (S.open.by[S.open.src] = { q: "", page: 1, last: 1, more: false, items: [], state: "idle", err: "" });
function renderOpen() {
  const o = os(), s = screen(), q = o.q || { nasalib: "nebula", cleveland: "landscape" }[S.open.src] || "";
  $$("#opensrc button").forEach(b => b.setAttribute("aria-pressed", String(b.dataset.v === S.open.src)));
  $("#opennote").textContent = (q ? L("wh_results", { q }) : L("open_top")) + (s ? " · " + L("open_note", { res: s.w + "×" + s.h }) : "");
  $("#openlegal").textContent = L("open_legal_" + S.open.src);
  $("#opengrid").replaceChildren(...o.items.map(i => onlineCard(S.open.src, i)));
  stateBox($("#openstate"), o.items.length ? "" : o.state === "ok" ? "empty" : o.state === "idle" ? "" : o.state, () => loadOpen(), o.err);
  $("#openpager").hidden = !(o.state === "ok" && (o.last > 1 || o.more || o.page > 1));
  $("#openprev").disabled = o.page <= 1;
  $("#opennext").disabled = o.last > 0 ? o.page >= o.last : !o.more;
  $("#openpage").textContent = o.last > 0 ? L("page_of", { n: o.page, m: o.last }) : L("page_n", { n: o.page });
}
function loadOpen() {
  const o = os(), s = screen(); o.state = "loading"; o.items = []; renderOpen();
  send({ cmd: "src", source: S.open.src, q: o.q, page: o.page, atleast: s ? s.w + "x" + s.h : "", seq: ++S.open.seq });
}
function loadWh() {
  const s = screen(); S.wh.state = "loading"; S.wh.items = []; renderOnline();
  send({ cmd: "wh", q: S.wh.q, page: S.wh.page, atleast: s ? s.w + "x" + s.h : "" });
}
// ---- Wallpaper Engine: the owner's own subscribed videos, listed read-only and used in place ----
function weCard(it) {
  const src = it.preview || it.path, cur = currentFile() || "", on = same(it.path, cur);
  const th = h("div", { class: "th" }, S.thumbs[src] ? h("img", { src: S.thumbs[src], alt: "" }) : "▶");
  const card = h("div", { class: "item biz", "data-path": src, "aria-pressed": String(on) }, th,
    h("div", { class: "cap", title: it.title }, h("span", {}, it.title)),
    h("div", { class: "acts" },
      h("button", { class: on ? "btn" : "btn pri", onclick: () => { const s = screen(); if (s) setCfg(["screens", s.id, "file"], it.path); } }, L(on ? "we_in_use" : "use")),
      h("a", { onclick: () => send({ cmd: "open", url: it.page }) }, L("open_page") + " ↗")));
  io.observe(card);
  return card;
}
function renderWe() {
  const w = S.we, d = w.data, items = d ? d.items : [];
  $("#wegrid").replaceChildren(...items.map(weCard));
  $("#westate").replaceChildren(...(w.state === "loading" ? [h("div", { class: "msg" }, L("loading"))]
    : d && !d.steam ? [h("div", { class: "msg" }, L("we_no_steam"))]
    : d && !items.length ? [h("div", { class: "msg" }, L("we_none"))] : []));
  const sk = $("#weskip"); sk.hidden = !(d && d.skipped); sk.textContent = d && d.skipped ? L("we_skipped", { n: d.skipped }) : "";
}
function loadWe() { S.we.state = "loading"; renderWe(); send({ cmd: "we" }); }
function loadNasa() { const s = screen(); S.nasa.state = "loading"; S.nasa.items = []; renderOnline(); send({ cmd: "apod", atleast: s ? s.w + "x" + s.h : "" }); }

const LINKS = [
  ["Wallpaper Engine Workshop", "d_we", "https://steamcommunity.com/app/431960/workshop/"],
  ["MoeWalls", "d_loops", "https://moewalls.com/"],
  ["MotionBGs", "d_loops", "https://motionbgs.com/"],
  ["Mixkit", "d_stock", "https://mixkit.co/free-stock-video/"],
  ["Pixabay Videos", "d_stock", "https://pixabay.com/videos/"],
  ["Coverr", "d_stock", "https://coverr.co/"],
  ["Pexels Videos", "d_stock", "https://www.pexels.com/videos/"]];
function renderLinks() {
  $("#links").replaceChildren(...LINKS.map(([n, d, u]) => h("button", { class: "link", onclick: () => send({ cmd: "open", url: u }) },
    h("b", { class: "ltr" }, n), h("span", {}, L(d)), h("em", {}, L("anim_open") + " ↗"))));
}

function render() {
  if (!S.cfg) return;
  if (!S.screens.some(s => s.id === S.sel)) S.sel = (S.screens[0] || {}).id;
  applyStatic(); renderSections(); renderScreens(); renderGrid(); renderControls(); renderOnline(); renderWe(); renderLinks();
}

// ---- messages from Rust ----
window.njw = {
  recv(m) {
    switch (m.type) {
      case "init": Object.assign(S, { cfg: m.cfg, screens: m.screens, files: m.files, autoAr: m.autoAr, running: m.running, version: m.version }); render(); send({ cmd: "ready" }); break;
      case "cfg": S.cfg = m.cfg; S.files = m.files; render(); break;
      case "thumb": if (m.url) { S.thumbs[m.path] = m.url; $$(".item[data-path]").filter(x => x.dataset.path === m.path).forEach(c => c.querySelector(".th").replaceChildren(h("img", { src: m.url, alt: "" }))); } break;
      case "wh": if (m.ok) { Object.assign(S.wh, { items: m.data.items, page: m.data.page, last: m.data.last, state: "ok" }); } else Object.assign(S.wh, { state: "err", err: m.error }); renderOnline(); break;
      case "apod": if (m.ok) { S.nasa.items = m.data.items; S.nasa.state = "ok"; } else Object.assign(S.nasa, { state: "err", err: m.error }); renderOnline(); break;
      case "src": { const o = S.open.by[m.source]; if (!o || m.seq !== S.open.seq) break; // a later search replaced this one
        if (m.ok) Object.assign(o, { items: m.data.items, page: m.data.page, last: m.data.last, more: !!m.data.more, state: "ok" }); else Object.assign(o, { state: "err", err: m.error });
        renderOnline(); break; }
      case "we": S.we = { data: m.data, state: "ok" }; renderWe(); break;
      case "used": S.used[m.source + ":" + m.id] = m.ok ? { ok: true } : { err: true }; renderOnline(); break;
    }
  },
  state: S, send, L,
};

// ---- wiring ----
$("#lang").addEventListener("click", e => { const b = e.target.closest("button"); if (b) setCfg(["lang"], b.dataset.v); });
$("#sections").addEventListener("click", e => {
  const b = e.target.closest("[data-sec]"); if (!b) return;
  S.sec = b.dataset.sec; render();
  if (S.sec === "online") onlineOpened();
});
$("#onsub").addEventListener("click", e => { const b = e.target.closest("[data-sub]"); if (b) { S.sub = b.dataset.sub; render(); onlineOpened(); } });
function onlineOpened() {
  if (S.sub === "wallhaven" && S.wh.state === "idle") loadWh();
  if (S.sub === "nasa" && S.nasa.state === "idle") loadNasa();
  if (S.sub === "open" && os().state === "idle") loadOpen();
  if (S.sub === "we" && S.we.state === "idle") loadWe();
}
for (const id of ["b-folder", "b-folder2"]) $("#" + id).onclick = () => send({ cmd: "pickFolder", ar: isAr() });
for (const id of ["b-add", "b-add2", "b-add3"]) $("#" + id).onclick = () => send({ cmd: "addFiles", ar: isAr() });
$("#b-pause").onclick = () => setCfg(["paused"], !S.cfg.paused);
$("#fit").onchange = e => { const s = screen(); if (s) setCfg(["screens", s.id, "fit"], e.target.value); };
$$("input[data-k]").forEach(i => i.addEventListener("change", () => setCfg(i.dataset.k.split("."), i.checked)));
$("#whform").onsubmit = e => { e.preventDefault(); S.wh.q = $("#whq").value.trim(); S.wh.page = 1; loadWh(); };
$("#whprev").onclick = () => { S.wh.page = Math.max(1, S.wh.page - 1); loadWh(); $("#main").scrollTop = 0; };
$("#whnext").onclick = () => { S.wh.page += 1; loadWh(); $("#main").scrollTop = 0; };
$("#nasamore").onclick = loadNasa;
$("#nasaown").onchange = e => { S.nasa.own = e.target.checked; renderOnline(); };
$("#openform").onsubmit = e => { e.preventDefault(); const o = os(); o.q = $("#openq").value.trim(); o.page = 1; loadOpen(); };
$("#openprev").onclick = () => { const o = os(); o.page = Math.max(1, o.page - 1); loadOpen(); $("#main").scrollTop = 0; };
$("#opennext").onclick = () => { const o = os(); o.page += 1; loadOpen(); $("#main").scrollTop = 0; };
$("#opensrc").addEventListener("click", e => { const b = e.target.closest("button"); if (!b) return; S.open.src = b.dataset.v; $("#openq").value = os().q; renderOnline(); if (os().state === "idle") loadOpen(); });
$("#wemore").onclick = loadWe;
$("#b-quit").onclick = () => send({ cmd: "quit" });
$("#b-close").onclick = () => send({ cmd: "close" });

// keyboard: Esc closes; arrows move through the grid (Enter/Space press the focused card)
document.addEventListener("keydown", e => {
  if (e.key === "Escape") { send({ cmd: "close" }); return; }
  const it = document.activeElement && document.activeElement.closest && document.activeElement.closest(".item:not(.biz)");
  if (!it || !e.key.startsWith("Arrow")) return;
  const all = $$("#grid .item"), i = all.indexOf(it);
  const cols = getComputedStyle($("#grid")).gridTemplateColumns.split(" ").length;
  const rtl = document.documentElement.dir === "rtl";
  const d = { ArrowRight: rtl ? -1 : 1, ArrowLeft: rtl ? 1 : -1, ArrowDown: cols, ArrowUp: -cols }[e.key];
  if (all[i + d]) { all[i + d].focus(); e.preventDefault(); }
});
["dragenter", "dragover"].forEach(t => document.addEventListener(t, () => document.body.classList.add("drop")));
["dragleave", "drop"].forEach(t => document.addEventListener(t, () => document.body.classList.remove("drop")));

send({ cmd: "get" });
