(() => {
  const at = "@AT@", agent = @AGENT@;
  if (agent) Object.defineProperty(navigator, "userAgent", { get: () => agent });
  const send = (kind, body) => fetch(at + kind, { method: "POST", body: body, keepalive: body.length < 60000 }).catch(() => {});
  // one after the other, in the order the page sent them
  let line = Promise.resolve();
  window.OrcaHost = { postMessage: s => { line = line.then(() => send("message", String(s))); } };
  const over = text => {
    const d = document.createElement("div");
    d.textContent = text;
    d.style.cssText = "position:fixed;inset:0;z-index:2147483647;display:flex;align-items:center;justify-content:center;font:18px sans-serif;background:#222e;color:#fff";
    document.documentElement.appendChild(d);
  };
  let lost = 0;
  const poll = async () => {
    for (;;) {
      try {
        const r = await fetch(at + "scripts", { cache: "no-store" });
        if (r.status !== 200) throw r.status;
        lost = 0;
        const a = await r.json();
        for (const s of a.run) {
          let v = null;
          try { v = (0, eval)(s.js); } catch (e) { console.error(e); }
          if (s.id) send("result/" + s.id, JSON.stringify(v === undefined ? null : v) || "null");
        }
        if (a.closed) { window.close(); over("Done. You can close this page and go back to the program."); return; }
      } catch (e) {
        if (++lost > 5) { over("The program is no longer running."); return; }
        await new Promise(r => setTimeout(r, 400 * lost));
      }
    }
  };
  if (document.readyState === "loading") addEventListener("DOMContentLoaded", poll); else poll();
})();
