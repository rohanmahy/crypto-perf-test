// Runs one `cpt` invocation (emscripten program) per worker: postMessage({argv}) ->
// messages {t:'out'|'err', s} for stdout/stderr lines, then {t:'exit', rc}.
importScripts('cpt.js');
onmessage = async (ev) => {
  const argv = ev.data.argv;
  const mod = await createCpt({
    print: (s) => postMessage({ t: 'out', s }),
    printErr: (s) => postMessage({ t: 'err', s }),
  });
  let rc;
  try {
    rc = mod.callMain(argv);
  } catch (e) {
    // std::process::exit() surfaces as an ExitStatus exception
    if (e && e.name === 'ExitStatus') rc = e.status;
    else { postMessage({ t: 'err', s: 'exception: ' + (e && e.stack || e) }); rc = 101; }
  }
  postMessage({ t: 'exit', rc });
};
