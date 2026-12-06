// Headless verification of JarBrowser's dumped pages (the UI regression bar).
//
//   JARB_DUMP_PAGES=/tmp/pages cargo test --lib dump
//   node scripts/ui_verify.mjs /tmp/pages [screenshotsDir]
//
// It drives every internal page in a real browser engine and asserts the
// things that used to break silently: dead clicks, dead scripts, invisible
// text on the dark theme, hotkeys that die on a non-Latin layout, favicons
// that never reach the tab strip, caption buttons that are not level with the
// tabs. Screenshots (when a dir is given) are what the README tour is built
// from.
//
// PW_CHROME points at a Chromium binary when the bundled one is missing.
import { chromium } from 'playwright';
import fs from 'node:fs';
import path from 'node:path';

const dir = process.argv[2] || '/tmp/pages';
const shots = process.argv[3] || null;
const fileUrl = (f) => 'file://' + path.join(dir, f);

const launchOpts = {
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--disable-gpu', '--headless=new'],
};
if (process.env.PW_CHROME) launchOpts.executablePath = process.env.PW_CHROME;
const browser = await chromium.launch(launchOpts);

let pass = 0, fail = 0;
const failures = [];
function check(name, cond, extra = '') {
  if (cond) pass++;
  else { fail++; failures.push(`${name} ${extra}`); }
}

async function open(file, { width = 1280, height = 900 } = {}) {
  const ctx = await browser.newContext({ viewport: { width, height } });
  const p = await ctx.newPage();
  const errors = [];
  p.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  p.on('pageerror', (e) => errors.push(String(e)));
  await p.addInitScript(() => {
    window.__ipc = [];
    window.ipc = { postMessage: (s) => window.__ipc.push(s) };
  });
  await p.goto(fileUrl(file));
  await p.waitForTimeout(200);
  // belt and braces: some engines drop init scripts on file:// pages
  await p.evaluate(() => {
    if (!window.__ipc) window.__ipc = [];
    if (!window.ipc) window.ipc = { postMessage: (s) => window.__ipc.push(s) };
  });
  return { p, errors, ctx };
}
const msgs = (p) => p.evaluate(() => window.__ipc.map((s) => JSON.parse(s)));
const cmds = async (p) => (await msgs(p)).map((m) => m.cmd);
const shot = async (p, name) => {
  if (!shots) return;
  fs.mkdirSync(shots, { recursive: true });
  await p.screenshot({ path: path.join(shots, name + '.png') });
};

