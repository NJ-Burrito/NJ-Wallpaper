"""Writes the website's English text into docs/index.html's raw HTML, so crawlers and AI readers that do not run
JavaScript see the lines, the notes, the download and the links to the other tools. The page script still rebuilds
the same markup on load (and the Arabic one on ?lang=ar), so visitors see no change.
Run after editing the page's lines: PYTHONUTF8=1 python tools/site-prerender.py"""
import pathlib, re, subprocess, sys, tempfile

root = pathlib.Path(__file__).resolve().parent.parent
page = root / 'docs' / 'index.html'
chrome = next((p for p in [r'C:\Program Files\Google\Chrome\Application\chrome.exe',
                           r'C:\Program Files (x86)\Google\Chrome\Application\chrome.exe',
                           r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'] if pathlib.Path(p).exists()), None)
if not chrome:
    sys.exit('no Chrome or Edge found')

src = page.read_text(encoding='utf-8')
with tempfile.TemporaryDirectory() as prof:
    dom = subprocess.run([chrome, '--headless=new', '--disable-gpu', f'--user-data-dir={prof}', '--virtual-time-budget=3000',
                          '--dump-dom', page.as_uri() + '?prerender'], capture_output=True, text=True, encoding='utf-8', timeout=120).stdout


def inner(html, tag, ident):
    m = re.search(rf'<{tag} id="{ident}">(.*?)</{tag}>', html, re.S)
    if not m:
        sys.exit(f'<{tag} id="{ident}"> not found')
    return m.group(1)


main, foot = inner(dom, 'main', 'page'), inner(dom, 'footer', 'foot')
# <nj-signature> draws itself when its script runs; the raw HTML keeps only the empty element (no 20 KB of paths, no double button on upgrade)
foot = re.sub(r'<nj-signature>.*?</nj-signature>', '<nj-signature></nj-signature>', foot, flags=re.S)
assert '<h1 class="ink"' in main and 'NJ-Kit' in main and 'NJ-Wallpaper.exe' in main, 'the rendered page is missing its headline, tools or download'
out = re.sub(r'(<main id="page">).*?(</main>)', lambda m: m.group(1) + '<!--prerender:main-->' + main + m.group(2), src, count=1, flags=re.S)
out = re.sub(r'(<footer id="foot">).*?(</footer>)', lambda m: m.group(1) + '<!--prerender:foot-->' + foot + m.group(2), out, count=1, flags=re.S)
page.write_text(out, encoding='utf-8')
print(f'prerendered: main {len(main)} chars, footer {len(foot)} chars')
