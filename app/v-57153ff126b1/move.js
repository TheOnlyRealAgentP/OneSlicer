// The only script of move.html besides the page's own part, which is written in Rust (../pagekit/src/moving.rs). No engine is loaded, and the service
// worker does not close this page off from windows of other addresses (sw.js): the two addresses of the page talk to each other here.
import init, { moving } from './page.js';
init({ module_or_path: new URL('page_bg.wasm', import.meta.url) }).then(moving).catch(e => { document.querySelector('#moving').innerHTML = '<h1>This browser is too old</h1><p>The page needs Chrome or Edge 105, Firefox 121, Safari 17, or newer ones.</p>'; console.log(String(e)); });
