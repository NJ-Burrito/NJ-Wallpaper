"use strict";
// NJ-Wallpaper settings page. State lives in Rust (config.toml); every control sends one "set" and the
// window repaints from the config Rust sends back.
const S = { cfg: null, screens: [], files: [], folders: [], folder: "*", q: "", picked: new Set(), last: -1, libmsg: "", autoAr: false, running: false, sel: null, sec: "library", sub: "wallhaven",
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

// ---- library: folders, sort, search, selection, right-click menu ----
const FITS = ["Fill", "Fit", "Stretch", "Center", "Tile", "Span"];
const ANCHORS = ["TopLeft", "Top", "TopRight", "Left", "Center", "Right", "BottomLeft", "Bottom", "BottomRight"];
const SORTS = ["Name", "Added", "Modified", "Size", "Type", "Random"];
let gridSig = "";
function currentFile() { const s = screen(); return s && S.cfg.screens[s.id] && S.cfg.screens[s.id].file; }
function visibleFiles() {
  const q = S.q.trim().toLowerCase();
  return S.files.filter(f => (S.folder === "*" || f.folder === S.folder) && (!q || f.name.toLowerCase().includes(q)));
}
function renderLibBar() {
  const counts = {}; S.files.forEach(f => { counts[f.folder] = (counts[f.folder] || 0) + 1; });
  const chip = (v, label, n) => h("button", { type: "button", class: "tab", "aria-selected": String(S.folder === v), onclick: () => { S.folder = v; S.picked.clear(); gridSig = ""; render(); } }, label, h("small", {}, String(n)));
  const real = S.folder !== "*" && S.folder !== "", cur = S.folders.find(x => x.name === S.folder);
  $("#folders").replaceChildren(...[chip("*", L("f_all"), S.files.length), chip("", L("f_root"), counts[""] || 0), ...S.folders.map(x => chip(x.name, x.name, x.n)),
    h("button", { type: "button", class: "btn", onclick: newFolder }, "+ " + L("f_new")),
    real ? h("button", { type: "button", class: "btn", onclick: renameFolder }, L("f_rename")) : null,
    real ? h("button", { type: "button", class: "btn", disabled: cur && cur.n ? "" : null, onclick: deleteFolder }, L("f_delete")) : null].filter(Boolean));
  const so = S.cfg.lib_sort || { key: "Name", desc: false };
  $("#sortkey").replaceChildren(...SORTS.map(v => h("option", { value: v }, L("sort_" + v))));
  $("#sortkey").value = so.key;
  $("#sortdir").textContent = L(so.key === "Random" ? "sort_shuffle" : so.desc ? "sort_desc" : "sort_asc");
  const n = S.picked.size, bar = $("#selbar");
  bar.hidden = !n;
  if (n) bar.replaceChildren(h("b", {}, L("sel_count", { n })),
    h("button", { type: "button", class: "btn", onclick: e => { const r = e.currentTarget.getBoundingClientRect(); moveMenu([...S.picked], r.left, r.bottom); } }, L("sel_move")),
    h("button", { type: "button", class: "btn danger", onclick: () => removeFiles([...S.picked]) }, L("sel_remove")),
    h("button", { type: "button", class: "btn ghost", onclick: () => { S.picked.clear(); gridSig = ""; render(); } }, L("sel_clear")));
  $("#libmsg").textContent = S.libmsg;
}
function renderGrid() {
  const cur = currentFile() || "", list = visibleFiles();
  S.picked.forEach(p => { if (!S.files.some(f => f.path === p)) S.picked.delete(p); });
  if (S.folder !== "*" && S.folder !== "" && !S.folders.some(x => x.name === S.folder)) S.folder = "*";
  const sig = list.map(f => f.path).join("|") + "#" + cur + "#" + S.cfg.lang + "#" + [...S.picked].join("|");
  $("#libpath").textContent = S.cfg.library;
  $("#empty").hidden = S.files.length > 0;
  $("#libbar").hidden = $("#folders").hidden = S.files.length === 0 && !S.folders.length;
  $("#grid").hidden = list.length === 0;
  $("#nomatch").hidden = !(S.files.length > 0 && list.length === 0);
  if (sig === gridSig) return;
  gridSig = sig;
  const cards = list.map(f => {
    const th = h("div", { class: "th" }, S.thumbs[f.path] ? h("img", { src: S.thumbs[f.path], alt: "" }) : f.kind === "video" ? "▶" : "▣");
    return h("button", { class: "item" + (S.picked.has(f.path) ? " sel" : ""), "data-path": f.path, "aria-pressed": String(same(f.path, cur)), title: f.name, onclick: e => clickItem(e, f, list) },
      th, h("div", { class: "cap" }, h("span", {}, f.name), h("span", {}, f.kind === "video" ? "▶" : "")));
  });
  $("#grid").replaceChildren(...cards);
  cards.forEach(c => io.observe(c));
}
const io = new IntersectionObserver(es => es.forEach(e => {
  if (!e.isIntersecting) return;
  const p = e.target.dataset.path; io.unobserve(e.target);
  if (!S.thumbs[p] && !S.asked.has(p)) { S.asked.add(p); send({ cmd: "thumb", path: p }); }
}), { root: null, rootMargin: "200px" });
// a screen in Span mode shares one picture with the other Span screens
function useOn(id, path) {
  const fitOf = x => (S.cfg.screens[x] || {}).fit;
  if (fitOf(id) === "Span") S.screens.filter(x => fitOf(x.id) === "Span").forEach(x => setCfg(["screens", x.id, "file"], path));
  else setCfg(["screens", id, "file"], path);
}
function applyFile(f) { const s = screen(); if (s) useOn(s.id, f.path); }
// plain click uses the wallpaper; ctrl toggles, shift selects a range; a click while something is selected clears the selection
function clickItem(e, f, list) {
  const i = list.indexOf(f);
  if (e.shiftKey && S.last >= 0 && list[S.last]) {
    if (!(e.ctrlKey || e.metaKey)) S.picked.clear();
    list.slice(Math.min(S.last, i), Math.max(S.last, i) + 1).forEach(x => S.picked.add(x.path));
  } else if (e.ctrlKey || e.metaKey || e.shiftKey) {
    if (S.picked.has(f.path)) S.picked.delete(f.path); else S.picked.add(f.path);
    S.last = i;
  } else if (S.picked.size) { S.picked.clear(); }
  else { applyFile(f); return; }
  gridSig = ""; render();
}
function removeFiles(paths) { hideMenu(); S.picked.clear(); gridSig = ""; send({ cmd: "remove", paths }); }

// our own right-click menu (the browser's "Save image as…" menu is suppressed everywhere but in text boxes)
const ctx = $("#ctx");
function hideMenu() { ctx.hidden = true; ctx.replaceChildren(); }
function showMenu(items, x, y) {
  ctx.replaceChildren(...items.map(it => it === "-" ? h("hr") : h("button", { type: "button", role: "menuitem", class: "btn ghost" + (it.danger ? " danger" : ""), onclick: it.run }, it.label)));
  ctx.hidden = false;
  const r = ctx.getBoundingClientRect();
  ctx.style.left = Math.max(4, Math.min(x, innerWidth - r.width - 4)) + "px";
  ctx.style.top = Math.max(4, Math.min(y, innerHeight - r.height - 4)) + "px";
  const b = ctx.querySelector("button"); if (b) b.focus();
}
function itemMenu(f, targets, x, y) {
  const one = targets.length === 1, items = [];
  if (one) S.screens.forEach(s => items.push({ label: L("m_use", { screen: screenName(s) }), run: () => { hideMenu(); useOn(s.id, f.path); } }));
  if (one) items.push({ label: L("m_rename"), run: () => { hideMenu(); renameFile(f); } });
  items.push({ label: L("m_move"), run: () => moveMenu(targets, x, y) });
  if (one) items.push({ label: L("m_reveal"), run: () => { hideMenu(); send({ cmd: "reveal", path: f.path }); } });
  items.push("-", { label: L("m_remove") + (one ? "" : " (" + targets.length + ")"), danger: true, run: () => removeFiles(targets) });
  showMenu(items, x, y);
}
function moveMenu(targets, x, y) {
  const first = S.files.find(f => f.path === targets[0]), here = targets.length === 1 && first ? first.folder : null;
  const to = folder => () => { hideMenu(); S.picked.clear(); gridSig = ""; send({ cmd: "move", paths: targets, folder }); };
  const items = [];
  if (here !== "") items.push({ label: L("m_root"), run: to("") });
  S.folders.filter(d => d.name !== here).forEach(d => items.push({ label: d.name, run: to(d.name) }));
  items.push("-", { label: L("m_newfolder"), run: async () => { hideMenu(); const n = await ask(L("dlg_newfolder"), ""); if (n) { S.picked.clear(); gridSig = ""; send({ cmd: "move", paths: targets, folder: n, create: true }); } } });
  showMenu(items, x, y);
}
document.addEventListener("contextmenu", e => {
  if (e.target.closest("input[type=text],input[type=search],textarea")) return;
  e.preventDefault();
  const it = e.target.closest("#grid .item"), f = it && S.files.find(x => x.path === it.dataset.path);
  if (!f) { hideMenu(); return; }
  const r = it.getBoundingClientRect(), x = e.clientX || r.left + 12, y = e.clientY || r.top + 12;
  itemMenu(f, S.picked.has(f.path) ? [...S.picked] : [f.path], x, y);
});
document.addEventListener("click", e => { if (!ctx.hidden && !ctx.contains(e.target)) hideMenu(); });
addEventListener("blur", hideMenu); addEventListener("resize", hideMenu);
$("#main").addEventListener("scroll", hideMenu);

// a small name dialog (window.prompt is not styled and not translated)
function ask(title, value) {
  return new Promise(res => {
    const d = $("#dlg"), i = $("#dlgin");
    $("#dlgt").textContent = title; i.value = value || ""; d.returnValue = "";
    d.onclose = () => res(d.returnValue === "ok" ? i.value.trim() : null);
    d.showModal(); i.focus(); i.select();
  });
}
$("#dlgno").onclick = () => $("#dlg").close("cancel");
async function renameFile(f) {
  const stem = f.name.replace(/\.[^.]*$/, ""), n = await ask(L("dlg_rename"), stem);
  if (n && n !== stem) send({ cmd: "rename", path: f.path, name: n });
}
async function newFolder() { const n = await ask(L("dlg_newfolder"), ""); if (n) send({ cmd: "mkdir", name: n }); }
async function renameFolder() {
  const n = await ask(L("dlg_renamefolder"), S.folder);
  if (n && n !== S.folder) { send({ cmd: "mvdir", from: S.folder, to: n }); S.folder = n; }
}
function deleteFolder() { send({ cmd: "rmdir", name: S.folder }); S.folder = "*"; }

function renderControls() {
  const s = screen(), cfg = S.cfg, f = currentFile();
  $("#nowon").textContent = L("now_on", { screen: s ? screenName(s) : "" }) + " · " + (cfg.paused ? L("paused") : f ? f.split(/[\\/]/).pop() : L("now_none"));
  $("#b-pause").textContent = L(cfg.paused ? "resume" : "pause");
  const fit = $("#fit"), sc = (s && cfg.screens[s.id]) || {}, cur = sc.fit || "Fill";
  fit.replaceChildren(...FITS.map(v => h("option", { value: v }, L("fit_" + v))));
  fit.value = cur;
  // the options that mean something for this mode
  $("#f-anchor").hidden = cur === "Stretch" || cur === "Span";
  $("#f-zoom").hidden = cur !== "Fill";
  $("#f-bg").hidden = cur !== "Fit" && cur !== "Center";
  $("#spannote").hidden = cur !== "Span";
  const anc = sc.anchor || "Center";
  $("#anchor").replaceChildren(...ANCHORS.map(v => h("button", { type: "button", title: L("anc_" + v), "aria-label": L("anc_" + v), "aria-pressed": String(v === anc), onclick: () => s && setCfg(["screens", s.id, "anchor"], v) })));
  const z = sc.zoom || 100;
  if (document.activeElement !== $("#zoom")) $("#zoom").value = z;
  $("#zoomv").textContent = z + "%";
  $("#bgc").value = /^#[0-9a-f]{6}$/i.test(sc.bg || "") ? sc.bg : "#000000";
  $("#blur").checked = !!sc.blur;
  $("#bgc").disabled = !!sc.blur;
  const q = $("#quality");
  q.replaceChildren(...["Low", "Balanced", "High"].map(v => h("button", { type: "button", "aria-pressed": String(cfg.quality === v), onclick: () => setCfg(["quality"], v) }, L("q_" + v))));
  $$("input[data-k]").forEach(i => { i.checked = !!getK(cfg, i.dataset.k); });
  $$("select[data-act]").forEach(sel => {
    sel.replaceChildren(...["Keep", "Mute", "Pause", "Stop"].map(v => h("option", { value: v }, L("act_" + v))));
    sel.value = getK(cfg, sel.dataset.act);
  });
  const vol = $("#vol"), sv = $("#svol");
  if (document.activeElement !== vol) vol.value = cfg.audio.volume;
  $("#volv").textContent = vol.value + "%";
  $("#scrname").textContent = L("au_screen", { screen: s ? screenName(s) : "" });
  $("#smute").checked = !!sc.muted;
  if (document.activeElement !== sv) sv.value = sc.volume == null ? cfg.audio.volume : sc.volume;
  $("#svolv").textContent = sc.volume == null ? L("au_follow") : sv.value + "%";
  $("#petkind").replaceChildren(...["Auto", "Frog", "Penguin", "Lizard", "Cricket"].map(v => h("button", { type: "button", "aria-pressed": String(cfg.pet.kind === v), onclick: () => setCfg(["pet", "kind"], v) }, L("pet_" + v))));
  $$("#s-pet .tog input").forEach(i => { if (i.dataset.k !== "pet.enabled") i.closest(".tog").classList.toggle("dis", !cfg.pet.enabled); });
  $("#petkind").closest(".tog").classList.toggle("dis", !cfg.pet.enabled);
  for (const [id, key] of [["peteat", "eat"], ["pettalk", "talk"]]) {
    $("#" + id).replaceChildren(...["Rare", "Normal", "Often"].map(v => h("button", { type: "button", "aria-pressed": String(cfg.pet[key] === v), onclick: () => setCfg(["pet", key], v) }, L("pet_freq_" + v))));
    $("#" + id).closest(".tog").classList.toggle("dis", !cfg.pet.enabled);
  }
  $$("input[data-num]").forEach(i => {
    const v = getK(cfg, i.dataset.num);
    if (document.activeElement !== i) i.value = v;
    const o = document.querySelector(`output[data-for="${i.dataset.num}"]`);
    if (o) o.textContent = i.dataset.num === "pet.count" ? String(v) : v + "%";
  });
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
  applyStatic(); renderSections(); renderScreens(); renderLibBar(); renderGrid(); renderControls(); renderOnline(); renderWe(); renderLinks();
}

// ---- messages from Rust ----
window.njw = {
  recv(m) {
    switch (m.type) {
      case "init": Object.assign(S, { cfg: m.cfg, screens: m.screens, files: m.files, folders: m.folders || [], autoAr: m.autoAr, running: m.running, version: m.version }); render(); send({ cmd: "ready" }); break;
      case "cfg": S.cfg = m.cfg; S.files = m.files; S.folders = m.folders || []; gridSig = ""; render(); break;
      case "libop": {
        S.libmsg = m.ok ? L(m.key, { n: m.n }) + (m.failed ? " · " + L("lib_msg_failed", { n: m.failed }) : "") : L(m.key);
        $("#libmsg").textContent = S.libmsg; $("#libmsg").classList.toggle("err", !m.ok);
        clearTimeout(S.libmsgT); S.libmsgT = setTimeout(() => { S.libmsg = ""; $("#libmsg").textContent = ""; }, 8000); break;
      }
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
$("#libq").oninput = e => { S.q = e.target.value; renderGrid(); };
$("#sortkey").onchange = e => setCfg(["lib_sort", "key"], e.target.value);
$("#sortdir").onclick = () => { const so = S.cfg.lib_sort; if (so.key === "Random") setCfg(["lib_sort", "key"], "Random"); else setCfg(["lib_sort", "desc"], !so.desc); };
$("#fit").onchange = e => {
  const s = screen(), v = e.target.value; if (!s) return;
  if (v === "Span") { const f = currentFile(); S.screens.forEach(x => { setCfg(["screens", x.id, "fit"], "Span"); if (f) setCfg(["screens", x.id, "file"], f); }); }
  else setCfg(["screens", s.id, "fit"], v);
};
$("#zoom").oninput = e => { $("#zoomv").textContent = e.target.value + "%"; };
$("#zoom").onchange = e => { const s = screen(); if (s) setCfg(["screens", s.id, "zoom"], Number(e.target.value)); };
$("#bgc").onchange = e => { const s = screen(); if (s) setCfg(["screens", s.id, "bg"], e.target.value); };
$("#blur").onchange = e => { const s = screen(); if (s) setCfg(["screens", s.id, "blur"], e.target.checked); };
$$("select[data-act]").forEach(sel => { sel.onchange = () => setCfg(sel.dataset.act.split("."), sel.value); });
$("#vol").oninput = e => { $("#volv").textContent = e.target.value + "%"; };
$("#vol").onchange = e => setCfg(["audio", "volume"], +e.target.value);
$("#smute").onchange = e => { const s = screen(); if (s) setCfg(["screens", s.id, "muted"], e.target.checked); };
$("#svol").oninput = e => { $("#svolv").textContent = e.target.value + "%"; };
$("#svol").onchange = e => { const s = screen(); if (s) setCfg(["screens", s.id, "volume"], +e.target.value); };
$("#svolf").onclick = () => { const s = screen(); if (s) setCfg(["screens", s.id, "volume"], null); };
$$("input[data-k]").forEach(i => i.addEventListener("change", () => setCfg(i.dataset.k.split("."), i.checked)));
$$("input[data-num]").forEach(i => i.addEventListener("input", () => {
  const o = document.querySelector(`output[data-for="${i.dataset.num}"]`);
  if (o) o.textContent = i.dataset.num === "pet.count" ? i.value : i.value + "%";
  clearTimeout(i._t); i._t = setTimeout(() => setCfg(i.dataset.num.split("."), Number(i.value)), 150);
}));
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
  if (e.key === "Escape") { if (!ctx.hidden) hideMenu(); else if (!$("#dlg").open) send({ cmd: "close" }); return; }
  if (e.key === "Delete" && !e.target.closest("input,select,textarea,dialog")) {
    const it = document.activeElement && document.activeElement.closest && document.activeElement.closest("#grid .item");
    const paths = S.picked.size ? [...S.picked] : it ? [it.dataset.path] : [];
    if (paths.length) { removeFiles(paths); e.preventDefault(); }
    return;
  }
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
