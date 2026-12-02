/*
 * NJ-Wallpaper hero GIF: two mock wallpapers, drawWallpaper(ctx, which, t, w, h).
 * Pure function of its arguments; every motion is periodic in LOOP = 9.6 s.
 *
 * Default avoided: purple-blue aurora blobs / glowing bokeh on a night gradient.
 * A = night pond (spring frog's home): flat water bands, a moon reflection cut
 *     into strips, ripple rings. Slow, radial motion.
 * B = noon wheat field (summer cricket's home): rotating flat sun-ray wedges,
 *     sliding cut-paper clouds, wind waves in the crop rows. Turning/sliding motion.
 * Flat tones and a few stepped alphas only, so a 256-colour GIF holds them.
 */
(function (root) {
  'use strict';
  var TAU = Math.PI * 2, LOOP = 9.6;

  // fixed-seed integer hash -> [0,1)
  function hash(n) {
    n = (n ^ 61) ^ (n >>> 16); n = (n + (n << 3)) | 0; n = n ^ (n >>> 4);
    n = Math.imul(n, 0x27d4eb2d); n = n ^ (n >>> 15);
    return (n >>> 0) / 4294967296;
  }
  function frac(x) { return x - Math.floor(x); }

  /* ---------- A: night pond ---------- */
  var A_BANDS = ['#16394d', '#133245', '#102b3c', '#0d2433', '#0b1d2a', '#091822'];
  var A_SOURCES = [[560, 300, 0], [1250, 470, 1 / 3], [860, 340, 2 / 3]];
  var A_PADS = [[330, 840, 70], [150, 990, 56], [1700, 900, 78], [1620, 690, 52],
                [900, 270, 60], [1160, 340, 64], [250, 430, 46], [1790, 470, 50]];
  var A_FLIES = [];
  (function () { for (var i = 0; i < 6; i++) A_FLIES.push([180 + hash(i * 3 + 1) * 1560, 150 + hash(i * 3 + 2) * 420, 1 + (i % 2), 1 + ((i >> 1) % 2)]); })();
  var A_REEDS = [];
  (function () {
    var cx = [70, 1860];
    for (var c = 0; c < 2; c++) for (var i = 0; i < 7; i++) {
      var k = c * 10 + i;
      A_REEDS.push([cx[c] + (i - 3) * 16 + hash(k + 50) * 10, 250 + hash(k + 70) * 230, hash(k + 90) * TAU, c ? -1 : 1]);
    }
  })();

  function drawA(ctx, t, w, h) {
    var ph = TAU * t / LOOP, i, k, x, y;
    ctx.fillStyle = A_BANDS[0]; ctx.fillRect(0, 0, w, h);
    // water bands: wavy edges, painter's order
    for (i = 1; i < A_BANDS.length; i++) {
      var by = h * (0.16 * i + 0.02), s = (i % 2) ? 1 : -1;
      ctx.beginPath(); ctx.moveTo(0, h);
      for (x = 0; x <= w + 32; x += 32)
        ctx.lineTo(x, by + 7 * Math.sin(x * 0.0045 + i * 1.7 + ph * s) + 4 * Math.sin(x * 0.011 + i + ph * 2));
      ctx.lineTo(w + 32, h); ctx.closePath();
      ctx.fillStyle = A_BANDS[i]; ctx.fill();
    }
    // broken moon reflection on the water, below the moon, strips drifting sideways
    var mx = w * 0.74, my = 100, mr = 62, hz = 190, ry0 = hz + (hz - my);
    ctx.fillStyle = '#8fb3b6';
    for (y = -mr + 2; y < mr - 4; y += 11) {
      var hw = Math.sqrt(mr * mr - y * y), off = (8 + 14 * Math.abs(y) / mr) * Math.sin(ph * 2 + y * 0.09);
      ctx.fillRect(mx - hw + off, ry0 + y * 1.6, hw * 2, 8);
    }
    // ripple rings (ellipses: the pond is seen at a slant), alpha in 4 steps
    ctx.lineWidth = 9; ctx.strokeStyle = 'rgb(150,215,225)';
    var alphas = [0.16, 0.10, 0.06, 0.03];
    for (i = 0; i < A_SOURCES.length; i++) {
      var s0 = A_SOURCES[i], age = frac(t / 3.2 + s0[2]);
      var rx = 40 + age * 720;
      ctx.globalAlpha = alphas[Math.min(3, (age * 4) | 0)];
      ctx.beginPath(); ctx.ellipse(s0[0], s0[1], rx, rx * 0.38, 0, 0, TAU); ctx.stroke();
    }
    ctx.globalAlpha = 1;
    // night sky strip above the horizon: flat sky, round flat moon, one flat halo ring
    ctx.fillStyle = '#0a1b2b'; ctx.fillRect(0, 0, w, hz);
    ctx.fillStyle = '#14304a'; ctx.fillRect(0, hz - 6, w, 6);
    ctx.fillStyle = 'rgba(190,225,225,0.07)'; ctx.beginPath(); ctx.arc(mx, my, 118, 0, TAU); ctx.fill();
    ctx.fillStyle = '#dfeae6'; ctx.beginPath(); ctx.arc(mx, my, mr, 0, TAU); ctx.fill();
    // lily pads (+ one lotus)
    for (i = 0; i < A_PADS.length; i++) {
      var p = A_PADS[i], px = p[0] + 12 * Math.sin(ph + i * 1.3), py = p[1] + 5 * Math.cos(ph + i * 2.1), rot = 0.12 * Math.sin(ph + i);
      ctx.fillStyle = '#1c4a36';
      ctx.beginPath(); ctx.moveTo(px, py);
      ctx.ellipse(px, py, p[2], p[2] * 0.42, rot, 0.25 + i, TAU - 0.25 + i); ctx.closePath(); ctx.fill();
      ctx.fillStyle = '#163b2c';
      ctx.beginPath(); ctx.ellipse(px, py, p[2] * 0.55, p[2] * 0.22, rot, 0, TAU); ctx.fill();
      if (i === 5) {
        ctx.fillStyle = '#e9a5b8';
        for (k = -2; k <= 2; k++) { ctx.beginPath(); ctx.ellipse(px + k * 9, py - 14 - (2 - Math.abs(k)) * 4, 7, 20, k * 0.35, 0, TAU); ctx.fill(); }
      }
    }
    // fireflies: soft ring + core that blinks in two steps
    for (i = 0; i < A_FLIES.length; i++) {
      var f = A_FLIES[i], fx = f[0] + 60 * Math.sin(ph * f[2] + i), fy = f[1] + 35 * Math.sin(ph * f[3] + i * 2);
      ctx.fillStyle = 'rgba(232,242,122,0.10)'; ctx.beginPath(); ctx.arc(fx, fy, 15, 0, TAU); ctx.fill();
      ctx.fillStyle = Math.sin(ph * 3 + i) > 0 ? '#e8f27a' : 'rgba(232,242,122,0.5)';
      ctx.beginPath(); ctx.arc(fx, fy, 5, 0, TAU); ctx.fill();
    }
    // reeds in the two bottom corners
    ctx.strokeStyle = '#06141c'; ctx.fillStyle = '#06141c'; ctx.lineWidth = 5; ctx.lineCap = 'round';
    for (i = 0; i < A_REEDS.length; i++) {
      var r = A_REEDS[i], tipx = r[0] + r[3] * 18 + 14 * Math.sin(ph + r[2]), tipy = h - r[1];
      ctx.beginPath(); ctx.moveTo(r[0], h + 10); ctx.quadraticCurveTo(r[0], h - r[1] * 0.55, tipx, tipy); ctx.stroke();
      if (i % 3 !== 1) { ctx.beginPath(); ctx.ellipse(tipx, tipy + 22, 6, 24, 0, 0, TAU); ctx.fill(); }
    }
  }

  /* ---------- B: noon wheat field ---------- */
  var B_ROWS = [
    // baseline y, amplitude, wavelength factor, phase, speed multiple, fill
    [600, 14, 0.0030, 0.4, 1, '#5d7ea6'],
    [660, 20, 0.0036, 1.9, -1, '#7a6330'],
    [735, 24, 0.0032, 3.1, 1, '#5f4c25'],
    [820, 26, 0.0040, 4.5, -2, '#4a3a1d'],
    [915, 24, 0.0034, 0.9, 1, '#392c16'],
    [1010, 22, 0.0042, 2.6, -1, '#2b2110']
  ];
  var CLOUD = [[0, 0, 46], [48, -18, 58], [104, -4, 44], [-44, 10, 34], [140, 12, 30]];

  function cloud(ctx, x, y, s, main, under) {
    for (var pass = 0; pass < 2; pass++) {
      ctx.fillStyle = pass ? main : under;
      var dy = pass ? 0 : 11 * s;
      ctx.beginPath();
      for (var i = 0; i < CLOUD.length; i++) {
        var c = CLOUD[i]; ctx.moveTo(x + (c[0] + c[2]) * s, y + dy + c[1] * s);
        ctx.arc(x + c[0] * s, y + dy + c[1] * s, c[2] * s, 0, TAU);
      }
      ctx.rect(x - 78 * s, y + dy, 248 * s, 46 * s);
      ctx.fill();
    }
  }

  function drawB(ctx, t, w, h) {
    var ph = TAU * t / LOOP, i, j, x;
    ctx.fillStyle = '#2a72c2'; ctx.fillRect(0, 0, w, h);
    // sun rays: 12 lit wedges, one 30-degree step per loop
    var sx = w * 0.78, sy = h * 0.22, R = 3300, a0 = ph / 12;
    ctx.fillStyle = 'rgba(120,190,255,0.16)';
    for (i = 0; i < 12; i++) {
      var a = a0 + i * TAU / 12;
      ctx.beginPath(); ctx.moveTo(sx, sy);
      ctx.lineTo(sx + R * Math.cos(a), sy + R * Math.sin(a));
      ctx.lineTo(sx + R * Math.cos(a + TAU / 24), sy + R * Math.sin(a + TAU / 24));
      ctx.closePath(); ctx.fill();
    }
    // sun: disc + two stepped glows
    var pulse = 6 * Math.sin(ph * 2);
    ctx.fillStyle = 'rgba(255,233,160,0.07)'; ctx.beginPath(); ctx.arc(sx, sy, 240 + pulse, 0, TAU); ctx.fill();
    ctx.fillStyle = 'rgba(255,233,160,0.12)'; ctx.beginPath(); ctx.arc(sx, sy, 175 + pulse, 0, TAU); ctx.fill();
    ctx.fillStyle = '#fff1b8'; ctx.beginPath(); ctx.arc(sx, sy, 120, 0, TAU); ctx.fill();
    // cut-paper clouds, two rows, each row slides one pattern period per loop
    var rows = [[1280, [[100, 150, 1.5], [660, 270, 1.0]], '#e6f1fb', '#a8cdf0'],
                [800, [[300, 420, 0.7]], '#c3dbf2', '#9bc0e6']];
    for (i = 0; i < rows.length; i++) {
      var P = rows[i][0], list = rows[i][1], shift = P * t / LOOP;
      for (j = -1; j <= Math.ceil(w / P) + 1; j++)
        for (var k = 0; k < list.length; k++) {
          var cx = list[k][0] + j * P + shift;
          if (cx > -260 && cx < w + 260) cloud(ctx, cx, list[k][1], list[k][2], rows[i][2], rows[i][3]);
        }
    }
    // slanted shade over the icon column (two flat steps) so white labels stay readable
    ctx.fillStyle = 'rgba(10,45,100,0.22)';
    ctx.beginPath(); ctx.moveTo(0, 0); ctx.lineTo(520, 0); ctx.lineTo(430, h); ctx.lineTo(0, h); ctx.fill();
    ctx.fillStyle = 'rgba(10,45,100,0.38)';
    ctx.beginPath(); ctx.moveTo(0, 0); ctx.lineTo(300, 0); ctx.lineTo(230, h); ctx.lineTo(0, h); ctx.fill();
    // crop rows with wind waves and a lighter crest line
    ctx.lineWidth = 4; ctx.strokeStyle = 'rgba(235,205,120,0.28)'; ctx.lineJoin = 'round';
    for (i = 0; i < B_ROWS.length; i++) {
      var r = B_ROWS[i];
      ctx.beginPath(); ctx.moveTo(0, h);
      for (x = 0; x <= w + 24; x += 24)
        ctx.lineTo(x, r[0] + r[1] * Math.sin(x * r[2] + r[3] + ph * r[4]) + 8 * Math.sin(x * 0.009 + i + ph * 2));
      ctx.lineTo(w + 24, h); ctx.closePath();
      ctx.fillStyle = r[5]; ctx.fill();
      if (i > 0) ctx.stroke();
    }
  }

  root.drawWallpaper = function (ctx, which, t, w, h) {
    ctx.save();
    ctx.globalAlpha = 1; ctx.lineCap = 'butt';
    if (which === 'B') drawB(ctx, t, w, h); else drawA(ctx, t, w, h);
    ctx.restore();
  };
})(typeof window !== 'undefined' ? window : this);
