// The app's pets on a web page: the same sprite sheets, the same live eyes, cheeks, shadows and gaits.
// Numbers come from src/pet/draw.rs (art, layout, eyes) and src/pet/brain.rs (Gait, leap, walk); keep them in step.
// Sheets: docs/site/pets/*.webp, made by tools/site-sprites.py. Columns: 8 headings clockwise from "faces up"; penguin: front, side, back.
const UNITS = 280, K = 0.8, G = 900 * K; // art units per cell; page px per app logical unit; gravity in px/s²
const ART = {
  frog:    { cols: 8, rows: 17, size: 166, eyes: [[72.9, 59.4], [127.1, 59.4]], es: 1.52, pupil: 11.4, lid: '#E9651B', shadow: [36, 34, -1.56], snout: 59, shut: [11],
             r: { idle: 0, crouch: [6, 1], launch: [7, 2, 8], air: [3, 3, 9], land: [4, 10], eat: 5, held: [3, 2], sleep: 11 }, gait: 'leap', max: 210, apex: 3 },   // long, high leaps
  cricket: { cols: 8, rows: 16, size: 120, eyes: [[77.2, 50], [122.8, 50]], es: 2.1, pupil: 13.6, lid: '#7EC22A', shadow: [33, 20, 0], snout: 75, shut: [],
             r: { idle: 0, walk: [1, 12, 2, 13], crouch: [0, 3], launch: 14, air: 4, land: [15, 3], eat: [5, 7], sleep: 10, held: [1, 2], chirp: [8, 6, 9, 6] }, gait: 'leap', max: 56, apex: 4 }, // small hops
  lizard:  { cols: 8, rows: 12, size: 130, eyes: [[71, 40.3], [129, 40.3]], es: 1.8, pupil: 10.6, lid: '#F7A51C', shadow: [50, 21, 6], snout: 87.4, shut: [11],
             r: { idle: 0, walk: [1, 7, 2, 8, 3, 9, 4, 10], eat: 5, held: [1, 3], hold: 6, sleep: 11 }, gait: 'scurry', speed: 240, stride: 44.6 },
  penguin: { cols: 3, rows: 12, size: 120, stand: true, eyes: [[78, 93.5], [122, 93.5]], side: [126, 90], es: 1.85, pupil: 10.5, lid: '#F3E5D3', feet: 83, body: 28, shut: [4, 5, 6, 9],
             r: { idle: 0, flap: 3, eat: [4, 5], slide: 6, held: [7, 3], sleep: 9 }, gait: 'waddle', speed: 45, stride: 22 },
};
const REDUCED = matchMedia('(prefers-reduced-motion: reduce)').matches;
const wait = ms => new Promise(r => setTimeout(r, ms));
const ease = t => t < .5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2;
const sfx = n => window.petSfx && window.petSfx(n);
const PETS = new Set();
const SVG = 'http://www.w3.org/2000/svg';
const mk = (tag, attrs, parent) => { const e = document.createElementNS(SVG, tag); for (const k in attrs) e.setAttribute(k, attrs[k]); parent && parent.appendChild(e); return e; };

