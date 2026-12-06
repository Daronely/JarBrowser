// Headless UI matrix for JarBrowser's dumped pages.
// Usage: node ui_matrix.mjs <pagesDir>
// Every flow asserts the exact IPC messages (window.ipc.postMessage payloads)
// and zero console errors — the regression bar for the double-bind / dead-click
// / dead-script classes of bug.
import { chromium } from 'playwright';
import fs from 'node:fs';
import path from 'node:path';

const dir = process.argv[2] || '/tmp/pages';
const fileUrl = (f) => 'file://' + path.join(dir, f);
const launchOpts = {
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--disable-gpu', '--headless=new'],
};
if (process.env.PW_CHROME) launchOpts.executablePath = process.env.PW_CHROME;
const browser = await chromium.launch(launchOpts);
let pass = 0, fail = 0;
const failures = [];

function check(name, cond, extra = '') {
  if (cond) { pass++; }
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
  await p.waitForTimeout(150);
  await p.evaluate(() => {
    if (!window.__ipc) window.__ipc = [];
    if (!window.ipc) window.ipc = { postMessage: (s) => window.__ipc.push(s) };
  });
  return { p, errors, ctx };
}
const msgs = (p) => p.evaluate(() => window.__ipc.map((s) => JSON.parse(s)));
const cmds = async (p) => (await msgs(p)).map((m) => m.cmd);