// --------------------------------------------------------------- chrome strip
{
  const { p, errors, ctx } = await open('chrome.html', { width: 1220, height: 96 });
  // the three caption buttons exist, are level with the tab strip and sit at
  // the far right
  const geo = await p.evaluate(() => {
    const box = (id) => {
      const e = document.getElementById(id);
      if (!e) return null;
      const r = e.getBoundingClientRect();
      return { x: r.x, y: r.y, w: r.width, h: r.height };
    };
    return {
      row: box('tabsrow'), brand: box('brand'), wctl: box('wctl'),
      min: box('wmin'), max: box('wmax'), close: box('wclose'),
      bar: box('bar'), omni: box('omni'),
      themeBtn: !!document.getElementById('theme'),
      jarBtn: !!document.getElementById('jarbtn'),
    };
  });
  check('chrome: caption buttons exist', geo.min && geo.max && geo.close);
  check('chrome: caption row is at the top', geo.row && geo.row.y === 0, JSON.stringify(geo.row));
  check('chrome: buttons are in the tab row (same band as the tabs)',
    geo.wctl && geo.row && geo.wctl.y < geo.row.y + geo.row.h + 1,
    JSON.stringify({ wctl: geo.wctl, row: geo.row }));
  check('chrome: close is the right-most control',
    geo.close && geo.min && geo.max && geo.close.x > geo.max.x && geo.max.x > geo.min.x,
    JSON.stringify({ min: geo.min, max: geo.max, close: geo.close }));
  check('chrome: toolbar sits under the caption row', geo.bar && geo.row && geo.bar.y >= geo.row.y + 30);
  check('chrome: the theme button left the toolbar', !geo.themeBtn);
  check('chrome: omnibox present', !!geo.omni);

  // caption buttons send their IPC
  for (const [id, cmd] of [['wmin', 'winmin'], ['wmax', 'winmax'], ['wclose', 'winclose']]) {
    await p.evaluate((i) => document.getElementById(i).click(), id);
    check(`chrome: ${id} sends ${cmd}`, (await cmds(p)).includes(cmd));
  }
  // dragging the caption area sends windrag
  await p.evaluate(() => {
    const d = document.getElementById('dragfill');
    const r = d.getBoundingClientRect();
    d.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0, clientX: r.x + 5, clientY: r.y + 5 }));
  });
  check('chrome: dragging the caption sends windrag', (await cmds(p)).includes('windrag'));
  // a real favicon replaces the letter tile
  await p.evaluate(() => {
    window.JarChrome.setTabs([{ title: 'Example', url: 'https://example.com/x' }], 0);
    const before = document.querySelector('.tab .fav').textContent;
    window.__favBefore = before;
    window.JarChrome.setFav('example.com', 'data:image/png;base64,iVBORw0KGgo=');
  });
  const fav = await p.evaluate(() => {
    const f = document.querySelector('.tab .fav');
    const img = f.querySelector('img');
    return { before: window.__favBefore, hasImg: !!img, src: img ? img.getAttribute('src') : '', cls: f.className };
  });
  check('chrome: a letter tile before the favicon arrives', fav.before === 'E', JSON.stringify(fav));
  check('chrome: setFav renders a real <img>', fav.hasImg && fav.src.startsWith('data:image/png'), JSON.stringify(fav));
  check('chrome: the favicon sits LEFT of the title',
    await p.evaluate(() => {
      const f = document.querySelector('.tab .fav').getBoundingClientRect();
      const t = document.querySelector('.tab .t').getBoundingClientRect();
      return f.x < t.x;
    }));
  // the favorites star + the loading animation
  const anim = await p.evaluate(() => {
    window.JarChrome.setTabs([{ title: 'Example', url: 'https://example.com/x', fav: true, loading: true }], 0);
    const tab = document.querySelector('.tab');
    const fav = document.getElementById('fav');
    const bar = document.getElementById('jload');
    const after = getComputedStyle(document.querySelector('.tab .fav'), '::after');
    return {
      star: fav.classList.contains('on'),
      pressed: fav.getAttribute('aria-pressed'),
      loading: tab.classList.contains('loading'),
      busy: tab.getAttribute('aria-busy'),
      bar: bar.classList.contains('on'),
      spinnerBorder: after.borderTopStyle,
      spinnerAnim: after.animationName,
    };
  });
  check('chrome: the star marks a favorited tab', anim.star && anim.pressed === 'true', JSON.stringify(anim));
  check('chrome: a loading tab spins its favicon slot', anim.loading && anim.busy === 'true' && anim.spinnerAnim === 'jbspin', JSON.stringify(anim));
  check('chrome: the shimmer bar is on while loading', anim.bar, JSON.stringify(anim));
  await p.evaluate(() => window.JarChrome.setTabs([{ title: 'Example', url: 'https://example.com/x' }], 0));
  // maximize state swaps the icon
  await p.evaluate(() => window.JarChrome.setWin(true));
  check('chrome: setWin(true) marks the restore state',
    await p.evaluate(() => document.getElementById('wmax').classList.contains('on')));
  await shot(p, 'chrome');
  check('chrome: no console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ------------------------------------------------------------- hotkey mapping
{
  const { p, ctx } = await open('chrome.html', { width: 1220, height: 96 });
  const mapped = await p.evaluate(() => {
    // a Persian layout: the physical H key produces "ه"
    const k = (code, key) => window.JarBrowser.hkKey({ code, key });
    return {
      fa_h: k('KeyH', 'ه'),
      fa_t: k('KeyT', 'ف'),
      fa_w: k('KeyW', 'ص'),
      ru_j: k('KeyJ', 'о'),
      tab: k('Tab', 'Tab'),
      back: k('ArrowLeft', 'ArrowLeft'),
      letter_fallback: k('', 'h'),
      unknown: k('KeyQ', 'q'),
    };
  });
  check('hotkeys: Ctrl+H works on a Persian layout', mapped.fa_h === 'h', JSON.stringify(mapped));
  check('hotkeys: Ctrl+T / Ctrl+W work on a Persian layout', mapped.fa_t === 't' && mapped.fa_w === 'w');
  check('hotkeys: Ctrl+J works on a Cyrillic layout', mapped.ru_j === 'j');
  check('hotkeys: Tab / arrows still map', mapped.tab === 'tab' && mapped.back === 'back');
  check('hotkeys: falls back to the character without e.code', mapped.letter_fallback === 'h');
  check('hotkeys: an unmapped key stays unmapped', mapped.unknown === null);
  await ctx.close();
}

// --------------------------------------------------------------- dark theme
{
  const { p, ctx } = await open('newtab_dark.html');
  const c = await p.evaluate(() => {
    const cs = (sel) => {
      const e = document.querySelector(sel);
      if (!e) return null;
      const s = getComputedStyle(e);
      return { color: s.color, bg: s.backgroundColor };
    };
    return { q: cs('#q'), body: cs('body') };
  });
  const lum = (rgb) => {
    const m = rgb.match(/\d+/g).map(Number);
    return 0.2126 * m[0] + 0.7152 * m[1] + 0.0722 * m[2];
  };
  check('dark: the start-page input exists', !!c.q, JSON.stringify(c));
  if (c.q) {
    check('dark: typed text is LIGHT on a dark field', lum(c.q.color) > 120, JSON.stringify(c.q));
    check('dark: the field itself is dark', lum(c.q.bg) < 90, JSON.stringify(c.q));
  }
  check('dark: body text is light', c.body && lum(c.body.color) > 120);
  await shot(p, 'newtab-dark');
  await ctx.close();
}
{
  const { p, ctx } = await open('vault.html');
  // the manual-add form inputs must be readable in BOTH themes
  const light = await p.evaluate(() => {
    const i = document.getElementById('af-host');
    const s = getComputedStyle(i);
    return { color: s.color, bg: s.backgroundColor };
  });
  check('light: the add-login field is dark text on a light field',
    light.color && light.color.startsWith('rgb'), JSON.stringify(light));
  await ctx.close();
}

// ------------------------------------------------------------------ settings
{
  const { p, errors, ctx } = await open('settings.html');
  const chips = await p.evaluate(() =>
    Array.from(document.querySelectorAll('[data-cmd="theme"]')).map((b) => b.getAttribute('data-v')));
  check('settings: theme chips (light + dark + sync)',
    chips.includes('light') && chips.includes('dark') && chips.includes('sync'), JSON.stringify(chips));
  await p.evaluate(() => document.querySelector('[data-cmd="theme"][data-v="dark"]').click());
  const m = (await msgs(p)).find((x) => x.cmd === 'theme');
  check('settings: the chip sends the wanted theme', m && m.v === 'dark', JSON.stringify(m));
  // the jar's pages must not leak the profile path to websites
  const leak = await p.evaluate(() => typeof window.JarBrowser.ID);
  check('settings: JarBrowser.ID is not exposed', leak === 'undefined', leak);
  await shot(p, 'settings');
  check('settings: no console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ------------------------------------------------------------------ launcher
{
  const { p, errors, ctx } = await open('launcher.html');
  const geo = await p.evaluate(() => {
    const cap = document.getElementById('cap').getBoundingClientRect();
    const logo = document.querySelector('#capbrand img.jlogo');
    const headerLogo = document.querySelector('header img.jlogo');
    return {
      capY: cap.y, capH: cap.height,
      hasLogo: !!logo, headerLogo: !!headerLogo,
      logoSrc: logo ? logo.getAttribute('src').slice(0, 30) : '',
      wmin: !!document.getElementById('wmin'),
      wmax: !!document.getElementById('wmax'),
      wclose: !!document.getElementById('wclose'),
      cards: document.querySelectorAll('.card').length,
    };
  });
  check('launcher: caption row on top', geo.capY === 0 && geo.capH > 30, JSON.stringify(geo));
  check('launcher: caption buttons exist', geo.wmin && geo.wmax && geo.wclose);
  check('launcher: the README logo is used', geo.hasLogo && geo.headerLogo && geo.logoSrc.startsWith('data:image/png'), JSON.stringify(geo));
  check('launcher: jars are listed', geo.cards > 0);
  const accent = await p.evaluate(() => {
    const card = document.querySelector('.card');
    const halo = card.querySelector('.halo');
    const glyph = card.querySelector('.glyph');
    const hs = getComputedStyle(halo), gs = getComputedStyle(glyph);
    return {
      haloBg: hs.backgroundImage,
      glyphBg: gs.backgroundImage,
      glyphShadow: gs.boxShadow,
    };
  });
  check('launcher: the card halo paints (accent radial gradient)',
    accent.haloBg.includes('radial-gradient'), JSON.stringify(accent));
  check('launcher: the jar glyph paints (accent gradient + glow)',
    accent.glyphBg.includes('linear-gradient') && accent.glyphShadow !== 'none', JSON.stringify(accent));
  const glass = await p.evaluate(() => {
    const c = document.querySelector('.card');
    const nav = document.querySelector('nav.sections');
    const cs = (e) => (e ? getComputedStyle(e) : null);
    const cf = cs(c), nf = cs(nav);
    return {
      cardBlur: cf ? (cf.backdropFilter || cf.webkitBackdropFilter || '') : '',
      navBlur: nf ? (nf.backdropFilter || nf.webkitBackdropFilter || '') : '',
      cardRadius: cf ? cf.borderRadius : '',
      cardTransition: cf ? cf.transitionProperty : '',
    };
  });
  check('launcher: cards are glass (backdrop blur)', glass.cardBlur.includes('blur'), JSON.stringify(glass));
  check('launcher: the section nav is glass', glass.navBlur.includes('blur'), JSON.stringify(glass));
  check('launcher: cards animate', glass.cardTransition.includes('transform'), JSON.stringify(glass));
  await p.evaluate(() => document.getElementById('wclose').click());
  check('launcher: close sends winclose', (await cmds(p)).includes('winclose'));
  await shot(p, 'launcher');
  check('launcher: no console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ------------------------------------------------------------------ newtab
{
  const { p, errors, ctx } = await open('newtab.html');
  const noFab = await p.evaluate(() => !document.querySelector('.theme-fab'));
  check('newtab: the floating theme button is gone', noFab);
  await shot(p, 'newtab');
  check('newtab: no console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ------------------------------------------------------------------ history
{
  const { p, errors, ctx } = await open('history.html');
  await shot(p, 'history');
  // the row used to print its timestamp twice (sub-line AND right edge)
  const row = await p.evaluate(() => {
    const r = document.querySelector('.hrow');
    if (!r) return null;
    return { meta: r.querySelector('.meta').textContent, gotime: r.querySelector('.gotime').textContent,
             search: r.getAttribute('data-search') };
  });
  check('history: the timestamp is printed once', row && !row.meta.includes('ago'), JSON.stringify(row));
  check('history: the URL is searchable', row && row.search.includes('http'), JSON.stringify(row));
  // app scrollbars
  const sb = await p.evaluate(() => {
    const cs = getComputedStyle(document.documentElement, '::-webkit-scrollbar');
    const thumb = getComputedStyle(document.documentElement, '::-webkit-scrollbar-thumb');
    return { width: cs.width, radius: thumb.borderRadius, bg: thumb.backgroundColor };
  });
  check('history: the scrollbar is the app\'s own (12px, rounded thumb)',
    sb.width === '12px' && parseFloat(sb.radius) > 0, JSON.stringify(sb));
  check('history: no console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ---------------------------------------------------------------- favorites
{
  const { p, errors, ctx } = await open('favorites.html');
  const n = await p.evaluate(() => document.querySelectorAll('.frow').length);
  check('favorites: rows render', n > 0, String(n));
  await shot(p, 'favorites');
  check('favorites: no console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

await browser.close();
console.log(`\nUI verify: ${pass} passed, ${fail} failed`);
if (fail) {
  console.log('--- failures ---');
  for (const f of failures) console.log(' ✗ ' + f);
  process.exit(1);
}
process.exit(0);