class Pet {
  constructor(layer, species, x, y, base = 'site/pets/') {
    this.layer = layer; this.base = base; this.x = x; this.y = y; this.head = Math.PI / 2;
    this.lift = 0; this.sq = 0; this.cyc = 0; this.wig = 0; this.walking = false; this.busy = false; this.asleep = false; this.look = [0, 0.4];
    this.sh = document.createElement('div'); this.sh.className = 'pet-shadow';
    this.el = document.createElement('div'); this.el.className = 'pet';
    this.spr = document.createElement('div');
    this.eyes = mk('svg', { class: 'pet-eyes' });
    Object.assign(this.sh.style, { position: 'absolute', left: 0, top: 0, borderRadius: '50%', pointerEvents: 'none',
      background: 'radial-gradient(closest-side,rgba(0,0,0,.26) 60%,rgba(0,0,0,.13) 82%,transparent)' });
    Object.assign(this.el.style, { position: 'absolute', left: 0, top: 0, willChange: 'transform', touchAction: 'none' });
    for (const e of [this.spr, this.eyes]) Object.assign(e.style, { position: 'absolute', inset: 0, width: '100%', height: '100%', backgroundRepeat: 'no-repeat', pointerEvents: 'none', overflow: 'visible' });
    this.el.append(this.spr, this.eyes);
    layer.append(this.sh, this.el);
    this.setSpecies(species);
    PETS.add(this);
  }
  setSpecies(s) {
    this.species = s; this.a = ART[s]; const a = this.a;
    this.px = a.size * K; this.u = this.px / UNITS; this.feet = a.stand ? a.feet / UNITS * this.px : 0;
    this.el.style.width = this.el.style.height = this.px + 'px';
    this.spr.style.backgroundImage = `url(${this.base}${s}.webp)`;
    this.spr.style.backgroundSize = `${a.cols * this.px}px ${a.rows * this.px}px`;
    this.el.querySelectorAll('.cheek').forEach(c => c.remove()); this.cheeks = null;
    if (s === 'frog') this.cheeks = [0, 1].map(i => { const c = document.createElement('div'); c.className = 'cheek';
      Object.assign(c.style, { position: 'absolute', inset: 0, backgroundImage: `url(${this.base}frogcheeks.webp)`, backgroundRepeat: 'no-repeat',
        backgroundSize: `${8 * this.px}px ${2 * this.px}px`, pointerEvents: 'none' }); this.spr.after(c); return c; });
    this.row = 0; this.face(0, 1); this.cell('idle'); this.place();
  }
  // which picture: a name from ART.r (an array cycles with i)
  cell(name, i = 0) {
    let row = this.a.r[name]; if (Array.isArray(row)) row = row[((i % row.length) + row.length) % row.length]; if (row === undefined) row = 0;
    this.row = row; this.paint();
  }
  // heading on screen (radians, 0 = right, π/2 = towards the viewer), like Pose::heading
  face(dx, dy) {
    if (Math.hypot(dx, dy) < 0.5) return;
    this.head = Math.atan2(dy, dx);
    const deg = ((this.head * 180 / Math.PI + 90) % 360 + 360) % 360;
    if (this.a.stand) {
      const sn = Math.sin(this.head), cs = Math.cos(this.head), side = Math.abs(sn) <= 0.5;
      this.col = this.row === 9 || sn > 0.5 ? 0 : side ? 1 : 2; this.flip = side && cs < 0; this.rest = 0;
    } else {
      this.col = Math.round(deg / 45) % 8; this.flip = false;
      this.rest = deg - this.col * 45; if (this.rest > 180) this.rest -= 360;
    }
    this.paint();
  }
  paint() {
    const p = this.px;
    if (this.a.stand && this.row === 9) this.col = 0; // asleep: the front view whichever way it faced
    this.spr.style.backgroundPosition = `${-this.col * p}px ${-this.row * p}px`;
    if (this.cheeks) this.cheeks.forEach((c, i) => c.style.backgroundPosition = `${-this.col * p}px ${-i * p}px`);
    this.drawEyes();
  }
  // draw.rs: pupils that follow the look vector, or closed lids (an arch when happy, a bowl when asleep); the penguin's back and baked rows have none
  drawEyes() {
    const a = this.a, u = this.u, s = a.es, h = this.px / 2;
    this.eyes.setAttribute('viewBox', `0 0 ${this.px} ${this.px}`);
    this.eyes.replaceChildren();
    if (a.stand && this.col === 2 || a.shut.includes(this.row)) return; // the penguin's back, and the rows whose eyes are painted shut
    const ang = a.stand ? 0 : this.col * 45, rad = ang * Math.PI / 180;
    const list = a.stand && this.col === 1 ? [a.side] : a.eyes;
    let [lx, ly] = this.look; if (this.flip) lx = -lx;
    const r = this.rest * Math.PI / 180, lr = [lx * Math.cos(-rad - r) - ly * Math.sin(-rad - r), lx * Math.sin(-rad - r) + ly * Math.cos(-rad - r)];
    for (const [ex, ey] of list) {
      const ox = (ex - 100) * u, oy = (ey - 100) * u;
      const g = mk('g', { transform: `translate(${h + ox * Math.cos(rad) - oy * Math.sin(rad)} ${h + ox * Math.sin(rad) + oy * Math.cos(rad)}) rotate(${ang})` }, this.eyes);
      if (this.asleep || this.closed) {
        mk('ellipse', { rx: 8.9 * s * u, ry: 9.7 * s * u, fill: a.lid }, g);
        const dip = this.closed === 'happy' ? -3.4 : 2.6;
        mk('polyline', { points: `${-6 * s * u},${-.5 * s * u} 0,${dip * s * u} ${6 * s * u},${-.5 * s * u}`, fill: 'none', stroke: '#2A2118', 'stroke-width': 2 * u, 'stroke-linecap': 'round' }, g);
      } else {
        const d = 2.4 * u, cx = lr[0] * d, cy = lr[1] * d, p = a.pupil * u, b = -rad, at = (x, y) => [cx + (x * Math.cos(b) - y * Math.sin(b)) * p, cy + (x * Math.sin(b) + y * Math.cos(b)) * p];
        mk('circle', { cx, cy, r: p, fill: '#1C150F' }, g);
        for (const [x, y, q, o] of [[-.36, -.38, .27, .97], [.36, .36, .12, .8]]) { const [hx, hy] = at(x, y); mk('circle', { cx: hx, cy: hy, r: q * p, fill: '#fff', 'fill-opacity': o }, g); } // the light stays at the top left
      }
    }
  }
  lookAt(dx, dy) { const d = Math.hypot(dx, dy) || 1; this.look = [dx / d, dy / d]; this.drawEyes(); }
  // draw.rs layout(): squash and stretch along the body, a lifted body moves up-left and grows; the penguin rolls about its planted foot
  place() {
    const a = this.a, h = this.px / 2, L = this.lift, along = 1 + this.sq * 0.5, across = 1 - this.sq * 0.25;
    if (a.stand) {
      const roll = this.walking ? 0.14 * Math.sin(this.cyc) : this.wig, sway = this.walking ? 3 * K * Math.sin(this.cyc) : 0;
      this.el.style.transformOrigin = `${h}px ${h + this.feet}px`;
      this.el.style.transform = `translate(${this.x + sway - h}px,${this.y - L - this.feet - h}px) rotate(${roll}rad) scale(${(this.flip ? -1 : 1) * across},${along})`;
      const sh = Math.max(0.6, 1 - L / K / 160), rx = a.body * 0.9 * K * sh, ry = a.body * 0.24 * K;
      Object.assign(this.sh.style, { width: 2 * rx + 'px', height: 2 * ry + 'px', transform: `translate(${this.x + sway - rx}px,${this.y - ry}px)` });
    } else {
      const grow = 1 + L / K / 260, hd = this.col * 45 - 90 + this.rest;
      this.el.style.transformOrigin = '50% 50%';
      this.el.style.transform = `translate(${this.x - L * 0.25 - h}px,${this.y - L * 0.6 - h}px) rotate(${hd}deg) scale(${along * grow},${across * grow}) rotate(${-hd}deg) rotate(${this.rest + this.wig * 57.3}deg)`;
      const [hl, hw, shift] = a.shadow, up = L / K, shr = Math.max(0.55, 1 - up / 160), rad = hd * Math.PI / 180;
      const cx = this.x + (3 + up * 0.35) * K - Math.cos(rad) * shift * K, cy = this.y + (5 + up * 0.45) * K - Math.sin(rad) * shift * K;
      const rx = hl * K * shr, ry = hw * K * shr;
      Object.assign(this.sh.style, { width: 2 * rx + 'px', height: 2 * ry + 'px', transform: `translate(${cx - rx}px,${cy - ry}px) rotate(${hd}deg)` });
    }
  }
  anim(ms, step) {
    return new Promise(done => {
      if (REDUCED) { step(1); return done(); }
      const t0 = performance.now();
      const f = now => { if (!this.el.isConnected) return done(); const t = Math.min(1, (now - t0) / ms); step(t); t < 1 ? requestAnimationFrame(f) : done(); };
      requestAnimationFrame(f);
    });
  }
  // the frog's rump cheeks jiggle after a landing: bulge along the body, narrow across, settle (a damped spring)
  jiggle() {
    if (!this.cheeks || REDUCED) return;
    const ang = this.col * 45, rad = ang * Math.PI / 180, h = this.px / 2, u = this.u;
    this.cheeks.forEach((c, i) => {
      const ox = ([84.6, 115.4][i] - 100) * u, oy = 36.9 * u;
      c.style.transformOrigin = `${h + ox * Math.cos(rad) - oy * Math.sin(rad)}px ${h + ox * Math.sin(rad) + oy * Math.cos(rad)}px`;
    });
    const ch = this.cheeks, t0 = performance.now(), f = now => { // the frog may turn into another animal mid-jiggle
      const t = (now - t0) / 1000, j = 0.22 * Math.exp(-6 * t) * Math.cos(18 * t + 0.3 * 0);
      ch.forEach((c, i) => c.style.transform = `rotate(${ang}deg) scale(${1 - j * 0.5},${1 + j * (i ? 0.9 : 1.1)}) rotate(${-ang}deg)`);
      if (t < 0.9 && this.el.isConnected && this.cheeks === ch) requestAnimationFrame(f); else ch.forEach(c => c.style.transform = '');
    };
    requestAnimationFrame(f);
  }
  // travel to (tx, ty) in the animal's own gait. `ms` fits the whole trip into that time (each gait keeps its rhythm), `onT(t)` runs each frame.
  travel(tx, ty, ms, onT) {
    const a = this.a, x0 = this.x, y0 = this.y, D = Math.hypot(tx - x0, ty - y0);
    this.asleep = false; this.closed = null;
    if (D < 1) { onT && onT(1); return Promise.resolve(); }
    this.face(tx - x0, ty - y0); this.look = [Math.cos(this.head), Math.sin(this.head)];
    const at = k => [x0 + (tx - x0) * k, y0 + (ty - y0) * k];
    let run;
    if (a.gait === 'leap') {
      // brain.rs leap(): crouch 0.18 s, a ballistic arc (air time √(2d/g)), land 0.14 s with an overshoot, a pause, again
      const n = Math.max(1, Math.ceil(D / (a.max * K))), leg = D / n, apex = leg / a.apex;
      const ph = [0.18, Math.sqrt(2 * leg / G), 0.14, 0.35], one = ph.reduce((s, v) => s + v);
      const total = ms || n * one * 1000, jumped = new Set(), landed = new Set();
      run = t => {
        const tt = t * n, k = Math.min(n - 1, Math.floor(tt)), w = (tt - k) * one, s0 = at(k / n), s1 = at((k + 1) / n);
        if (w < ph[0]) { [this.x, this.y] = s0; this.lift = 0; this.sq = -0.24 * ease(w / ph[0]); this.cell('crouch', w < ph[0] / 2 ? 0 : 1); }
        else if (w < ph[0] + ph[1]) {
          const u = (w - ph[0]) / ph[1];
          if (!jumped.has(k)) { jumped.add(k); sfx(this.species + '_jump'); }
          this.x = s0[0] + (s1[0] - s0[0]) * u; this.y = s0[1] + (s1[1] - s0[1]) * u;
          this.lift = 4 * apex * u * (1 - u); this.sq = 0.25 * Math.max(0, 1 - 2 * u);
          this.leapCell(u);
        } else {
          const lt = w - ph[0] - ph[1];
          if (!landed.has(k)) { landed.add(k); sfx(this.species + '_land'); this.jiggle(); }
          [this.x, this.y] = s1; this.lift = 0; this.sq = -0.28 * Math.exp(-9 * lt) * Math.cos(16 * lt);
          if (lt < ph[2] + .06) this.cell('land', lt < .1 ? 0 : 1); else this.cell('idle');
        }
        this.place();
      };
      return this.anim(total, t => { run(t); onT && onT(t); }).then(() => this.settle());
    }
    if (a.gait === 'scurry') {
      // brain.rs Scurry: a quick run (eased in and out) then a freeze; short fast steps, the legs cycle with the distance
      const per = 86, n = Math.max(1, Math.ceil(D / per)), total = ms || n * 1100, stride = a.stride * K;
      sfx('lizard_scuttle');
      run = t => {
        const tt = t * n, k = Math.min(n - 1, Math.floor(tt)), w = tt - k, u = Math.min(1, w / 0.45);
        const e = (k + (1 - Math.cos(Math.PI * u)) / 2) / n; [this.x, this.y] = at(e);
        this.cyc = e * D / stride * 2 * Math.PI;
        if (u < 1) this.cell('walk', Math.floor((this.cyc % (2 * Math.PI)) / (Math.PI / 4))); else this.cell('idle');
        this.place();
      };
      return this.anim(total, t => { run(t); onT && onT(t); }).then(() => this.settle());
    }
    // brain.rs Waddle: an even walk; the body rolls from foot to foot and sways (draw.rs), the feet alternate with the step cycle
    const total = ms || D / 110 * 1000, stride = a.stride * K;
    this.walking = true;
    return this.anim(total, t => {
      [this.x, this.y] = at(t); this.cyc = t * D / stride * 2 * Math.PI;
      const s = Math.sin(this.cyc); this.row = s > 0.6 ? 1 : s > 0.2 ? 10 : s < -0.6 ? 2 : s < -0.2 ? 11 : 0; this.face(tx - x0, ty - y0); this.place();
      onT && onT(t);
    }).then(() => { this.walking = false; this.settle(); });
  }
  settle() { this.lift = 0; this.sq = 0; this.cell('idle'); this.place(); }
  go(tx, ty) { return this.travel(tx, ty); }
  // the pictures of a leap, u = 0 off the ground .. 1 back on it (an animal with fewer of them shows the same one longer)
  leapCell(u) {
    if (!this.a.r.launch) return this.cell('idle');
    if (u < .28) this.cell('launch', u < .07 ? 0 : u < .18 ? 1 : 2); else if (u < .84) this.cell('air', u < .68 ? 0 : 2); else this.cell('land', 0);
  }
  // the on-the-spot jump when clicked (brain.rs JUMP = 30 units)
  async hop() {
    const apex = 30 * K, air = 2 * Math.sqrt(2 * apex / G);
    if (this.a.stand) { this.cell('flap'); } else { this.cell('crouch'); }
    await this.anim(180, t => { this.sq = -0.24 * ease(t); this.place(); });
    if (this.a.gait === 'leap') sfx(this.species + '_jump');
    await this.anim(air * 1000, t => { this.lift = 4 * apex * t * (1 - t); this.sq = 0.2 * Math.max(0, 1 - 2 * t); if (!this.a.stand) this.leapCell(t); this.place(); });
    this.jiggle();
    await this.anim(200, t => { this.lift = 0; this.sq = -0.28 * Math.exp(-9 * t * .2) * Math.cos(16 * t * .2); this.place(); });
    this.settle();
  }
  // eat food at (fx, fy): the frog's tongue flicks (draw.rs tongue_ext), the others bite, nibble or dip
  async eat(fx, fy) {
    this.face(fx - this.x, fy - this.y);
    if (this.species === 'frog') {
      const sx = this.x + Math.cos(this.head) * this.a.snout * this.u, sy = this.y + Math.sin(this.head) * this.a.snout * this.u;
      const len = Math.max(8, Math.hypot(fx - sx, fy - sy)), tg = document.createElement('div');
      Object.assign(tg.style, { position: 'absolute', left: sx + 'px', top: sy - 3 + 'px', height: '6px', width: len + 'px', borderRadius: '3px', background: '#E06A7A',
        transformOrigin: '0 50%', transform: `rotate(${this.head}rad) scaleX(0)`, zIndex: 3, pointerEvents: 'none' });
      this.layer.appendChild(tg); this.cell('eat');
      const ext = t => t < .05 ? 0 : t < .17 ? 1 - (1 - (t - .05) / .12) ** 2 : t < .28 ? 1 : t < .42 ? 1 - ease((t - .28) / .14) : 0;
      await this.anim(500, t => tg.style.transform = `rotate(${this.head}rad) scaleX(${ext(t * .5)})`);
      tg.remove();
    } else {
      const n = this.species === 'cricket' ? 8 : 3;
      for (let i = 0; i < n; i++) { this.cell('eat', i); await wait(this.species === 'cricket' ? 200 : 260); }
    }
    this.settle(); this.face(0, 1);
  }
  // README: pick it up and it dangles under the cursor and kicks its legs; let go and it falls and lands with a squash
  grab() { this.held = true; this.busy = true; this.asleep = false; this.closed = null; this.ground = this.y; this.t0 = performance.now(); this.face(0, 1); sfx('pickup'); }
  holdAt(px, py) {
    const y = py + (this.a.stand ? this.px * 0.1 : this.px * 0.32);
    if (y > this.ground) this.ground = y;
    const t = (performance.now() - this.t0) / 1000;
    this.x = px; this.y = this.ground; this.lift = this.ground - y; this.sq = 0.08;
    this.wig = (this.a.stand ? 0.15 : 0.12) * Math.sin(t * 17); this.cell('held', Math.floor(t * 8)); this.place();
  }
  async drop() {
    const h0 = this.lift, ms = Math.sqrt(2 * Math.max(h0, 1) / G) * 1000;
    this.wig = 0;
    await this.anim(ms, t => { this.lift = h0 * (1 - t * t); this.sq = 0.15; this.cell(this.a.r.air !== undefined ? 'air' : 'held', 0); this.place(); });
    sfx('drop'); this.jiggle();
    await this.anim(260, t => { this.lift = 0; this.sq = -0.3 * Math.exp(-6 * t) * Math.cos(12 * t); this.cell(this.a.r.land !== undefined ? 'land' : 'idle'); this.place(); });
    this.held = false; this.busy = false; this.settle(); this.face(0, 1);
  }
  sleep(on) { this.asleep = on; if (on) { this.face(0, 1); if (this.a.r.sleep !== undefined) this.cell('sleep'); else this.paint(); } else this.settle(); }
}

