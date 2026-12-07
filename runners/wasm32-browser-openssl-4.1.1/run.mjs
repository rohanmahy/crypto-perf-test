// Playwright driver: runs `cpt <args>` (emscripten build, OpenSSL 4.1.1) in headless Chromium.
//
//   node run.mjs [--out FILE.jsonl] [--show-info] <cpt args...>
//     e.g. node run.mjs verify --vectors /vectors --backend openssl
//          node run.mjs --out results.jsonl bench --backend openssl --time-ms 500 --samples 3
//
// Serves www/ (page + worker), dist/ (cpt.js, cpt.wasm) and the repo's vectors/ on 127.0.0.1
// with COOP/COEP (cross-origin isolated => finer performance.now()). cpt stdout goes to --out
// (or our stdout), cpt stderr to our stderr. For `bench`, --target wasm32-browser and
// --runtime "chromium <ver> headless (emscripten <ver>)" are added unless given.
// Exit code = cpt's exit code.
import { chromium } from 'playwright';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '../..');
const MOUNTS = { '/dist/': path.join(HERE, 'dist'), '/vectors/': path.join(ROOT, 'vectors'), '/': path.join(HERE, 'www') };
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json' };

let args = process.argv.slice(2);
let outFile = null, showInfo = false;
while (args.length) {
  if (args[0] === '--out') { outFile = args[1]; args = args.slice(2); }
  else if (args[0] === '--show-info') { showInfo = true; args = args.slice(1); }
  else break;
}
if (!args.length) { console.error('usage: node run.mjs [--out FILE] <cpt args...>'); process.exit(2); }
for (const f of ['cpt.js', 'cpt.wasm']) {
  if (!fs.existsSync(path.join(HERE, 'dist', f))) { console.error(`missing dist/${f}; run build.sh`); process.exit(1); }
}

const server = http.createServer((req, res) => {
  const url = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  const prefix = Object.keys(MOUNTS).find((p) => url.startsWith(p));
  const base = MOUNTS[prefix];
  const file = path.join(base, url.slice(prefix.length) || 'index.html');
  if (!file.startsWith(base) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
    res.writeHead(404); res.end(); return;
  }
  res.writeHead(200, {
    'Content-Type': TYPES[path.extname(file)] || 'application/octet-stream',
    'Cross-Origin-Opener-Policy': 'same-origin',
    'Cross-Origin-Embedder-Policy': 'require-corp',
    'Cache-Control': 'no-store',
  });
  fs.createReadStream(file).pipe(res);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const origin = `http://127.0.0.1:${server.address().port}`;

const browser = await chromium.launch({ headless: true });
let code = 1;
try {
  const buildInfo = JSON.parse(fs.readFileSync(path.join(HERE, 'dist', 'build-info.json'), 'utf8'));
  const runtime = `chromium ${browser.version()} headless (emscripten ${buildInfo.emscripten})`;
  if (args[0] === 'bench') {
    if (!args.includes('--target')) args.push('--target', 'wasm32-browser');
    if (!args.includes('--runtime')) args.push('--runtime', runtime);
  }
  const page = await browser.newPage();
  page.on('pageerror', (e) => console.error('pageerror:', e));
  const out = outFile ? fs.openSync(outFile, 'w') : 1;
  await page.exposeFunction('cptStdout', (line) => { fs.writeSync(out, line + '\n'); });
  await page.exposeFunction('cptStderr', (line) => { process.stderr.write(line + '\n'); });
  await page.goto(origin + '/index.html');
  const info = await page.evaluate(() => window.cptInfo());
  if (showInfo || !info.crossOriginIsolated) {
    console.error(`browser: chromium ${browser.version()}; crossOriginIsolated=${info.crossOriginIsolated}; ${info.ua}`);
    console.error(`build: ${JSON.stringify(buildInfo)}`);
  }
  code = await page.evaluate((a) => window.runCpt(a), args);
  if (outFile) fs.closeSync(out);
} finally {
  await browser.close();
  server.close();
}
process.exit(code);
