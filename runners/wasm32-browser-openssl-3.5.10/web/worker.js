// Dedicated worker: instantiate a fresh emscripten module per run, optionally load vectors into
// MEMFS at /vectors, run cpt's main(args), stream stdout/stderr lines back, then report the exit code.
importScripts('cpt.js');
const VECTOR_FILES = ['kem.json', 'sig.json', 'aead.json', 'hash.json', 'kdf.json'];
onmessage = async (e) => {
  const { args, withVectors } = e.data;
  try {
    let exitCode = null;
    const m = await createCpt({
      print: (s) => postMessage({ t: 'o', s }),
      printErr: (s) => postMessage({ t: 'e', s }),
      onExit: (c) => { exitCode = c; },
    });
    if (withVectors) {
      m.FS.mkdir('/vectors');
      for (const f of VECTOR_FILES) {
        const r = await fetch('vectors/' + f);
        if (!r.ok) throw new Error('fetch vectors/' + f + ': ' + r.status);
        m.FS.writeFile('/vectors/' + f, new Uint8Array(await r.arrayBuffer()));
      }
    }
    let rc;
    try {
      rc = m.callMain(args);
    } catch (err) {
      if (err && err.name === 'ExitStatus') rc = err.status; else throw err;
    }
    postMessage({ t: 'exit', rc: exitCode !== null ? exitCode : rc });
  } catch (err) {
    postMessage({ t: 'error', s: String(err && err.stack || err) });
  }
};
