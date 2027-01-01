// The two things to move on the front page. Without this file the pictures stand still, and everything else works.
(() => {
  const box = document.querySelector('.layers');
  if (box) {
    const L = [1, 4, 8, 12, 16, 20, 25, 30, 35, 40, 45, 50, 55, 60, 66, 75, 84, 90, 100, 112, 135, 160, 185, 213], slide = box.querySelector('input'), says = box.querySelector('output'), got = [];
    let img = box.querySelector('img'), shown = Number(slide.value), wide = 0;
    // the picture nearest to the slider that is here already; the number is always the one of the picture on the screen
    const show = () => {
      const want = Number(slide.value), n = L.map((_, i) => i).filter(i => got[i]).sort((a, b) => Math.abs(a - want) - Math.abs(b - want))[0];
      if (n === undefined || n === shown && got[n] === img) return;
      const mm = (L[n] / 5).toFixed(1).replace('.0', ''), m = got[n]; m.alt = img.alt.replace(/layer \d+/, `layer ${L[n]}`); m.width = 1760; m.height = 1320; img.replaceWith(m); img = m; shown = n;
      says.innerHTML = `<b>${L[n]}</b>of 213 layers, ${mm} mm`; slide.setAttribute('aria-valuetext', `Layer ${L[n]} of 213, ${mm} millimeters`);
    };
    const load = () => {   // only when somebody comes near; from where the slider stands outwards, four at a time
      if (wide) return; wide = img.clientWidth * devicePixelRatio > 960 && !navigator.connection?.saveData ? 1600 : 800;
      const at = Number(slide.value), q = L.map((_, i) => i).sort((a, b) => Math.abs(a - at) - Math.abs(b - at));
      const next = () => { const i = q.shift(); if (i === undefined) return; const m = new Image(); m.src = `img/plate-${String(i).padStart(2, '0')}-${wide}.webp`; m.decode().then(() => { got[i] = m; show(); }, () => {}).then(next); };
      for (let k = 0; k < 4; k++) next();
    };
    for (const e of ['pointerenter', 'touchstart', 'focusin']) box.addEventListener(e, load, { passive: true, once: true });
    slide.addEventListener('input', () => { load(); show(); }); box.querySelector('.ruler').hidden = false;
  }
  for (const w of document.querySelectorAll('.wipe')) {
    const slide = w.querySelector('input'), move = () => { w.style.setProperty('--at', `${slide.value}%`); slide.setAttribute('aria-valuetext', `${slide.value} percent of the picture on the left`); };
    slide.hidden = false; w.classList.add('on'); slide.addEventListener('input', move); move();
  }
})();
