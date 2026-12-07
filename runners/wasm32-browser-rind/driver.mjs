// Playwright driver for the wasm32-browser-rind combo.
//
//   node driver.mjs info
//   node driver.mjs list
//   node driver.mjs verify [-v]
//   node driver.mjs bench [--out FILE.jsonl] [--append] [--time-ms 500] [--samples 3]
//        [--warmup-ms 100] [--category C] [--alg A] [--op O] [--target wasm32-browser]
//        [--runtime "chromium <ver> headless"]
//
// Serves www/ (with pkg/ from wasm-bindgen) and the repo's vectors/ from a local static
// server with COOP/COEP headers (cross-origin isolated => 5 us performance.now() resolution
// in Chromium instead of 100 us), opens it in headless Chromium and runs the command in a
// module Web Worker. Benchmark records are written as JSONL; logs go to stderr.
import { chromium } from 'playwright';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const WWW = path.join(here, 'www');
const VECTORS = path.resolve(here, '../../vectors');

const args = process.argv.slice(2);
const cmd = args.shift();
const take = (name) => {
  const i = args.indexOf(name);
  if (i < 0) return undefined;
  const v = args[i + 1];
  if (v === undefined) { console.error(`missing value for ${name}`); process.exit(2); }
  args.splice(i, 2);
  return v;
};
const flag = (...names) => {
  const i = args.findIndex((a) => names.includes(a));
  if (i < 0) return false;
  args.splice(i, 1);
  return true;
};

const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript',
  '.wasm': 'application/wasm', '.json': 'application/json' };

function serve() {
  const server = http.createServer((req, res) => {
    const url = new URL(req.url, 'http://x');
    let p = decodeURIComponent(url.pathname);
    let root = WWW;
    if (p.startsWith('/vectors/')) { root = VECTORS; p = p.slice('/vectors'.length); }
    if (p === '/') p = '/index.html';
    const file = path.join(root, path.normalize(p));
    if (!file.startsWith(root + path.sep)) { res.writeHead(403); res.end(); return; }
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

async function main() {
  if (!['info', 'list', 'verify', 'bench'].includes(cmd)) {
    console.error('usage: node driver.mjs info|list|verify [-v]|bench [options]');
    process.exit(2);
  }
  const server = await serve();
  const port = server.address().port;
  const browser = await chromium.launch({ headless: true });
  const runtimeDefault = `chromium ${browser.version()} headless`;
  let exit = 0;
  try {
    const page = await browser.newPage();
    page.on('pageerror', (e) => console.error('pageerror:', e));
    page.on('console', (m) => { if (m.type() === 'error') console.error('console:', m.text()); });
    let out = null;
    let nrec = 0;
    await page.exposeFunction('cptLog', (l) => console.error(l));
    await page.exposeFunction('cptRecord', (line) => {
      nrec++;
      if (out !== null) fs.writeSync(out, line + '\n');
      else process.stdout.write(line + '\n');
    });
    await page.goto(`http://127.0.0.1:${port}/`);

    if (cmd === 'info') {
      const r = await page.evaluate((m) => window.cptRun(m), { cmd: 'info' });
      process.stdout.write(r + `playwright browser: chromium ${browser.version()} (headless)\n` +
        `default runtime label: ${runtimeDefault}\n`);
    } else if (cmd === 'list') {
      process.stdout.write(await page.evaluate((m) => window.cptRun(m), { cmd: 'list' }));
    } else if (cmd === 'verify') {
      const verbose = flag('-v', '--verbose');
      const r = await page.evaluate((m) => window.cptRun(m), { cmd: 'verify', backend: take('--backend') || 'rind', verbose });
      for (const l of r.lines) console.log(l);
      console.log('\n# summary');
      for (const l of r.summary) console.log(l);
      if (r.fail > 0) exit = 1;
    } else if (cmd === 'bench') {
      const outPath = take('--out');
      const append = flag('--append');
      const num = (n) => { const v = take(n); return v === undefined ? undefined : Number(v); };
      const opts = {
        backend: take('--backend') || 'rind',
        category: take('--category'), alg: take('--alg'), op: take('--op'),
        time_ms: num('--time-ms'), samples: num('--samples'), warmup_ms: num('--warmup-ms'),
        target: take('--target') || 'wasm32-browser',
        runtime: take('--runtime') || runtimeDefault,
        emulated: flag('--emulated'),
      };
      if (outPath) out = fs.openSync(outPath, append ? 'a' : 'w');
      const n = await page.evaluate((m) => window.cptRun(m), { cmd: 'bench', opts });
      if (out !== null) fs.closeSync(out);
      console.error(`${n} measurements written (${nrec} received)`);
      if (n !== nrec) exit = 1;
    }
    if (args.length) { console.error(`unexpected arguments: ${args.join(' ')}`); exit = 2; }
  } catch (e) {
    console.error(e);
    exit = 1;
  } finally {
    await browser.close();
    server.close();
  }
  process.exit(exit);
}

main();
