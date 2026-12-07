// Module Web Worker: loads the wasm-bindgen module and runs one command.
import init, * as cpt from './pkg/cpt_browser_rind.js';

const CATEGORIES = ['kem', 'sig', 'aead', 'hash', 'kdf'];

self.onmessage = async (e) => {
  const msg = e.data;
  try {
    await init();
    const env = `crossOriginIsolated=${self.crossOriginIsolated} context=WebWorker(module) ` +
      `userAgent=${self.navigator.userAgent} hardwareConcurrency=${self.navigator.hardwareConcurrency}`;
    let result;
    if (msg.cmd === 'info') {
      result = cpt.info() + `browser: ${env}\n`;
    } else if (msg.cmd === 'list') {
      result = cpt.list();
    } else if (msg.cmd === 'verify') {
      const vectors = {};
      for (const c of CATEGORIES) {
        const r = await fetch(`/vectors/${c}.json`);
        if (!r.ok) throw new Error(`fetch vectors/${c}.json: ${r.status}`);
        vectors[c] = await r.text();
      }
      result = JSON.parse(cpt.verify(JSON.stringify({ backend: msg.backend || 'rind', verbose: !!msg.verbose, vectors })));
    } else if (msg.cmd === 'bench') {
      result = cpt.bench(JSON.stringify(msg.opts),
        (line) => self.postMessage({ type: 'record', line }),
        (line) => self.postMessage({ type: 'log', line }));
    } else {
      throw new Error(`unknown cmd ${msg.cmd}`);
    }
    self.postMessage({ type: 'done', result });
  } catch (err) {
    self.postMessage({ type: 'error', error: String(err && err.stack || err) });
  }
};
