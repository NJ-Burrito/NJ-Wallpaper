// Shared sprite engine for the three site concepts. Draws cells of the app's own sheets (assets/pets/*.png, 160 px cells).
// Columns: 8 headings clockwise from "faces up" (frog, cricket, lizard); penguin: 0 front, 1 side, 2 back.
const ART = {
  frog:    { cols: 8, rows: 6,  hop: true,  r: { idle: 0, crouch: 1, launch: 2, air: 3, land: 4, eat: 5, sleep: 0 } },
  cricket: { cols: 8, rows: 12, hop: true,  r: { idle: 0, crouch: 3, launch: 4, air: 4, land: 3, eat: 5, sleep: 10, write: 11 } },
  lizard:  { cols: 8, rows: 7,  hop: false, r: { idle: 0, walk: [1, 2, 3, 4], eat: 5, sleep: 0 } },
  penguin: { cols: 3, rows: 10, hop: false, r: { idle: 0, walk: [1, 0, 2, 0], eat: 4, sleep: 9 } },
};
const REDUCED = matchMedia('(prefers-reduced-motion: reduce)').matches;
const wait = ms => new Promise(r => setTimeout(r, ms));

class Pet {
  constructor(layer, species, x, y, size = 96, base = 'assets/') {
    this.base = base; this.size = size; this.x = x; this.y = y; this.col = 4; this.flip = false; this.busy = false;
    this.el = document.createElement('div'); this.el.className = 'pet';
    Object.assign(this.el.style, { position: 'absolute', width: size + 'px', height: size + 'px', left: 0, top: 0,
      backgroundRepeat: 'no-repeat', willChange: 'transform', touchAction: 'none' });
    layer.appendChild(this.el);
    this.setSpecies(species); this.place();
  }
  setSpecies(s) {
    this.species = s; this.a = ART[s];
    this.el.style.backgroundImage = `url(${this.base}${s}.png)`;
    this.el.style.backgroundSize = `${this.a.cols * this.size}px ${this.a.rows * this.size}px`;
    this.col = s === 'penguin' ? 0 : 4; this.cell('idle');
  }
  cell(name, i = 0) {
    let row = this.a.r[name]; if (Array.isArray(row)) row = row[i % row.length]; if (row === undefined) row = 0;
    this.row = row;
    this.el.style.backgroundPosition = `${-this.col * this.size}px ${-row * this.size}px`;
  }
  face(dx, dy) {
    if (Math.hypot(dx, dy) < 1) return;
    const deg = (Math.atan2(dy, dx) * 180 / Math.PI + 90 + 360) % 360;
    if (this.species === 'penguin') {
      this.flip = dx < 0;
      this.col = Math.abs(dy) > Math.abs(dx) * 1.2 ? (dy > 0 ? 0 : 2) : 1;
      this.rot = 0;
    } else {
      this.col = Math.round(deg / 45) % 8; this.flip = false;
      this.rot = deg - this.col * 45; if (this.rot > 180) this.rot -= 360;
    }
    this.el.style.backgroundPosition = `${-this.col * this.size}px ${-this.row * this.size}px`;
  }
  place(lift = 0, sx = 1, sy = 1) {
    const h = this.size / 2;
    this.el.style.transform = `translate(${this.x - h}px, ${this.y - h - lift}px) rotate(${this.rot || 0}deg) scale(${(this.flip ? -1 : 1) * sx}, ${sy})`;
    this.el.style.filter = lift > 2 ? `drop-shadow(0 ${lift * 0.5}px ${lift * 0.25}px rgba(0,0,0,.35))` : 'drop-shadow(0 3px 2px rgba(0,0,0,.35))';
  }
  anim(ms, step) {
    return new Promise(done => {
      if (REDUCED) { step(1); return done(); }
      const t0 = performance.now();
      const f = now => { const t = Math.min(1, (now - t0) / ms); step(t); t < 1 ? requestAnimationFrame(f) : done(); };
      requestAnimationFrame(f);
    });
  }
  async hop(tx, ty) {
    const x0 = this.x, y0 = this.y, d = Math.hypot(tx - x0, ty - y0);
    this.face(tx - x0, ty - y0);
    this.cell('crouch'); this.place(0, 1.08, 0.9); await wait(110);
    this.cell('launch'); await wait(60);
    await this.anim(Math.max(260, d * 1.6), t => {
      const e = t < .5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2;
      this.x = x0 + (tx - x0) * e; this.y = y0 + (ty - y0) * e;
      this.cell(t < .85 ? 'air' : 'land'); this.place(Math.sin(t * Math.PI) * Math.min(60, 18 + d * .25), 1 + Math.sin(t * Math.PI) * .08, 1 + Math.sin(t * Math.PI) * .08);
    });
    this.cell('land'); this.place(0, 1.1, .88); await wait(120);
    this.cell('idle'); this.place();
  }
  async walk(tx, ty) {
    const x0 = this.x, y0 = this.y, d = Math.hypot(tx - x0, ty - y0);
    this.face(tx - x0, ty - y0);
    await this.anim(d * 9, t => {
      this.x = x0 + (tx - x0) * t; this.y = y0 + (ty - y0) * t;
      this.cell('walk', Math.floor(t * d / 14)); this.place();
    });
    this.cell('idle'); this.place();
  }
  async go(tx, ty) {
    if (!this.a.hop) return this.walk(tx, ty);
    let d = Math.hypot(tx - this.x, ty - this.y);
    while (d > 4) {
      const k = Math.min(1, 150 / d);
      await this.hop(this.x + (tx - this.x) * k, this.y + (ty - this.y) * k);
      d = Math.hypot(tx - this.x, ty - this.y);
    }
  }
}

function bubble(layer, x, y, text, ms = 2600) {
  const b = document.createElement('div'); b.className = 'bubble'; b.textContent = text;
  b.style.left = x + 'px'; b.style.top = y + 'px'; layer.appendChild(b);
  setTimeout(() => b.remove(), ms); return b;
}
