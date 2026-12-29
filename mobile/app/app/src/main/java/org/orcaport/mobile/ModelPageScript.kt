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

    /** Ads still load, so that the pages work as usual, but take no room. */
    const val HIDE_ADS = """(function(){
  var css = 'ins.adsbygoogle,[id^="google_ads_"],[id^="div-gpt-ad"],[data-google-query-id],[data-ad-slot],[data-ad-unit],iframe[src*="doubleclick.net"],iframe[src*="googlesyndication.com"],iframe[src*="amazon-adsystem.com"],iframe[src*="adnxs.com"],iframe[title="Advertisement"],[aria-label="Advertisement"]' +
    '{height:0!important;min-height:0!important;max-height:0!important;margin:0!important;padding:0!important;border:0!important;overflow:hidden!important;opacity:0!important;pointer-events:none!important}';
  function add(){ if (document.getElementById('oneSlicerAds')) return; var s = document.createElement('style'); s.id = 'oneSlicerAds'; s.textContent = css; (document.head || document.documentElement).appendChild(s); }
  if (document.documentElement) add(); document.addEventListener('DOMContentLoaded', add);
})();"""
}