// the eyes follow the cursor, as in the app (pets that are walking look where they go)
addEventListener('pointermove', e => {
  for (const p of PETS) {
    if (!p.el.isConnected) { PETS.delete(p); continue; }
    if (p.busy || p.asleep || p.walking) continue;
    const r = p.el.getBoundingClientRect(); p.lookAt(e.clientX - (r.left + r.width / 2), e.clientY - (r.top + r.height / 2));
  }
}, { passive: true });

function bubble(layer, x, y, text, ms = 2600) {
  const b = document.createElement('div'); b.className = 'bubble'; b.textContent = text;
  b.style.left = x + 'px'; b.style.top = y + 'px'; layer.appendChild(b);
  const w = b.offsetWidth / 2 + 6; b.style.left = Math.min(Math.max(x, w), layer.clientWidth - w) + 'px'; // never past the screen's edge
  setTimeout(() => b.remove(), ms); return b;
}

// ---- the pets' scribbles: the pen paths of src/pet/scrawl.rs and tools.rs, drawn stroke by stroke
const ring = (cx, cy, rx, ry, n) => Array.from({ length: n + 1 }, (_, i) => { const a = i / n * 2 * Math.PI; return [cx + Math.cos(a) * rx, cy + Math.sin(a) * ry]; });
const arc = (cx, cy, rx, ry, a0, a1, n) => Array.from({ length: n + 1 }, (_, i) => { const a = a0 + (a1 - a0) * i / n; return [cx + Math.cos(a) * rx, cy + Math.sin(a) * ry]; });
const INK = {
  portrait: {
    frog: () => [ring(0, .1, .5, .34, 28), ring(-.24, -.28, .1, .1, 10), ring(.24, -.28, .1, .1, 10), arc(0, .1, .28, .14, .15 * Math.PI, .85 * Math.PI, 10)],
    lizard: () => { const top = x => .1 * Math.sin(x * 9), line = w => Array.from({ length: 15 }, (_, i) => { const x = .26 - .78 * i / 14; return [x, top(x) + w(x)]; });
      return [ring(.38, -.02, .13, .1, 12), line(() => 0), line(x => .2 * Math.min(1, Math.max(.05, (x + .52) / .78))),
        [[.14, .12], [.2, .3]], [[-.12, .1], [-.06, .28]], [[.12, -.02], [.22, -.14]], [[-.14, -.08], [-.2, -.2]], ring(.41, -.04, .02, .02, 6)]; },
    cricket: () => [ring(-.05, .05, .32, .17, 24), ring(.34, 0, .1, .1, 12), [[.4, -.08], [.46, -.25], [.5, -.4]], [[.38, -.08], [.3, -.25], [.15, -.38]],
      [[-.2, .18], [-.38, 0], [-.5, .3]], [[0, .2], [.05, .42]], [[.18, .18], [.26, .4]]],
    penguin: () => [ring(0, .05, .28, .44, 28), ring(0, .12, .17, .3, 20), ring(-.09, -.22, .03, .03, 8), ring(.09, -.22, .03, .03, 8),
      [[-.05, -.15], [.05, -.15], [0, -.08], [-.05, -.15]], [[-.28, -.05], [-.42, .15]], [[.28, -.05], [.42, .15]], [[-.12, .48], [-.2, .5]], [[.12, .48], [.2, .5]]],
  },
  mark: {
    frog: () => [arc(0, 0, .5, .5, .52, 2 * Math.PI - .52, 18), [[0, 0], [.5 * Math.cos(.52), .5 * Math.sin(.52)]]],
    lizard: () => [ring(0, 0, .22, .22, 14), ...Array.from({ length: 8 }, (_, i) => { const a = i * Math.PI / 4; return [[Math.cos(a) * .34, Math.sin(a) * .34], [Math.cos(a) * .5, Math.sin(a) * .5]]; })],
    cricket: () => [[[.15, .35], [.15, -.45]], [[.15, -.45], [.35, -.3], [.3, -.1]], ring(0, .38, .17, .12, 10)],
    penguin: () => [0, 1, 2].map(i => { const a = i * Math.PI / 3; return [[Math.cos(a) * .5, Math.sin(a) * .5], [-Math.cos(a) * .5, -Math.sin(a) * .5]]; }),
  },
  cross: () => [[[-.5, -.5], [-.17, -.18], [.17, .2], [.5, .5]], [[.5, -.5], [.17, -.17], [-.18, .18], [-.5, .5]]],
  anger: () => [0, 1, 2, 3].map(i => { const a = Math.PI / 4 + i * Math.PI / 2; return arc(0, 0, .4, .4, a - .6, a + .6, 6); }),
  heart: () => [Array.from({ length: 33 }, (_, i) => { const t = i / 32 * 2 * Math.PI; return [Math.sin(t) ** 3, -(13 * Math.cos(t) - 5 * Math.cos(2 * t) - 2 * Math.cos(3 * t) - Math.cos(4 * t)) / 16]; })],
};
// draw `paths` (unit coordinates) `z` px across at (cx, cy) into an <svg>, over `ms`; `tip(x, y)` gets the pen's position each frame
function scribble(svg, paths, cx, cy, z, color, ms, tip) {
  const els = paths.map(p => mk('path', { d: 'M' + p.map(([x, y]) => `${(cx + x * z).toFixed(1)} ${(cy + y * z).toFixed(1)}`).join('L'), fill: 'none', stroke: color,
    'stroke-width': 3.5, 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'stroke-opacity': .93 }, svg));
  const lens = els.map(e => e.getTotalLength()), sum = lens.reduce((s, v) => s + v, 0) || 1;
  els.forEach((e, i) => { e.style.strokeDasharray = lens[i]; e.style.strokeDashoffset = REDUCED ? 0 : lens[i]; });
  if (REDUCED) return Promise.resolve();
  return new Promise(done => {
    const t0 = performance.now(), f = now => {
      if (!svg.isConnected) return done();
      let left = Math.min(1, (now - t0) / ms) * sum;
      els.forEach((e, i) => { const d = Math.max(0, Math.min(lens[i], left)); e.style.strokeDashoffset = lens[i] - d;
        if (d > 0 && d < lens[i] && tip) { const p = e.getPointAtLength(d); tip(p.x, p.y); } left -= lens[i]; });
      now - t0 < ms ? requestAnimationFrame(f) : done();
    };
    requestAnimationFrame(f);
  });
}
