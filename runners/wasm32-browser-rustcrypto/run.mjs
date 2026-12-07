#!/usr/bin/env node
// Playwright driver: serves web/ (+ repo vectors/) from a local static server with COOP/COEP
// headers (cross-origin isolated => finer performance.now()), loads it in headless Chromium and
// runs a cpt command inside a dedicated Web Worker.
//
//   node run.mjs list | info
//   node run.mjs verify [--backend B] [-v]
//   node run.mjs bench  [--backend B] [--category C] [--alg A] [--op O] [--time-ms 500]
//                       [--samples 3] [--warmup-ms 100] [--target T] [--runtime R] [--emulated]
//                       [--out FILE.jsonl] [--append]
//
// --runtime defaults to "chromium <version> headless". Browsers: $PLAYWRIGHT_BROWSERS_PATH,
// default /tmp/wasm32-browser-rustcrypto/ms-playwright.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

process.env.PLAYWRIGHT_BROWSERS_PATH ||= '/tmp/wasm32-browser-rustcrypto/ms-playwright';
const { chromium } = await import('playwright');

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '../..');
const WEB = path.join(HERE, 'web');
const VECTORS = path.join(ROOT, 'vectors');

const argv = process.argv.slice(2);
const cmd = argv.shift();
const opts = {};
const flags = new Set(['--emulated', '--append', '-v', '--verbose']);
while (argv.length) {
  const a = argv.shift();
  if (flags.has(a)) opts[a.replace(/^-+/, '')] = true;
  else if (a.startsWith('--') && argv.length) opts[a.slice(2)] = argv.shift();
  else { console.error(`bad argument ${a}`); process.exit(2); }
}
if (!['list', 'info', 'verify', 'bench'].includes(cmd)) {
  console.error('usage: node run.mjs list|info|verify|bench [options]'); process.exit(2);
}

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript',
  '.wasm': 'application/wasm', '.json': 'application/json' };
const server = http.createServer((req, res) => {
  const url = new URL(req.url, 'http://x');
  let p = decodeURIComponent(url.pathname);
  let base = WEB;
  if (p.startsWith('/vectors/')) { base = VECTORS; p = p.slice('/vectors'.length); }
  if (p === '/') p = '/index.html';
  const file = path.join(base, path.normalize(p));
  if (!file.startsWith(base + path.sep)) { res.writeHead(403); return res.end(); }
  fs.readFile(file, (err, data) => {
    if (err) { res.writeHead(404); return res.end(); }
    res.writeHead(200, {
      'Content-Type': TYPES[path.extname(file)] || 'application/octet-stream',
      'Cross-Origin-Opener-Policy': 'same-origin',
      'Cross-Origin-Embedder-Policy': 'require-corp',
      'Cache-Control': 'no-store',
    });
    res.end(data);
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const origin = `http://127.0.0.1:${server.address().port}`;

const browser = await chromium.launch({ headless: true });
let code = 0;
try {
  const page = await browser.newPage();
  page.on('pageerror', (e) => console.error(`pageerror: ${e}`));
  let out = null;
  if (cmd === 'bench' && opts.out) out = fs.openSync(opts.out, opts.append ? 'a' : 'w');
  let n = 0;
  await page.exposeFunction('cptRecord', (line) => {
    n++;
    if (out !== null) fs.writeSync(out, line + '\n'); else process.stdout.write(line + '\n');
  });
  await page.exposeFunction('cptLog', (line) => process.stderr.write(line + '\n'));
  await page.goto(`${origin}/index.html`);
  await page.waitForFunction(() => window.cptReady === true);
  const runtime = opts.runtime || `chromium ${browser.version()} headless`;
  const args = {
    backend: opts.backend || 'rustcrypto',
    verbose: !!(opts.v || opts.verbose),
    category: opts.category, alg: opts.alg, op: opts.op,
    timeMs: Number(opts['time-ms'] ?? 500), samples: Number(opts.samples ?? 3),
    warmupMs: Number(opts['warmup-ms'] ?? 100),
    target: opts.target || 'wasm32-browser', runtime, emulated: !!opts.emulated,
  };
  const result = await page.evaluate(([c, a]) => window.cpt(c, a), [cmd, args]);
  if (cmd === 'bench') {
    if (out !== null) fs.closeSync(out);
    console.error(`${n} measurements written (runtime label: ${runtime})`);
  } else {
    process.stdout.write(result);
    if (cmd === 'info') process.stdout.write(`browser: chromium ${browser.version()} headless (playwright)\n`);
    if (cmd === 'verify') {
      const m = /RESULT pass=(\d+) fail=(\d+) skip=(\d+)/.exec(result);
      if (!m || Number(m[2]) > 0) code = 1;
    }
  }
} catch (e) {
  console.error(e); code = 1;
} finally {
  await browser.close();
  server.close();
}
process.exit(code);
