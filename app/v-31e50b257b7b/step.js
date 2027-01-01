// STEP files: the program for them (../step/step.cpp) is fetched and started for one file, and goes again with its memory when that is done.
import createStep from './step/step.mjs';
onmessage = async e => {
  try {
    const m = await createStep({ onProgress: p => postMessage({ percent: p }), print() {}, printErr() {}, onAbort: what => postMessage({ error: 'stopped: ' + what }) });
    postMessage({ percent: 1 }); m.FS.writeFile('/in.step', new Uint8Array(e.data.file)); e.data.file = null;
    const said = m.ccall('step_mesh', 'string', ['string', 'string', 'number', 'number', 'number', 'number'], ['/in.step', '/out', e.data.linear, e.data.angle, e.data.most, e.data.all]);
    if (said) return postMessage({ error: said });
    const out = m.FS.readFile('/out'); postMessage({ mesh: out.buffer, linear: m._step_linear() }, [out.buffer]);
  } catch (x) { postMessage({ error: 'stopped: ' + (x?.message ?? x) }); }
};
