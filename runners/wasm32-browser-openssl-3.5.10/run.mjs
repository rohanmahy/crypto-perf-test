// Run the emscripten build of cpt in headless Chromium (Playwright).
//
//   node run.mjs [--stdout-to FILE] [--headed] -- <cpt args...>
//
// Serves web/index.html + dist/cpt.{js,wasm} + ../../vectors/ on 127.0.0.1 (random port) with
// COOP/COEP headers (cross-origin isolation => 5 us performance.now() resolution instead of 100 us),
// opens it in Chromium and calls cpt's main() with <cpt args>. Verify vectors are loaded into
// MEMFS at /vectors. cpt's stdout goes to our stdout (or FILE, e.g. bench JSONL), stderr to stderr.
// The literal argument @RUNTIME@ is replaced by "chromium <version> headless (emscripten)".
// cpt runs in a dedicated Web Worker (web/worker.js), one fresh module instance per invocation.
// Exit code = cpt's exit code.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '../..');
let argv = process.argv.slice(2);
let stdoutTo = null, headed = false;
while (argv.length && argv[0] !== '--') {
  const a = argv.shift();
  if (a === '--stdout-to') stdoutTo = argv.shift();
  else if (a === '--headed') headed = true;
  else { console.error('unknown option ' + a); process.exit(2); }
}
if (argv[0] === '--') argv.shift();
if (argv[0] === 'verify' && !argv.includes('--vectors')) argv.push('--vectors', '/vectors');

const dist = path.join(here, 'dist');
for (const f of ['cpt.js', 'cpt.wasm']) {
  if (!fs.existsSync(path.join(dist, f))) { console.error(`missing ${dist}/${f}: run build-cpt.sh first`); process.exit(2); }
}
const emver = fs.existsSync(path.join(dist, 'emscripten-version.txt'))
  ? fs.readFileSync(path.join(dist, 'emscripten-version.txt'), 'utf8').trim() : 'unknown';

const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json' };
const server = http.createServer((req, res) => {
  const u = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  let file = null;
  if (u === '/' || u === '/index.html') file = path.join(here, 'web/index.html');
  else if (u === '/worker.js') file = path.join(here, 'web/worker.js');
  else if (u === '/cpt.js' || u === '/cpt.wasm') file = path.join(dist, u.slice(1));
  else if (/^\/vectors\/[a-z]+\.json$/.test(u)) file = path.join(repo, u);
  if (!file || !fs.existsSync(file)) { res.writeHead(404); res.end(); return; }
  res.writeHead(200, {
    'Content-Type': types[path.extname(file)] || 'application/octet-stream',
    'Cross-Origin-Opener-Policy': 'same-origin',
    'Cross-Origin-Embedder-Policy': 'require-corp',
    'Cache-Control': 'no-store',
  });
  fs.createReadStream(file).pipe(res);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const port = server.address().port;

const browser = await chromium.launch({ headless: !headed });
const runtime = `chromium ${browser.version()} headless (emscripten)`;
argv = argv.map((a) => (a === '@RUNTIME@' ? runtime : a));
const page = await browser.newPage();
const out = stdoutTo ? fs.createWriteStream(stdoutTo) : process.stdout;
page.on('console', (msg) => {
  const t = msg.text();
  if (t.startsWith('\x01O')) out.write(t.slice(2) + '\n');
  else if (t.startsWith('\x01E')) process.stderr.write(t.slice(2) + '\n');
  else process.stderr.write(`[page ${msg.type()}] ${t}\n`);
});
page.on('pageerror', (e) => process.stderr.write(`[page error] ${e}\n`));
await page.goto(`http://127.0.0.1:${port}/`);
await page.waitForFunction(() => window.cptReady === true);
const iso = await page.evaluate(() => crossOriginIsolated);
process.stderr.write(`[run.mjs] ${runtime}, emscripten ${emver}; crossOriginIsolated=${iso}; cpt ${argv.join(' ')}\n`);
let rc = 1;
try {
  rc = await page.evaluate(([a, v]) => window.runCpt(a, v), [argv, argv[0] === 'verify']);
} catch (e) {
  process.stderr.write(`[run.mjs] cpt failed: ${e}\n`);
  rc = 1;
}
await browser.close();
server.close();
if (stdoutTo) await new Promise((r) => out.end(r));
process.exit(typeof rc === 'number' ? rc : 1);
