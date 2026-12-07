// Runs one `cpt` invocation: fresh emscripten module, vectors fetched into MEMFS at /vectors.
importScripts('dist/cpt.js');
const VECTORS = ['kem.json', 'sig.json', 'aead.json', 'hash.json', 'kdf.json'];
onmessage = async (e) => {
  const { args } = e.data;
  try {
    const files = await Promise.all(VECTORS.map(async (f) => {
      const r = await fetch('vectors/' + f);
      if (!r.ok) throw new Error(`fetch vectors/${f}: ${r.status}`);
      return [f, new Uint8Array(await r.arrayBuffer())];
    }));
    let code = null;
    const m = await createCpt({
      locateFile: (p) => 'dist/' + p,
      print: (line) => postMessage({ type: 'out', line }),
      printErr: (line) => postMessage({ type: 'err', line }),
      onExit: (c) => { code = c; },
      quit: (c, ex) => { code = c; throw ex; },
      preRun: [(mod) => {
        mod.FS.mkdir('/vectors');
        for (const [f, data] of files) mod.FS.writeFile('/vectors/' + f, data);
      }],
    });
    try {
      const r = m.callMain(args);
      if (code === null && typeof r === 'number') code = r;
    } catch (ex) {
      if (code === null) { postMessage({ type: 'err', line: 'exception: ' + ex }); code = 101; }
    }
    postMessage({ type: 'exit', code: code ?? 0 });
  } catch (ex) {
    postMessage({ type: 'err', line: 'harness error: ' + (ex && ex.stack || ex) });
    postMessage({ type: 'exit', code: 99 });
  }
};
