// film copy of docs/site/pet.js without its clock-driven helpers (anim, travel, hop, jiggle, grab, scribble)
// The app's pets on a web page: the same sprite sheets, the same live eyes, cheeks, shadows and gaits.
// Numbers come from src/pet/draw.rs (art, layout, eyes) and src/pet/brain.rs (Gait, leap, walk); keep them in step.
// Sheets: docs/site/pets/*.webp, made by tools/site-sprites.py. Columns: 8 headings clockwise from "faces up"; penguin: front, side, back.
const UNITS = 280, K = 0.8, G = 900 * K; // art units per cell; page px per app logical unit; gravity in px/s²
const ART = {
  frog:    { cols: 8, rows: 6,  size: 150, eyes: [[71, 57], [129, 57]], es: 1, lid: '#F59A2C', shadow: [36, 34, 3.75], snout: 66,
             r: { idle: 0, crouch: 1, launch: 2, air: 3, land: 4, eat: 5, held: [3, 2] }, gait: 'leap', max: 210, apex: 3 },   // long, high leaps
  cricket: { cols: 8, rows: 12, size: 120, eyes: [[85, 42], [115, 42]], es: 1.15, lid: '#A2CC4A', shadow: [33, 17, 0], snout: 75,
             r: { idle: 0, walk: [1, 0, 2, 0], crouch: 3, launch: 4, air: 4, land: 3, eat: [5, 7], sleep: 10, held: [1, 2], chirp: [8, 6, 9, 6] }, gait: 'leap', max: 56, apex: 4 }, // small hops
  lizard:  { cols: 8, rows: 7,  size: 130, eyes: [[80, 34.6], [120, 34.6]], es: 0.85, lid: '#E5752F', shadow: [50, 21, 6], snout: 87.4,
             r: { idle: 0, walk: [1, 2, 3, 4], eat: 5, held: [1, 3], hold: 6 }, gait: 'scurry', speed: 240, stride: 44.6 },
  penguin: { cols: 3, rows: 10, size: 120, stand: true, eyes: [[80, 90], [120, 90]], side: [128, 90], es: 0.95, lid: '#5B74A8', feet: 83, body: 28,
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
    if (a.stand && (this.col === 2 || this.row > 3)) return;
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
        const d = 2.6 * s * u, cx = lr[0] * d, cy = lr[1] * d;
        mk('ellipse', { cx, cy, rx: 5.2 * s * u, ry: 6.4 * s * u, fill: '#1C150F' }, g);
        mk('circle', { cx: cx - 1.8 * s * u, cy: cy - 3 * s * u, r: 1.8 * s * u, fill: '#fff', 'fill-opacity': .95 }, g);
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
  // (the live page's timed helpers are left out: the film computes every pose from the time)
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