// ---------------------------------------------------------------- launcher
{
  const { p, errors, ctx } = await open('launcher.html');
  // create
  await p.click('[data-cmd=create]');
  let m = await msgs(p);
  check('launcher: create sends exactly 1 ipc', m.filter((x) => x.cmd === 'create').length === 1, JSON.stringify(m));
  // section nav
  await p.click('[data-sec=vpn]');
  m = await msgs(p);
  check('launcher: nav vpn sends secload', m.some((x) => x.cmd === 'secload' && x.page === 'vpn'), JSON.stringify(m));
  await p.click('[data-sec=settings]');
  m = await msgs(p);
  check('launcher: nav settings sends secload', m.some((x) => x.cmd === 'secload' && x.page === 'settings'));
  await p.click('[data-sec=jars]');
  // search filter
  await p.fill('#q', 'zzz-nothing');
  const hidden = await p.$$eval('.card', (cs) => cs.every((c) => c.style.display === 'none'));
  check('launcher: filter hides non-matching cards', hidden);
  await p.fill('#q', '');
  // edit panel
  const card = await p.$('.card');
  if (card) {
    await card.$eval('[data-edit]', (b) => b.click());
    await p.waitForTimeout(350);
    check('launcher: panel opens', await p.$eval('#panel', (e) => e.classList.contains('on')));
    // --PC must be defined (the panel glyph + focus ring depend on it)
    const pc = await p.$eval('#panel', (e) => e.style.getPropertyValue('--PC'));
    check('launcher: panel sets --PC', !!pc, pc);
    // swatch click updates the preview
    await p.click('#panel .sw:nth-child(3)');
    const pc2 = await p.$eval('#panel', (e) => e.style.getPropertyValue('--PC'));
    check('launcher: swatch updates --PC', pc2 !== pc, `${pc} -> ${pc2}`);
    // Esc closes
    await p.keyboard.press('Escape');
    await p.waitForTimeout(120);
    check('launcher: Esc closes the panel', await p.$eval('#panel', (e) => !e.classList.contains('on')));
    // rename + recolor in ONE message
    await card.$eval('[data-edit]', (b) => b.click());
    await p.waitForTimeout(350);
    await p.fill('#p-name', 'Renamed9');
    await p.click('#panel .sw:nth-child(8)');
    await p.click('#p-save');
    m = await msgs(p);
    const edit = m.filter((x) => x.cmd === 'editjar');
    check('launcher: save sends exactly one editjar', edit.length === 1, JSON.stringify(m.slice(-3)));
    check('launcher: editjar carries newname + color',
      edit.length === 1 && edit[0].newname === 'Renamed9' && String(edit[0].color) === '7',
      JSON.stringify(edit));
  }
  // dblclick launches, but not from a button
  const before = (await msgs(p)).length;
  await p.dblclick('.card .abtn.launch');
  m = await msgs(p);
  // two clicks = two `launch` messages (Rust drops the duplicate); the
  // dblclick handler itself must NOT add a third
  check('launcher: dblclick on a button adds no extra launch',
    m.slice(before).filter((x) => x.cmd === 'launch').length === 2, JSON.stringify(m.slice(before)));
  check('launcher: zero console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ------------------------------------------------- launcher WITH sections
{
  const { p, errors, ctx } = await open('launcher_full.html');
  // the injected VPN section's own script must have run
  const hasVpnUI = await p.evaluate(() => typeof window.VpnUI === 'object' && typeof window.VpnUI.push === 'function');
  check('launcher_full: injected VPN section script ran (VpnUI)', hasVpnUI);
  const hasSubDone = await p.evaluate(() => typeof window.SubDone === 'function');
  check('launcher_full: SubDone defined', hasSubDone);
  // the sections are display:none until the nav shows them
  await p.click('[data-sec=vpn]');
  // Connect & save must carry the textarea text
  await p.fill('#raw', 'vless://uuid@example.com:443?security=tls#Test');
  await p.click('#go');
  let m = await msgs(p);
  const conn = m.filter((x) => x.cmd === 'vpnconnect');
  check('launcher_full: Connect&save sends the raw config', conn.length === 1 && conn[0].raw.includes('vless://'), JSON.stringify(m.slice(-2)));
  // subscription
  await p.fill('#suburl', 'https://panel.example/sub?token=x');
  await p.click('#subgo');
  m = await msgs(p);
  const sub = m.filter((x) => x.cmd === 'vpnsub');
  check('launcher_full: sub import sends the url', sub.length === 1 && sub[0].url.startsWith('https://'), JSON.stringify(m.slice(-2)));
  // auto-connect checkbox
  await p.check('#autoconn');
  m = await msgs(p);
  check('launcher_full: auto-connect sends vpnauto', m.some((x) => x.cmd === 'vpnauto' && x.on === true), JSON.stringify(m.slice(-2)));
  // saved config rows are addressed by full key
  const key = await p.$eval('[data-cmd=vpnconnectsaved]', (b) => b.getAttribute('data-key'));
  check('launcher_full: config rows carry a full key', !!key && key.includes(':'), String(key));
  await p.click('[data-cmd=vpnconnectsaved]');
  m = await msgs(p);
  check('launcher_full: connect-saved sends the key', m.some((x) => x.cmd === 'vpnconnectsaved' && x.key === key));
  // live stats push must reach the section
  await p.evaluate(() => window.VpnUI.push({ stats: { ping_ms: 42, speed: 2048, tx: 100, rx: 200, since_ms: Date.now() - 5000 } }));
  const ping = await p.$eval('#v-ping', (e) => e.textContent);
  check('launcher_full: VpnUI.push updates the ping', ping === '42 ms', ping);
  // settings section: downloads folder save must send the typed path
  await p.click('[data-sec=settings]');
  await p.fill('#ndir', '/tmp/dl-here');
  await p.click('#ndir-save');
  m = await msgs(p);
  const dl = m.filter((x) => x.cmd === 'savedownloads');
  check('launcher_full: downloads save sends the dir', dl.length === 1 && dl[0].dir === '/tmp/dl-here', JSON.stringify(m.slice(-2)));
  // engine chip
  await p.click('[data-cmd=setengine][data-engine=duckduckgo]');
  m = await msgs(p);
  check('launcher_full: engine chip sends setengine', m.some((x) => x.cmd === 'setengine' && x.engine === 'duckduckgo'));
  // config details disclosure + copy link (back on the VPN section)
  await p.click('[data-sec=vpn]');
  const det = await p.$('.cfg-det');
  check('launcher_full: config rows have a Details disclosure', !!det);
  if (det) {
    await det.$eval('summary', (x) => x.click());
    await p.waitForTimeout(120);
    const dl = await p.$$eval('.cfg-det dl dt', (ts) => ts.map((t) => t.textContent));
    check('launcher_full: details list Type/Server/Transport', ['Type', 'Server', 'Transport'].every((k) => dl.includes(k)), dl.join(','));
    await p.click('.cfg-det [data-cmd=copytext]');
    m = await msgs(p);
    check('launcher_full: copy link sends copytext with the raw config',
      m.some((x) => x.cmd === 'copytext' && String(x.text).includes('://')), JSON.stringify(m.slice(-1)));
  }
  // traffic sparkline
  for (let i = 0; i < 5; i++) {
    await p.evaluate((n) => window.VpnUI.push({ stats: { ping_ms: 10 + n, speed: 1000 * (n + 1), tx: 1, rx: 2, since_ms: Date.now() - 1000 } }), i);
  }
  const poly = await p.$eval('#v-spark polyline', (e) => e.getAttribute('points'));
  check('launcher_full: sparkline draws a polyline', !!poly && poly.split(' ').length >= 5, String(poly));
  const peak = await p.$eval('#v-peak', (e) => e.textContent);
  check('launcher_full: peak label shows the max', peak.startsWith('peak'), peak);
  // the injected stylesheet must NOT restyle the shelf cards
  const cardBg = await p.$eval('.card', (e) => getComputedStyle(e).backgroundImage);
  check('launcher_full: jar cards keep their glass gradient', cardBg.includes('gradient'), cardBg);
  const cardRadius = await p.$eval('.card', (e) => getComputedStyle(e).borderRadius);
  // (the liquid pass rounded the cards to 22px — the point of the check is
  // that an injected section stylesheet must not restyle them)
  check('launcher_full: jar cards keep their own radius', cardRadius.startsWith('22px'), cardRadius);
  check('launcher_full: zero console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ---------------------------------------------------------------- chrome
{
  const { p, errors, ctx } = await open('chrome.html');
  await p.evaluate(() => window.JarChrome.setTabs([
    { title: 'One', url: 'https://one.example' },
    { title: 'Two', url: 'https://two.example' },
  ], 0));
  // toolbar buttons resolve through the SVG icon
  for (const id of ['back', 'fwd', 'reload', 'vault', 'history', 'settings']) {
    await p.click('#' + id + ' svg');
  }
  let m = await msgs(p);
  const got = m.map((x) => x.cmd);
  for (const want of ['back', 'forward', 'reload', 'vault', 'history', 'settings']) {
    check(`chrome: #${want} icon click fires`, got.includes(want), got.join(','));
  }
  // vpn bolt toggles
  await p.click('#vpn svg');
  m = await msgs(p);
  check('chrome: vpn bolt sends vpntoggle', m.some((x) => x.cmd === 'vpntoggle'));
  // the favorites star: click through the SVG icon, state follows the tab
  await p.click('#fav svg');
  m = await msgs(p);
  check('chrome: star sends favtoggle', m.some((x) => x.cmd === 'favtoggle'), JSON.stringify(m.slice(-1)));
  const star = await p.evaluate(() => {
    window.JarChrome.setTabs([{ title: 'One', url: 'https://one.example', fav: true, loading: false }], 0);
    const on = document.getElementById('fav').classList.contains('on');
    const pressed = document.getElementById('fav').getAttribute('aria-pressed');
    window.JarChrome.setTabs([{ title: 'One', url: 'https://one.example', fav: false, loading: true }], 0);
    return {
      on, pressed,
      offAgain: !document.getElementById('fav').classList.contains('on'),
      tabLoading: document.querySelector('.tab').classList.contains('loading'),
      bar: document.getElementById('jload').classList.contains('on'),
    };
  });
  check('chrome: the star lights up for a favorited tab', star.on && star.pressed === 'true', JSON.stringify(star));
  check('chrome: the star goes out again', star.offAgain, JSON.stringify(star));
  check('chrome: a loading tab gets the spinner class', star.tabLoading, JSON.stringify(star));
  check('chrome: the loading bar shows while a tab loads', star.bar, JSON.stringify(star));
  await p.evaluate(() => window.JarChrome.setTabs([
    { title: 'One', url: 'https://one.example' }, { title: 'Two', url: 'https://two.example' }], 0));
  // tab strip: switch + close + middle click
  await p.click('.tab:nth-child(2) .t');
  m = await msgs(p);
  check('chrome: tab click switches', m.some((x) => x.cmd === 'switchtab' && x.idx === 1), JSON.stringify(m.slice(-1)));
  await p.click('.tab:nth-child(1) .x');
  m = await msgs(p);
  check('chrome: tab x closes', m.some((x) => x.cmd === 'closetab' && x.idx === 0));
  // patch-in-place: a second setTabs with the same data must NOT recreate nodes
  const same = await p.evaluate(() => {
    const first = document.querySelector('.tab');
    window.__mark = first;
    window.JarChrome.setTabs([{ title: 'One', url: 'https://one.example' }], 0);
    return document.querySelector('.tab') === window.__mark;
  });
  check('chrome: setTabs patches nodes in place (no click-eating rebuild)', same);
  // omnibox navigate + Esc restore
  await p.fill('#url', 'hello world');
  await p.keyboard.press('Enter');
  m = await msgs(p);
  check('chrome: Enter navigates', m.some((x) => x.cmd === 'navigate' && x.v === 'hello world'));
  await p.fill('#url', 'half typed');
  await p.keyboard.press('Escape');
  const val = await p.$eval('#url', (e) => e.value);
  check('chrome: Esc restores the tab url', val === 'https://one.example', val);
  // Enter on a focused toolbar button fires ONCE
  await p.evaluate(() => window.__ipc.length = 0);
  await p.focus('#reload');
  await p.keyboard.press('Enter');
  m = await msgs(p);
  check('chrome: Enter on a toolbar button fires once', m.filter((x) => x.cmd === 'reload').length === 1, JSON.stringify(m));
  // Ctrl+T etc. from the strip
  await p.keyboard.press('Control+t');
  m = await msgs(p);
  check('chrome: Ctrl+T new tab', m.some((x) => x.cmd === 'newtab'));
  // the + button must live OUTSIDE the scrolling strip: while it was a child
  // of #tabs, Chromium drew a horizontal scrollbar right under it (the
  // standard scrollbar-width property overrides ::-webkit-scrollbar)
  const plus = await p.evaluate(() => {
    const nt = document.getElementById('newtab');
    return { outside: !!nt && nt.parentElement.id !== 'tabs', bar: getComputedStyle(document.getElementById('tabs')).scrollbarWidth };
  });
  check('chrome: + button is outside the scrolling tab strip', plus.outside);
  check('chrome: tab strip shows no scrollbar', plus.bar === 'none', plus.bar);
  await p.click('#newtab');
  m = await msgs(p);
  check('chrome: + button click sends newtab', m.some((x) => x.cmd === 'newtab'), JSON.stringify(m.slice(-1)));
  // the caption buttons live in the tab row (the window is frameless)
  for (const [id, cmd] of [['wmin', 'winmin'], ['wmax', 'winmax'], ['wclose', 'winclose']]) {
    await p.click('#' + id);
    m = await msgs(p);
    check(`chrome: #${id} sends ${cmd}`, m.some((x) => x.cmd === cmd), JSON.stringify(m.slice(-1)));
  }
  // keyboard: a focused tab switches with Enter
  await p.evaluate(() => window.JarChrome.setTabs([
    { title: 'A', url: 'https://a.example' }, { title: 'B', url: 'https://b.example' }], 0));
  await p.focus('.tab:nth-child(2)');
  await p.keyboard.press('Enter');
  m = await msgs(p);
  check('chrome: Enter on a focused tab switches', m.some((x) => x.cmd === 'switchtab' && x.idx === 1), JSON.stringify(m.slice(-1)));
  check('chrome: zero console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ---------------------------------------------------------------- newtab
{
  const { p, errors, ctx } = await open('newtab.html');
  await p.fill('#q', 'rust lang');
  await p.keyboard.press('Enter');
  let m = await msgs(p);
  check('newtab: search navigates', m.some((x) => x.cmd === 'navigate' && x.v === 'rust lang'));
  await p.click('[data-cmd=engine][data-engine=bing]');
  m = await msgs(p);
  check('newtab: engine chip', m.some((x) => x.cmd === 'engine' && x.engine === 'bing'));
  // the start page carries NO button row any more (VPN / History / Passwords /
  // Site data / Settings were removed from below the search bar — they all
  // live in the toolbar): assert they are really gone, not just hidden
  const quick = await p.evaluate(() => ({
    row: document.querySelectorAll('.quick').length,
    btns: document.querySelectorAll('[data-cmd=vpnopen],[data-cmd=history],[data-cmd=vault],[data-cmd=sitedata],[data-cmd=settings]').length,
    stats: document.querySelectorAll('.stats').length,
    foot: document.querySelectorAll('.foot').length,
  }));
  check('newtab: no quick-button row below the search bar', quick.row === 0 && quick.btns === 0, JSON.stringify(quick));
  check('newtab: no stats line / path footer', quick.stats === 0 && quick.foot === 0, JSON.stringify(quick));
  // ... and what is left still renders: search, engine chips, tiles
  check('newtab: search box + engine chips still present', await p.evaluate(() => !!document.getElementById('q') && document.querySelectorAll('[data-cmd=engine]').length > 0));
  // favorites: the seeded stars show up, and "See all" opens the page
  const favs = await p.evaluate(() => ({
    head: !!document.querySelector('.favhead'),
    tiles: document.querySelectorAll('.tile.fav').length,
    link: !!document.querySelector('.favhead [data-cmd=favorites]'),
  }));
  check('newtab: the favorites section renders', favs.head && favs.tiles > 0, JSON.stringify(favs));
  if (favs.link) {
    await p.click('.favhead [data-cmd=favorites]');
    m = await msgs(p);
    check('newtab: "See all" opens the favorites page', m.some((x) => x.cmd === 'favorites'), JSON.stringify(m.slice(-1)));
  }
  // most-visited tiles
  const tiles = await p.$$('.tile:not(.fav)');
  check('newtab: top-site tiles render', tiles.length > 0, String(tiles.length));
  if (tiles.length) {
    await p.click('.tile:not(.fav)');
    m = await msgs(p);
    check('newtab: tile click navigates to the host', m.some((x) => x.cmd === 'navigate' && String(x.v).startsWith('https://')), JSON.stringify(m.slice(-1)));
  }
  // the hotkey forwarder (USER_JS) must not steal typing in the search box
  await p.evaluate(() => window.__ipc.length = 0);
  await p.focus('#q');
  await p.keyboard.press('Control+t');
  m = await msgs(p);
  check('newtab: Ctrl+T is NOT stolen while typing', !m.some((x) => x.cmd === 'hotkey'), JSON.stringify(m));
  // ... but works when focus is not in a field
  await p.evaluate(() => document.activeElement.blur());
  await p.keyboard.press('Control+h');
  m = await msgs(p);
  check('newtab: Ctrl+H forwards a hotkey', m.some((x) => x.cmd === 'hotkey' && x.k === 'h'), JSON.stringify(m));
  // the forwarder must prove the key press was real (Rust rejects a bare
  // {cmd:'hotkey'} post from page JS)
  check('newtab: the hotkey carries a capability proof',
    m.some((x) => x.cmd === 'hotkey' && typeof x.n === 'number' && /^[0-9a-f]{2}$/.test(x.t || '') && !!x.sid),
    JSON.stringify(m));
  // a SYNTHETIC keydown (page JS) must never reach the chrome
  await p.evaluate(() => {
    window.__ipc.length = 0;
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 't', ctrlKey: true, bubbles: true }));
  });
  m = await msgs(p);
  check('newtab: synthetic keydown does not forward a hotkey', !m.some((x) => x.cmd === 'hotkey'), JSON.stringify(m));
  check('newtab: zero console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ---------------------------------------------------------------- vault
{
  const { p, errors, ctx } = await open('vault.html');
  await p.click('[data-cmd=pwdreveal]');
  await p.click('[data-cmd=pwdcopy]');
  await p.click('[data-cmd=pwduser]');
  let m = await msgs(p);
  check('vault: reveal/copy/user each fire once',
    m.filter((x) => x.cmd === 'pwdreveal').length === 1 &&
    m.filter((x) => x.cmd === 'pwdcopy').length === 1 &&
    m.filter((x) => x.cmd === 'pwduser').length === 1, JSON.stringify(m));
  // two-step delete
  await p.click('[data-cmd=pwddel]');
  m = await msgs(p);
  check('vault: first delete click only arms', !m.some((x) => x.cmd === 'pwddel'), JSON.stringify(m));
  await p.click('[data-cmd=pwddel]');
  m = await msgs(p);
  check('vault: second delete click fires', m.filter((x) => x.cmd === 'pwddel').length === 1);
  // add-manually form
  await p.click('#addrow-btn');
  check('vault: add form opens', await p.$eval('#addform', (e) => e.classList.contains('open')));
  await p.fill('#af-host', 'example.com');
  await p.fill('#af-user', 'me');
  await p.fill('#af-pass', 'secret');
  await p.click('#af-save');
  m = await msgs(p);
  const save = m.filter((x) => x.cmd === 'pwdsave2');
  check('vault: manual save sends host+user+pass', save.length === 1 && save[0].pass === 'secret', JSON.stringify(m.slice(-1)));
  check('vault: zero console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ---------------------------------------------------------------- settings
{
  const { p, errors, ctx } = await open('settings.html');
  await p.click('[data-cmd=engine][data-engine=duckduckgo]');
  let m = await msgs(p);
  check('settings: engine chip fires', m.some((x) => x.cmd === 'engine' && x.engine === 'duckduckgo'));
  // the theme card: light / dark / sync-with-the-OS, and sync is the default
  const theme = await p.evaluate(() => {
    const btns = [...document.querySelectorAll('[data-cmd=theme]')];
    return {
      values: btns.map((b) => b.getAttribute('data-v')),
      on: btns.filter((b) => b.classList.contains('on')).map((b) => b.getAttribute('data-v')),
    };
  });
  check('settings: three theme chips (light, dark, sync)',
    JSON.stringify(theme.values) === JSON.stringify(['light', 'dark', 'sync']), JSON.stringify(theme));
  check('settings: sync with the OS is the default', theme.on.length === 1 && theme.on[0] === 'sync', JSON.stringify(theme));
  await p.click('[data-cmd=theme][data-v=sync]');
  m = await msgs(p);
  check('settings: the sync chip sends theme=sync', m.some((x) => x.cmd === 'theme' && x.v === 'sync'), JSON.stringify(m.slice(-1)));
  await p.click('[data-cmd=clearcookies]');
  m = await msgs(p);
  check('settings: clear cookies arms first', !m.some((x) => x.cmd === 'clearcookies'));
  await p.click('[data-cmd=clearcookies]');
  m = await msgs(p);
  check('settings: clear cookies fires on the second click', m.filter((x) => x.cmd === 'clearcookies').length === 1);
  // the Network card: three modes, exactly one marked, and a click sends it
  const net = await p.evaluate(() => {
    const box = document.getElementById('netmode');
    if (!box) return null;
    const btns = [...box.querySelectorAll('[data-cmd=netmode]')];
    return {
      modes: btns.map((b) => b.getAttribute('data-v')),
      on: btns.filter((b) => b.classList.contains('on')).map((b) => b.getAttribute('data-v')),
    };
  });
  check('settings: network card offers the three modes', net && JSON.stringify(net.modes) === JSON.stringify(['system', 'direct', 'tunnel']), JSON.stringify(net));
  check('settings: exactly one network mode is active', net && net.on.length === 1, JSON.stringify(net));
  await p.click('[data-cmd=netmode][data-v=system]');
  m = await msgs(p);
  check('settings: network chip sends netmode', m.some((x) => x.cmd === 'netmode' && x.v === 'system'), JSON.stringify(m.slice(-1)));
  const after = await p.evaluate(() => [...document.querySelectorAll('[data-cmd=netmode]')].filter((b) => b.classList.contains('on')).map((b) => b.getAttribute('data-v')));
  check('settings: the clicked mode becomes the active one', after.length === 1 && after[0] === 'system', JSON.stringify(after));
  check('settings: zero console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ---------------------------------------------------------------- history
{
  const { p, errors, ctx } = await open('history.html');
  const rows = await p.$$('.hrow');
  check('history: rows rendered', rows.length > 0, String(rows.length));
  await p.click('.hrow');
  let m = await msgs(p);
  check('history: row click navigates to its url', m.some((x) => x.cmd === 'navigate' && String(x.v).startsWith('http')), JSON.stringify(m.slice(-1)));
  await p.fill('#filter', 'zzzz-nothing');
  const allHidden = await p.$$eval('.hrow', (rs) => rs.every((r) => r.style.display === 'none'));
  const daysHidden = await p.$$eval('.day', (ds) => ds.every((d) => d.style.display === 'none'));
  check('history: filter hides rows and empty day headers', allHidden && daysHidden);
  await p.fill('#filter', '');
  await p.click('[data-cmd=clearhistory]');
  m = await msgs(p);
  check('history: clear arms first', !m.some((x) => x.cmd === 'clearhistory'));
  await p.click('[data-cmd=clearhistory]');
  m = await msgs(p);
  check('history: clear fires on the second click', m.filter((x) => x.cmd === 'clearhistory').length === 1);
  check('history: zero console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ---------------------------------------------------------------- sitedata
{
  const { p, errors, ctx } = await open('sitedata.html');
  await p.click('[data-cmd=clearsite]');
  let m = await msgs(p);
  check('sitedata: clear-site arms first', !m.some((x) => x.cmd === 'clearsite'));
  await p.click('[data-cmd=clearsite]');
  m = await msgs(p);
  check('sitedata: clear-site fires on the second click', m.filter((x) => x.cmd === 'clearsite').length === 1);
  check('sitedata: zero console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ---------------------------------------------------------------- vpn dock
{
  const { p, errors, ctx } = await open('vpn.html');
  await p.click('[data-cmd=vpnconnectsaved]');
  let m = await msgs(p);
  check('dock: connect-saved fires once with a key', m.filter((x) => x.cmd === 'vpnconnectsaved').length === 1 && !!m[0].key, JSON.stringify(m));
  await p.click('#x');
  m = await msgs(p);
  check('dock: close fires', m.some((x) => x.cmd === 'vpnclose'));
  // the dock takes focus on open: its forwarded hotkeys must still arrive
  await p.evaluate(() => document.activeElement && document.activeElement.blur());
  await p.keyboard.press('Control+t');
  m = await msgs(p);
  check('dock: forwards hotkeys while focused', m.some((x) => x.cmd === 'hotkey' && x.k === 't'), JSON.stringify(m.slice(-1)));
  await p.evaluate(() => window.VpnUI.push({ stats: { ping_ms: 7, speed: 1024, tx: 1, rx: 2, since_ms: Date.now() - 3000 } }));
  check('dock: push updates ping', (await p.$eval('#v-ping', (e) => e.textContent)) === '7 ms');
  check('dock: sparkline draws', !!(await p.$('#v-spark polyline')));
  check('dock: zero console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// --------------------------------------------------- suggestions overlay
{
  const { p, errors, ctx } = await open('newtab.html');
  await p.evaluate(() => window.JarBrowser.suggest({ q: 'ru', items: [
    { t: 'rust-lang.org', u: 'https://rust-lang.org', k: 'hist' },
    { t: 'rust tutorial', u: '', k: 'net' },
  ], sel: -1 }));
  check('suggest: overlay renders in the page', (await p.$$('#jbsug .srow')).length === 2);
  // clicking a row navigates to its URL and removes the overlay
  await p.click('#jbsug .srow');
  let m = await msgs(p);
  check('suggest: click navigates to the row url', m.some((x) => x.cmd === 'navigate' && x.v === 'https://rust-lang.org'), JSON.stringify(m));
  check('suggest: overlay removed after click', (await p.$('#jbsug')) === null);
  // keyboard selection
  await p.evaluate(() => window.JarBrowser.suggest({ q: 'ru', items: [
    { t: 'rust-lang.org', u: 'https://rust-lang.org', k: 'hist' }], sel: -1 }));
  await p.evaluate(() => window.JarBrowser.suggestSel(0));
  check('suggest: suggestSel highlights', (await p.$$('#jbsug .srow.sel')).length === 1);
  await p.evaluate(() => window.JarBrowser.suggest(null));
  check('suggest: suggest(null) removes', (await p.$('#jbsug')) === null);
  check('suggest: zero console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ------------------------------------------------------------- favorites
{
  const { p, errors, ctx } = await open('favorites.html');
  const rows = await p.evaluate(() => document.querySelectorAll('.frow').length);
  check('favorites: the starred pages are listed', rows > 0, String(rows));
  // open a favorite
  await p.click('.frow .open');
  let m = await msgs(p);
  check('favorites: clicking a row navigates', m.some((x) => x.cmd === 'navigate' && String(x.v).startsWith('http')), JSON.stringify(m.slice(-1)));
  // remove (two-step confirm)
  await p.click('.frow .btn.danger');
  m = await msgs(p);
  check('favorites: remove arms first (no ipc yet)', !m.some((x) => x.cmd === 'favremove'), JSON.stringify(m.slice(-1)));
  await p.click('.frow .btn.danger');
  m = await msgs(p);
  check('favorites: the second click sends favremove', m.some((x) => x.cmd === 'favremove' && String(x.v).startsWith('http')), JSON.stringify(m.slice(-1)));
  // filter
  await p.fill('#filter', 'zzz-no-such-favorite');
  const hidden = await p.evaluate(() => Array.from(document.querySelectorAll('.frow')).every((r) => r.style.display === 'none'));
  check('favorites: the filter hides non-matching rows', hidden);
  check('favorites: zero console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ------------------------------------------------- scrollbars (app-styled)
{
  const { p, errors, ctx } = await open('history.html');
  const sb = await p.evaluate(() => {
    const cs = getComputedStyle(document.documentElement, '::-webkit-scrollbar');
    const thumb = getComputedStyle(document.documentElement, '::-webkit-scrollbar-thumb');
    return { width: cs.width, thumbBg: thumb.backgroundColor, thumbRadius: thumb.borderRadius };
  });
  check('scrollbars: the app styles the root scrollbar (12px, rounded thumb)',
    sb.width === '12px' && parseFloat(sb.thumbRadius) > 0, JSON.stringify(sb));
  // no page may set scrollbar-width/scrollbar-color: Chromium drops
  // ::-webkit-scrollbar the moment one of them is present
  const offenders = await p.evaluate(() => {
    const bad = [];
    for (const el of document.querySelectorAll('*')) {
      const s = getComputedStyle(el);
      if (s.scrollbarWidth !== 'auto' || s.scrollbarColor !== 'auto') {
        bad.push((el.id || el.className || el.tagName) + ':' + s.scrollbarWidth);
      }
    }
    return bad;
  });
  check('scrollbars: nothing overrides them with scrollbar-width/color', offenders.length === 0, offenders.join(','));
  check('scrollbars: zero console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

// ---------------------------------------------------------------- dark
{
  const { p, errors, ctx } = await open('newtab_dark.html');
  const bg = await p.$eval('body', (e) => getComputedStyle(e).backgroundColor);
  check('dark: newtab is dark', bg === 'rgb(13, 17, 23)', bg);
  check('dark: zero console errors', errors.length === 0, errors.join(' | '));
  await ctx.close();
}

await browser.close();
console.log(`\nUI MATRIX: ${pass} passed, ${fail} failed`);
if (fail) { console.log('FAILURES:'); failures.forEach((f) => console.log(' - ' + f)); process.exit(1); }
