// Module worker: loads the wasm-bindgen package and runs cpt commands.
import init, { list, info, verify, bench } from './pkg/cpt_browser_rustcrypto.js';

const ready = init();

async function loadVectors() {
  const cats = ['kem', 'sig', 'aead', 'hash', 'kdf'];
  const map = {};
  for (const c of cats) {
    const r = await fetch(`/vectors/${c}.json`);
    if (!r.ok) throw new Error(`fetch ${c}.json: ${r.status}`);
    map[c] = await r.text();
  }
  return JSON.stringify(map);
}

self.onmessage = async (e) => {
  const { cmd, args } = e.data;
  try {
    await ready;
    let result;
    if (cmd === 'list') result = list();
    else if (cmd === 'info') {
      result = info() +
        `crossOriginIsolated: ${self.crossOriginIsolated}\n` +
        `context: dedicated module Web Worker\n` +
        `userAgent: ${navigator.userAgent}\n` +
        `hardwareConcurrency: ${navigator.hardwareConcurrency}\n`;
    } else if (cmd === 'verify') {
      result = verify(args.backend || 'rustcrypto', await loadVectors(), !!args.verbose);
    } else if (cmd === 'bench') {
      result = bench(
        args.backend || 'rustcrypto', args.category || '', args.alg || '', args.op || '',
        args.timeMs ?? 500, args.samples ?? 3, args.warmupMs ?? 100,
        args.target, args.runtime, !!args.emulated,
        (line) => self.postMessage({ type: 'record', line }),
        (line) => self.postMessage({ type: 'log', line }),
      );
    } else throw new Error(`unknown command ${cmd}`);
    self.postMessage({ type: 'done', result });
  } catch (err) {
    self.postMessage({ type: 'error', error: String(err && err.stack || err) });
  }
};
