// Regenerate the README tour screenshots from the dumped pages.
// Usage:
//   JARB_DUMP_PAGES=/tmp/pages cargo test --lib dump
//   node scripts/screenshots.mjs /tmp/pages /tmp/shots-raw
// then:  python3 scripts/screenshots.py /tmp/shots-raw docs/brands
// (the python step crops / composites and writes the final PNGs)
import { chromium } from 'playwright';
import path from 'node:path';
import fs from 'node:fs';

const dir = process.argv[2] || '/tmp/pages';
const out = process.argv[3] || '/tmp/shots-raw';
fs.mkdirSync(out, { recursive: true });
const launchOpts = {
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--disable-gpu', '--headless=new'],
};
if (process.env.PW_CHROME) launchOpts.executablePath = process.env.PW_CHROME;
const browser = await chromium.launch(launchOpts);

async function shot(file, name, { w = 1440, h = 900, pre } = {}) {
  const ctx = await browser.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: 1 });
  const p = await ctx.newPage();
  await p.addInitScript(() => { window.__ipc = []; window.ipc = { postMessage: (s) => window.__ipc.push(s) }; });
  await p.goto('file://' + path.join(dir, file));
  await p.waitForTimeout(300);
  await p.evaluate(() => {
    if (!window.__ipc) window.__ipc = [];
    if (!window.ipc) window.ipc = { postMessage: (s) => window.__ipc.push(s) };
  });
  if (pre) await pre(p);
  await p.waitForTimeout(150);
  await p.screenshot({ path: path.join(out, name + '.png') });
  await ctx.close();
}

const TABS = [
  { title: 'Daronely/JarBrowser', url: 'https://github.com/Daronely/JarBrowser' },
  { title: 'Hacker News', url: 'https://news.ycombinator.com' },
  { title: 'Rust', url: 'https://rust-lang.org' },
];
const pushStats = (p, n = 24) => p.evaluate((count) => {
  for (let i = 0; i < count; i++) {
    window.VpnUI.push({ state: 'connected', error: '', stats: {
      ping_ms: 28 + (i % 5),
      speed: Math.round(40000 * Math.abs(Math.sin(i / 3)) + 6000),
      tx: 12_345_678, rx: 76_543_210,
      since_ms: Date.now() - 3_600_000,
    } });
  }
}, n);

await shot('launcher.html', 'launcher');
await shot('launcher_full.html', 'launcher-vpn', { pre: async (p) => {
  await p.click('[data-sec=vpn]');
  await p.$eval('.cfg-det summary', (s) => s.click());
  await pushStats(p);
}});
await shot('launcher_full.html', 'launcher-settings', { pre: async (p) => { await p.click('[data-sec=settings]'); } });
await shot('launcher_full.html', 'subscription', { w: 1280, h: 577, pre: async (p) => {
  await p.click('[data-sec=vpn]');
  await p.$eval('#suburl', (e) => e.scrollIntoView({ block: 'center' }));
}});
await shot('chrome.html', 'chrome', { h: 96, pre: async (p) => {
  await p.evaluate((t) => window.JarChrome.setTabs(t, 0), TABS);
  // real favicons (as the app pushes them after a navigation)
  await p.evaluate(() => {
    const px = (r, g, b) => 'data:image/svg+xml;base64,' + btoa(
      `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16" rx="4" fill="rgb(${r},${g},${b})"/></svg>`);
    window.JarChrome.setFav('github.com', px(36, 41, 46));
    window.JarChrome.setFav('news.ycombinator.com', px(255, 102, 0));
    window.JarChrome.setFav('rust-lang.org', px(183, 65, 14));
  });
}});
await shot('newtab.html', 'newtab');
await shot('favorites.html', 'favorites', { w: 1280, h: 577 });
await shot('newtab_dark.html', 'newtab-dark', { w: 1280, h: 577 });
await shot('history.html', 'history', { w: 1280, h: 577 });
await shot('vault.html', 'vault');
await shot('vpn.html', 'dock', { h: 132, pre: async (p) => { await pushStats(p, 8); } });

await browser.close();
console.log('raw screenshots in ' + out);
