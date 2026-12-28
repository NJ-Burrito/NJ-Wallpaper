// One command rebuilds every picture of the hero from film/index.html:
//   node tools/hero/build.mjs            (all)     node tools/hero/build.mjs stills   (posters, cards, banner, contact sheet)
// Needs Chrome, ffmpeg and Playwright (set PLAYWRIGHT to its folder when it is not installed next to this repo).
import { createRequire } from 'node:module';
import { spawn, execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { readFile, writeFile, mkdir, stat } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT || 'playwright');
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const work = path.join(tmpdir(), 'njw-film');
const out = p => path.join(root, p);
await mkdir(work, { recursive: true });
await mkdir(out('docs/site/hero'), { recursive: true });

const TYPES = { html: 'text/html', js: 'text/javascript', png: 'image/png', webp: 'image/webp', woff2: 'font/woff2' };
const server = createServer((q, r) => {
  const p = path.join(root, decodeURIComponent(q.url.split('?')[0]));
  if (!p.startsWith(root)) return r.writeHead(403).end();
  readFile(p).then(d => r.writeHead(200, { 'content-type': TYPES[p.split('.').pop()] || 'application/octet-stream' }).end(d), () => r.writeHead(404).end());
}).listen(0);

const ffmpeg = args => execFileSync('ffmpeg', ['-v', 'error', '-y', ...args]);
const browser = await chromium.launch({ channel: 'chrome', headless: true });
try {
  const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.goto(`http://localhost:${server.address().port}/tools/hero/film/index.html`);
  await page.evaluate(() => window.ready);
  const { T, POSTER } = await page.evaluate(() => window.FILM);
  // a browser without a graphics card has dropped the pressed frog without a word: its belly must be there, warm and light
  const belly = await page.evaluate(() => { render(2.4, 'gif', 'en'); const c = document.getElementById('c'); return [...c.getContext('2d').getImageData(c.width * .7, c.height * .5, 1, 1).data]; });
  assert.ok(belly[0] > 170 && belly[0] > belly[2] + 25, `the pressed frog is missing from the film (pixel ${belly})`);

  const frame = async (t, layout, lang, type = 'image/png') => Buffer.from((await page.evaluate(([t, layout, lang, type]) => {
    render(t, layout, lang);
    return document.getElementById('c').toDataURL(type, .95);
  }, [t, layout, lang, type])).split(',')[1], 'base64');
  const still = async (t, layout, lang, file, args = []) => {
    const png = path.join(work, 'still.png');
    await writeFile(png, await frame(t, layout, lang));
    ffmpeg(['-i', png, ...args, file]);
  };

  // posters are the loop's first frame, so the video starts without a jump
  for (const lang of ['en', 'ar']) await still(POSTER, 'site', lang, out(`docs/site/hero/poster-${lang}.webp`), ['-vf', 'scale=1280:720', '-quality', '80']);
  const small = ['-vf', 'split[a][b];[a]palettegen=max_colors=256:stats_mode=full[p];[b][p]paletteuse=dither=sierra2_4a']; // link cards stay light
  await still(POSTER, 'banner', 'en', out('assets/banner.png'), small);
  await still(POSTER, 'og', 'en', out('docs/site/og.png'), small);

  // contact sheet of the storyboard beats
  const beats = [0.1, 0.8, 1.2, 2.4, 4.6, 6.2, 6.75, 7.55, 8.4, 8.95];
  for (const [i, t] of beats.entries()) await writeFile(path.join(work, `beat${i}.png`), await frame(t, 'site', 'en'));
  ffmpeg(['-framerate', '1', '-i', path.join(work, 'beat%d.png'), '-vf', 'scale=640:360,tile=2x5:padding=6:color=white', '-frames:v', '1', path.join(work, 'contact.png')]);
  await writeFile(path.join(work, 'gif-poster.png'), await frame(POSTER, 'gif', 'en'));
  await writeFile(path.join(work, 'gif-ar.png'), await frame(POSTER, 'gif', 'ar'));

  // the loop seam: the step from the last frame back to the first is as small as any step inside a still moment
  const step = await page.evaluate(([a, b]) => {
    const px = t => { render(t, 'site', 'en'); return document.getElementById('c').getContext('2d').getImageData(0, 0, 1600, 900).data; };
    const x = px(a), y = px(b);
    let sum = 0;
    for (let i = 0; i < x.length; i += 4) sum += Math.abs(x[i] - y[i]) + Math.abs(x[i + 1] - y[i + 1]) + Math.abs(x[i + 2] - y[i + 2]);
    return sum / (x.length / 4 * 3);
  }, [POSTER + T - 1 / 24, POSTER]);
  assert.ok(step < 2, `the loop jumps at its seam (mean difference ${step.toFixed(2)} of 255)`);
  console.log('loop seam', step.toFixed(2));

  if (process.argv[2] !== 'stills') {
    const video = async (layout, lang, fps, file) => {
      const enc = spawn('ffmpeg', ['-v', 'error', '-y', '-f', 'image2pipe', '-framerate', String(fps), '-i', '-', '-c:v', 'libx264', '-qp', '0', '-preset', 'ultrafast', '-pix_fmt', 'yuv444p', file], { stdio: ['pipe', 'inherit', 'inherit'] });
      const done = new Promise((ok, no) => enc.on('close', c => c ? no(new Error('ffmpeg ' + c)) : ok()));
      for (let i = 0; i < T * fps; i++) if (!enc.stdin.write(await frame(POSTER + i / fps, layout, lang))) await new Promise(ok => enc.stdin.once('drain', ok));
      enc.stdin.end();
      await done;
    };
    for (const lang of ['en', 'ar']) {
      const raw = path.join(work, `site-${lang}.mkv`);
      await video('site', lang, 24, raw);
      ffmpeg(['-i', raw, '-vf', 'scale=1280:720:flags=lanczos', '-an', '-c:v', 'libx264', '-crf', '27', '-preset', 'veryslow', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', out(`docs/site/hero/hero-${lang}.mp4`)]);
      ffmpeg(['-i', raw, '-vf', 'scale=1280:720:flags=lanczos', '-an', '-c:v', 'libvpx-vp9', '-crf', '38', '-b:v', '0', '-row-mt', '1', '-pix_fmt', 'yuv420p', out(`docs/site/hero/hero-${lang}.webm`)]);
    }
    const raw = path.join(work, 'gif.mkv');
    await video('gif', 'en', 12, raw);
    ffmpeg(['-i', raw, '-vf', 'scale=760:428:flags=lanczos,split[a][b];[a]palettegen=max_colors=224:stats_mode=full[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle', '-loop', '0', out('assets/hero.gif')]);
  }
  assert.deepEqual(errors, []);
} finally {
  await browser.close();
  server.close();
}

// budgets
const limits = { 'assets/hero.gif': 4e6, 'docs/site/hero/hero-en.mp4': 1.1e6, 'docs/site/hero/hero-en.webm': 1.1e6, 'docs/site/hero/hero-ar.mp4': 1.1e6, 'docs/site/hero/hero-ar.webm': 1.1e6 };
for (const [f, max] of Object.entries(limits)) {
  const s = (await stat(out(f))).size;
  console.log(f, (s / 1024).toFixed(0), 'KB');
  assert.ok(s < max, `${f} is over its budget`);
}
console.log('contact sheet:', path.join(work, 'contact.png'));
