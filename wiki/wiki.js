// The wiki works without this; it adds the search, the button for light and dark, and the menu's manners on a phone.
"use strict";
(() => {
  const $ = id => document.getElementById(id), root = document.documentElement;

  // Light or dark: what the device says, until somebody chooses. The choice stays in this browser.
  const button = $("w-theme"), dark = matchMedia("(prefers-color-scheme: light)");
  const now = () => root.dataset.theme || (dark.matches ? "light" : "dark");
  const name = () => { button.textContent = now() === "dark" ? "Light" : "Dark"; button.setAttribute("aria-label", now() === "dark" ? "Use light colors" : "Use dark colors"); };
  button.hidden = false; name(); dark.addEventListener("change", name);
  button.onclick = () => { root.dataset.theme = now() === "dark" ? "light" : "dark"; try { localStorage.setItem("wiki-theme", root.dataset.theme); } catch { /* not kept then */ } name(); };

  // The menu of a small screen
  const menu = $("w-menu"), opener = $("w-menu-button"), close = menu.querySelector(".close");
  const show = on => { menu.classList.toggle("on", on); opener.setAttribute("aria-expanded", on); document.body.style.overflow = on ? "hidden" : ""; (on ? close : opener).focus(); };
  opener.setAttribute("role", "button"); opener.setAttribute("aria-expanded", false);
  opener.onclick = e => { e.preventDefault(); show(true); };
  close.onclick = e => { e.preventDefault(); show(false); };
  addEventListener("keydown", e => { if (e.key === "Escape" && menu.classList.contains("on")) show(false); });
  menu.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest" });

  // A picture opens large in the page; without a script, or with another button of the mouse, the link opens it by itself
  const large = document.createElement("dialog");
  large.className = "large"; large.setAttribute("aria-label", "The picture, large");
  large.innerHTML = '<button type="button">Close</button><div tabindex="0"><img alt=""></div>';
  large.onclick = e => { if (e.target.tagName !== "IMG" || !large.classList.contains("wide")) large.close(); };
  large.onclose = () => large.querySelector("img").removeAttribute("src");
  document.body.append(large);
  addEventListener("click", e => {
    const a = e.target.closest("a.zoom"); if (!a || e.ctrlKey || e.metaKey || e.shiftKey || !large.showModal) return;
    e.preventDefault(); const i = large.querySelector("img"); i.src = a.href; i.alt = a.querySelector("img").alt;
    // on a phone the picture keeps a size that can be read and is moved with the finger
    i.onload = () => large.classList.toggle("wide", i.naturalWidth > innerWidth * 1.2);
    large.showModal();
  });

  // settings.html#KEY is what the program opens: on to the entry of that setting
  const forward = () => { const li = document.querySelector("[data-forward]") && location.hash && $(decodeURIComponent(location.hash.slice(1))); if (li && li.matches("[data-forward] li")) location.replace(li.querySelector("a").href); };
  forward(); addEventListener("hashchange", forward);

  // The search: all pages are in search-data.js, which is loaded when somebody begins to type
  const field = $("w-find"), list = $("w-found"), count = $("w-count");
  let pages, at = -1;
  field.hidden = false;
  window.wikiSearch = data => { pages = data.flatMap(([file, page, section, setting, parts]) => parts.map(([anchor, title, text]) => ({ file, page, section, setting, anchor, title, text, inTitle: plain(title), inPage: plain(page), first: !anchor, inText: plain(text) }))); search(); };
  const load = () => { if (load.done) return; load.done = true; const s = document.createElement("script"); s.src = "search-data.js"; s.onerror = () => { load.done = false; list.innerHTML = "<p>The search could not be loaded.</p>"; }; document.head.append(s); };
  const plain = s => " " + s.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-z0-9_.%°]+/g, " ");
  const text = s => s.replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  // a word as it is typed, and without its ending: "walls" also finds "wall"
  const forms = w => w.length > 3 && w.endsWith("s") ? [w, w.slice(0, -1)] : [w];
  const inside = (where, w) => { let best = 0; for (const f of forms(w)) { if (where.includes(" " + f + " ") || where.endsWith(" " + f)) return 3; if (where.includes(" " + f)) best = 2; else if (f.length > 3 && where.includes(f)) best ||= 1; } return best; };
  const find = words => {
    const hits = [];
    for (const p of pages) {
      let sum = 0, named = true;
      for (const w of words) { const head = inside(p.inTitle, w), own = p.setting && p.inText.startsWith(" " + w); const s = head * 12 + (p.setting ? 0 : inside(p.inPage, w) * (p.first ? 16 : 5)) + inside(p.inText, w); if (!s) { sum = 0; break; } sum += s; named &&= head > 0 || own; }
      // a setting comes first when it is called that, not when the words only turn up in its help
      if (sum) hits.push([p.setting ? (named ? sum - 4 : sum * .3) * (p.file === "settings-rest" ? .3 : 1) : sum, p]);
    }
    return hits.sort((a, b) => b[0] - a[0]);
  };
  // one letter wrong, missing or too many: the nearest word of the wiki instead
  let all;
  const nearest = w => {
    if (w.length < 4) return w;
    all ??= new Set(pages.flatMap(p => (p.inTitle + p.inText).split(" ")).filter(x => x.length > 3));
    if (all.has(w)) return w;
    for (const x of all) { if (Math.abs(x.length - w.length) > 1) continue; let i = 0, a = x.length, b = w.length; while (i < a && i < b && x[i] === w[i]) i++; while (a > i && b > i && x[a - 1] === w[b - 1]) { a--; b--; } if (a - i < 2 && b - i < 2 || a - i === 2 && b - i === 2 && x[i] === w[i + 1] && x[i + 1] === w[i]) return x; }
    return w;
  };
  const piece = (t, words) => {
    const low = t.toLowerCase(), i = Math.max(0, Math.min(...words.map(w => { const k = low.indexOf(forms(w).pop()); return k < 0 ? 1e9 : k; }))), from = i > 1e8 || i < 60 ? 0 : t.lastIndexOf(" ", i - 40) + 1;
    let s = text((from ? "… " : "") + t.slice(from, from + 150)); if (t.length > from + 150) s += " …";
    for (const w of words) if (w.length > 1) s = s.replace(new RegExp("(^|[^a-z&;])(" + forms(w).pop().replace(/[.%]/g, "\\$&") + "[a-z]*)", "gi"), "$1<mark>$2</mark>");
    return s;
  };
  const search = () => {
    const q = field.value.trim(); at = -1; field.removeAttribute("aria-activedescendant");
    if (!q || !pages) { hide(!q); return; }
    let words = plain(q).trim().split(" ").filter(Boolean), hits = find(words);
    if (!hits.length) { words = words.map(nearest); hits = find(words); }
    list.innerHTML = hits.slice(0, 30).map(([, p], i) => `<a role="option" id="hit${i}" tabindex="-1" href="${p.file}.html${p.anchor ? "#" + p.anchor : ""}"><b>${text(p.title || p.page)}</b><small>${text(p.anchor ? p.section + ", " + p.page : p.section)}</small>${piece(p.text, words)}</a>`).join("") || `<p>Nothing found for "${text(q)}". Try one word, or the name of a setting.</p>`;
    count.textContent = hits.length ? `${Math.min(hits.length, 30)} results` : "Nothing found";
    list.hidden = false; list.scrollTop = 0; field.setAttribute("aria-expanded", true);
  };
  const hide = (empty = true) => { list.hidden = empty; if (!empty) list.innerHTML = "<p>Loading the search</p>"; field.setAttribute("aria-expanded", !empty); };
  const choose = i => { const l = list.querySelectorAll("a"); if (!l.length) return; at = (i + l.length) % l.length; l.forEach((a, k) => a.setAttribute("aria-selected", k === at)); l[at].scrollIntoView({ block: "nearest" }); field.setAttribute("aria-activedescendant", l[at].id); };
  field.addEventListener("focus", load); field.addEventListener("input", () => { load(); search(); });
  field.addEventListener("keydown", e => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); if (list.hidden) search(); else choose(at + (e.key === "ArrowDown" ? 1 : at < 0 ? 0 : -1)); }
    else if (e.key === "Enter") { const l = list.querySelectorAll("a"); if (!list.hidden && l.length) { e.preventDefault(); location.href = l[Math.max(at, 0)].href; hide(); } }
    else if (e.key === "Escape") { if (list.hidden) field.value = ""; hide(); }
  });
  list.addEventListener("click", () => hide());
  addEventListener("click", e => { if (!e.target.closest(".find")) hide(); });
  addEventListener("keydown", e => { if (e.key === "/" && !e.ctrlKey && !e.metaKey && !e.altKey && !/^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement.tagName)) { e.preventDefault(); field.focus(); field.select(); } });
})();
