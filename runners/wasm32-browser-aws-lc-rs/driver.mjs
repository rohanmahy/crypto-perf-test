// Playwright driver for the wasm32-browser-aws-lc-rs combo.
//
//   node driver.mjs [--out FILE] [--append] <cpt args...>
//     e.g. node driver.mjs verify --backend aws-lc-rs
//          node driver.mjs --out results.jsonl bench --backend aws-lc-rs --target wasm32-browser ...
//
// Serves www/ (cpt.js + cpt.wasm from build.sh; vectors are embedded at /vectors) from a local
// static server with COOP/COEP headers (cross-origin isolated => 5 us performance.now()
// resolution in Chromium), opens it in headless Chromium and runs the emscripten `cpt` main()
// with the given argv in a Web Worker. cpt's stdout goes to --out (or stdout), stderr to stderr.
// The literal argument @CHROMIUM@ in argv is replaced by the Chromium version.
// `--vectors /vectors` is added to `verify` if not given. Exit code = cpt's exit code.
import { chromium } from 'playwright';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const WWW = path.join(here, 'www');
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };

let args = process.argv.slice(2);
let outPath = null, append = false;
for (;;) {
  if (args[0] === '--out') { outPath = args[1]; args = args.slice(2); }
  else if (args[0] === '--append') { append = true; args = args.slice(1); }
  else break;
}
if (args.length === 0) { console.error('usage: node driver.mjs [--out FILE] [--append] <cpt args...>'); process.exit(2); }
if (args[0] === 'verify' && !args.includes('--vectors')) args.push('--vectors', '/vectors');

function serve() {
  const server = http.createServer((req, res) => {
    let p = decodeURIComponent(new URL(req.url, 'http://x').pathname);
    if (p === '/') p = '/index.html';
    const file = path.join(WWW, path.normalize(p));
    if (!file.startsWith(WWW + path.sep)) { res.writeHead(403); res.end(); return; }
    fs.readFile(file, (err, data) => {
      if (err) { res.writeHead(404); res.end(); return; }
      res.writeHead(200, {
        'Content-Type': MIME[path.extname(file)] || 'application/octet-stream',
        'Cross-Origin-Opener-Policy': 'same-origin',
        'Cross-Origin-Embedder-Policy': 'require-corp',
        'Cache-Control': 'no-store',
      });
      res.end(data);
    });
  });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve(server)));
}

const server = await serve();
const browser = await chromium.launch({ headless: true });
const ver = browser.version();
args = args.map((a) => a.replaceAll('@CHROMIUM@', ver));
let rc = 1;
try {
  const page = await browser.newPage();
  page.on('pageerror', (e) => console.error('pageerror:', e));
  page.on('console', (m) => { if (m.type() === 'error') console.error('console:', m.text()); });
  const out = outPath ? fs.openSync(outPath, append ? 'a' : 'w') : 1;
  await page.exposeFunction('cptOut', (l) => fs.writeSync(out, l + '\n'));
  await page.exposeFunction('cptErr', (l) => process.stderr.write(l + '\n'));
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  const iso = await page.evaluate(() => self.crossOriginIsolated);
  console.error(`[driver] chromium ${ver} headless, crossOriginIsolated=${iso}, argv=${JSON.stringify(args)}`);
  rc = await page.evaluate((a) => window.cptRun(a), args);
  if (outPath) fs.closeSync(out);
} finally {
  await browser.close();
  server.close();
}
process.exit(rc);
