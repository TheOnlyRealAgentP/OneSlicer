package org.orcaport.mobile

/** What the Models tab adds to the pages of the model sites. */
object ModelPageScript {
    /**
     * Runs before the page's own scripts. Many sites put a download together in the page and hand it over as a "blob:" address,
     * which only the page can read, and which it often forgets right away. So the last few are kept, and handed to the app in
     * pieces when a download of one begins. The app takes them only then.
     */
    const val DOWNLOADS = """(function(){
  if (window.__oneSlicerRead) return;
  var kept = new Map(), name = '', make = URL.createObjectURL;
  URL.createObjectURL = function(o){ var u = make.call(URL, o);
    if (o instanceof Blob && !/^(image|video|audio|text\/javascript|application\/javascript)/.test(o.type)) { kept.set(u, o); if (kept.size > 4) kept.delete(kept.keys().next().value); }
    return u; };
  function note(e){ var a = e.target && e.target.closest ? e.target.closest('a[download]') : null; if (a) name = a.getAttribute('download') || ''; }
  document.addEventListener('click', note, true);
  var click = HTMLElement.prototype.click;
  HTMLElement.prototype.click = function(){ if (this.tagName === 'A' && this.hasAttribute('download')) name = this.getAttribute('download') || ''; return click.apply(this, arguments); };
  Object.defineProperty(window, '__oneSlicerRead', { value: async function(url){
    var port = window.oneSlicerFile; if (!port) return;
    try {
      var b = kept.get(url) || await (await fetch(url)).blob(), step = 4194304;
      port.postMessage(JSON.stringify({ name: name, size: b.size, type: b.type }));
      for (var i = 0; i < b.size; i += step) port.postMessage(await b.slice(i, i + step).arrayBuffer());
      port.postMessage('end');
    } catch (e) { port.postMessage('failed'); }
  }});
})();"""

    /**
     * "EasyPrint" (Printables) and "Cloud Slice" (Creality Cloud) hand a file to the site's own slicer, and the button that
     * downloads the same file stands right beside them. Tapped, they press that one, and the app gets the file ready to
     * print. Without such a neighbor they do what they always do.
     */
    const val PRINT = """(function(){
  if (window !== top) return;
  var wanted = /^(EasyPrint|Cloud Slice( Beta)?)$/i, other = /^Download( 3MF)?$/i;
  function text(e){ return (e.innerText || '').replace(/\s+/g, ' ').trim(); }
  function beside(b){
    for (var p = b.parentElement, i = 0; p && i < 2; p = p.parentElement, i++) {
      var all = Array.prototype.filter.call(p.querySelectorAll('*'), function(e){ return !b.contains(e) && other.test(text(e)); });
      var last = all.filter(function(e){ return !all.some(function(x){ return x !== e && e.contains(x); }); });
      if (last.length) return last.length === 1 ? last[0] : null;
    }
    return null;
  }
  addEventListener('click', function(e){
    for (var b = e.target, i = 0; b && b.nodeType === 1 && i < 5; b = b.parentElement, i++) if (wanted.test(text(b))) {
      while (b.parentElement && text(b.parentElement) === text(b)) b = b.parentElement;
      var d = window.oneSlicerFile && beside(b);
      if (d) { e.preventDefault(); e.stopImmediatePropagation(); window.oneSlicerFile.postMessage('print'); (d.closest('button,a') || d).click(); }
      return;
    }
  }, true);
})();"""

    /** Ads still load, so that the pages work as usual, but take no room. */
    const val HIDE_ADS = """(function(){
  var css = 'ins.adsbygoogle,[id^="google_ads_"],[id^="div-gpt-ad"],[data-google-query-id],[data-ad-slot],[data-ad-unit],iframe[src*="doubleclick.net"],iframe[src*="googlesyndication.com"],iframe[src*="amazon-adsystem.com"],iframe[src*="adnxs.com"],iframe[title="Advertisement"],[aria-label="Advertisement"]' +
    '{height:0!important;min-height:0!important;max-height:0!important;margin:0!important;padding:0!important;border:0!important;overflow:hidden!important;opacity:0!important;pointer-events:none!important}';
  function add(){ if (document.getElementById('oneSlicerAds')) return; var s = document.createElement('style'); s.id = 'oneSlicerAds'; s.textContent = css; (document.head || document.documentElement).appendChild(s); }
  if (document.documentElement) add(); document.addEventListener('DOMContentLoaded', add);
})();"""
}
