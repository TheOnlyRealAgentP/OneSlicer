package org.orcaport.mobile.printers

import android.annotation.SuppressLint
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.view.ViewGroup
import android.webkit.JavascriptInterface
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import org.orcaport.mobile.engine.Native
import org.orcaport.mobile.ui.tr
import java.io.ByteArrayInputStream

/**
 * The camera of one printer. Single pictures come from the library; video (WebRTC) plays in a small page of our own, whose greeting
 * the library passes on. Nothing is recorded and nothing leaves the home network.
 */
class CameraNow(private val p: Printers) {
    /** whose camera it is; null: it is off */
    var of by mutableStateOf<String?>(null); private set
    /** the newest single picture */
    var picture by mutableStateOf<ImageBitmap?>(null); private set
    private var bytes: ByteArray? = null
    /** the page that plays video */
    var page by mutableStateOf<WebView?>(null); private set
    /** something is seen */
    var on by mutableStateOf(false); private set
    /** nothing is seen because there is no light */
    var dark by mutableStateOf(false); private set
    /** why there is no picture: `{text, hint}` */
    var trouble by mutableStateOf<JSONObject?>(null); private set
    var full by mutableStateOf(false)
    private var video = false
    private var decoding = false

    fun start(id: String) {
        if (of == id && trouble == null) return
        stop()
        of = id
        p.scope.launch { p.askCamera("camera", "id" to id, "fps" to 8).optJSONObject("failed")?.let { if (of == id) trouble = it } }
    }

    fun stop() {
        val id = of ?: return
        of = null; picture = null; bytes = null; on = false; dark = false; trouble = null; full = false; video = false
        page?.let { it.evaluateJavascript("stop()", null); (it.parent as? ViewGroup)?.removeView(it); it.destroy() }
        page = null
        p.scope.launch { p.askCamera("camera_stop", "id" to id) }
    }

    /** events of the library: `printer_camera`, `printer_picture` */
    fun take(kind: String, data: JSONObject) {
        val id = data.optString("id")
        if (id != of) return
        if (kind == "printer_picture") return fetch(id)
        when (data.optString("state")) {
            "on" -> trouble = null
            "error" -> { on = false; trouble = data.optJSONObject("error") }
            "ready" -> when (data.optJSONObject("camera")?.optString("kind")) {
                "webrtc" -> if (WebView.getCurrentWebViewPackage() == null) trouble = say("This printer sends video. Here it can't be shown yet.", "You can see it in OneSlicer on Android, and in OneSlicer Lite with the print station.") else { video = true; trouble = null }
                else -> trouble = say("This printer sends a kind of video that can't be shown yet.", "Look at it in the maker's own program.")
            }
            "answer" -> page?.evaluateJavascript("answer(${JSONObject.quote(data.optString("sdp"))})", null)
        }
    }
    /** [forGood]: trying again changes nothing */
    private fun say(text: String, hint: String, forGood: Boolean = true) = JSONObject().put("text", text).put("hint", hint).put("for_good", forGood)
    val wantsPage get() = video && page == null

    private fun fetch(id: String) {
        // a slow device shows fewer pictures instead of falling behind
        if (decoding) return
        decoding = true
        p.scope.launch {
            val (raw, map) = withContext(Dispatchers.Default) { Native.printerPicture(id).let { b -> b to b?.let { runCatching { BitmapFactory.decodeByteArray(it, 0, it.size) }.getOrNull() } } }
            decoding = false
            if (of != id || map == null) return@launch
            bytes = raw; picture = map.asImageBitmap(); on = true; trouble = null; dark = isDark(map)
        }
    }
    /** the brightness of a few hundred places */
    private fun isDark(b: Bitmap): Boolean {
        var sum = 0L; var n = 0
        for (y in 0 until 16) for (x in 0 until 24) { val c = b.getPixel(x * b.width / 24, y * b.height / 16); sum += (c shr 16 and 255) + (c shr 8 and 255) + (c and 255); n += 3 }
        return sum / n < DARK
    }

    /** what the page has to say: `offer`, `state`, `on`, `dark`, `picture` */
    private fun heard(text: String) = p.scope.launch {
        val m = runCatching { JSONObject(text) }.getOrNull() ?: return@launch
        val id = of ?: return@launch
        when (m.optString("what")) {
            "offer" -> p.askCamera("camera_greet", "id" to id, "sdp" to m.optString("text")).optJSONObject("failed")?.let { trouble = it }
            "on" -> { on = true; trouble = null }
            "dark" -> dark = m.optString("text") == "true"
            "lost" -> { on = false; trouble = say("The picture stopped.", "", false) }
            "picture" -> runCatching { android.util.Base64.decode(m.optString("text").substringAfter(','), android.util.Base64.DEFAULT) }.getOrNull()?.let(::keep)
        }
    }

    /** The picture as it is now, to a place the person chooses. */
    fun save() { if (video) page?.evaluateJavascript("shot()", null) else bytes?.let(::keep) }
    private fun keep(b: ByteArray) = p.saveFile("${p.saved.find { it.optString("id") == of }?.let { title(p, it) }.orEmpty().ifEmpty { "Printer" }} ${java.text.SimpleDateFormat("yyyy-MM-dd HH-mm-ss", java.util.Locale.ROOT).format(java.util.Date())}.jpg", b)

    /** A page of our own that only plays; it can't load anything. */
    @SuppressLint("SetJavaScriptEnabled", "JavascriptInterface")
    fun open(c: android.content.Context): WebView = page ?: WebView(c).apply {
        layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
        settings.javaScriptEnabled = true
        settings.mediaPlaybackRequiresUserGesture = false
        setBackgroundColor(android.graphics.Color.BLACK)
        addJavascriptInterface(object { @JavascriptInterface fun postMessage(s: String) { heard(s) } }, "Host")
        // without a picture Android draws a big play symbol of its own, and nobody can read our words over it
        webChromeClient = object : WebChromeClient() { override fun getDefaultVideoPoster(): Bitmap? = Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888) }
        webViewClient = object : WebViewClient() {
            override fun shouldInterceptRequest(view: WebView, req: WebResourceRequest): WebResourceResponse? = WebResourceResponse("text/plain", "utf-8", ByteArrayInputStream(ByteArray(0)))
            override fun shouldOverrideUrlLoading(view: WebView, req: WebResourceRequest) = true
        }
        loadDataWithBaseURL(null, PLAYER, "text/html", "utf-8", null)
        page = this
    }

    private companion object {
        /** darker than this, of 255, and nobody can see anything */
        const val DARK = 14
        const val PLAYER = """<!doctype html><meta name="viewport" content="width=device-width"><style>html,body{margin:0;height:100%;background:#000;overflow:hidden}video{width:100%;height:100%;object-fit:contain}</style>
<video id="v" autoplay muted playsinline></video><script>
const v = document.getElementById('v'), tell = (what, text) => Host.postMessage(JSON.stringify({what, text: String(text)}));
let pc, was = null, seen = false, timer;
function draw(w, h) { const c = document.createElement('canvas'); c.width = w; c.height = h; c.getContext('2d').drawImage(v, 0, 0, w, h); return c; }
function look() { if (!v.videoWidth) return; if (!seen) { seen = true; tell('on', ''); }
  const d = draw(24, 16).getContext('2d').getImageData(0, 0, 24, 16).data; let s = 0; for (let i = 0; i < d.length; i += 4) s += d[i] + d[i + 1] + d[i + 2]; const dark = s / (24 * 16 * 3) < 14; if (dark !== was) { was = dark; tell('dark', dark); } }
function shot() { if (v.videoWidth) tell('picture', draw(v.videoWidth, v.videoHeight).toDataURL('image/jpeg', .92)); }
function stop() { clearInterval(timer); if (pc) pc.close(); }
function answer(sdp) { pc.setRemoteDescription({type: 'answer', sdp}).catch(() => tell('lost', '')); }
(async () => {
  pc = new RTCPeerConnection(); pc.addTransceiver('video', {direction: 'recvonly'});
  pc.ontrack = e => { v.srcObject = e.streams[0] || new MediaStream([e.track]); };
  pc.onconnectionstatechange = () => { if (['failed', 'disconnected'].includes(pc.connectionState)) tell('lost', ''); };
  await pc.setLocalDescription(await pc.createOffer());
  // this player tells all its addresses at once, because the printer takes one greeting only
  await new Promise(r => { if (pc.iceGatheringState === 'complete') r(); else { pc.onicegatheringstatechange = () => pc.iceGatheringState === 'complete' && r(); setTimeout(r, 2000); } });
  tell('offer', pc.localDescription.sdp); timer = setInterval(look, 700);
})().catch(() => tell('lost', ''));
</script>"""
    }
}

/** The camera on the page of the printer: off until somebody wants it, and then on again each time this page is open. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun CameraPanel(p: Printers, id: String) {
    val s = p.status(id); val c = p.camera
    val online = p.link(id).optString("state") == "online"
    if (s.optString("camera").let { it.isEmpty() || it == "none" }) return
    val wanted = p.saved.find { it.optString("id") == id }?.optBoolean("camera") == true
    LaunchedEffect(id, wanted, online) { if (wanted && online) c.start(id) else if (!wanted) c.stop() }
    DisposableEffect(id) { onDispose { c.stop() } }
    Panel(tr("Camera")) {
        if (!wanted) { Button({ p.remember(id, "camera", true) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Show the camera")) }; return@Panel }
        if (!c.full) Seen(p, id, Modifier.fillMaxWidth().aspectRatio(16f / 9))
        Keys(p, id, false)
    }
    if (c.full) Dialog({ c.full = false }, DialogProperties(usePlatformDefaultWidth = false)) {
        Column(Modifier.fillMaxSize().background(Color.Black)) { Seen(p, id, Modifier.fillMaxWidth().weight(1f)); Keys(p, id, true) }
    }
}

@Composable
private fun Seen(p: Printers, id: String, modifier: Modifier) {
    val c = p.camera; var slow by androidx.compose.runtime.remember(id) { mutableStateOf(false) }
    LaunchedEffect(c.on, c.trouble) { slow = false; if (!c.on && c.trouble == null) { delay(8000); slow = true } }
    Box(modifier.background(Color.Black).semantics { contentDescription = tr("Picture of the printer's camera") }, Alignment.Center) {
        c.picture?.let { Image(it, null, Modifier.fillMaxSize(), contentScale = ContentScale.Fit) }
        // the same page moves between the panel and the whole screen, so the picture goes on
        if (c.wantsPage || c.page != null) AndroidView({ ctx -> c.open(ctx).also { (it.parent as? ViewGroup)?.removeView(it) } }, Modifier.fillMaxSize())
        // the last picture may still be there, and it may be bright
        if (!c.on) Column(Modifier.background(Color.Black.copy(alpha = .65f)).padding(16.dp), Arrangement.spacedBy(8.dp), Alignment.CenterHorizontally) {
            val t = c.trouble
            if (t == null) CircularProgressIndicator(color = Color.White)
            Text(tr(t?.optString("text")?.ifEmpty { null } ?: if (slow) "The camera does not answer yet." else "Waiting for the camera"), color = Color.White, textAlign = TextAlign.Center)
            t?.optString("hint")?.takeIf { it.isNotEmpty() }?.let { Text(tr(it), color = Color.White, style = MaterialTheme.typography.bodyMedium, textAlign = TextAlign.Center) }
            if (t != null && !t.optBoolean("for_good")) TextButton({ c.start(id) }) { Text(tr("Try again"), color = Color.White) }
        }
        else if (c.dark) Text(tr("It is dark in there.") + if (p.can(id, "light") && p.status(id).opt("light") == false) " " + tr("Switch the light on?") else "", Modifier.padding(16.dp), color = Color.White, textAlign = TextAlign.Center)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Keys(p: Printers, id: String, full: Boolean) = FlowRow(Modifier.padding(horizontal = if (full) 8.dp else 0.dp), Arrangement.spacedBy(8.dp)) {
    val c = p.camera; val ink = if (full) Color.White else MaterialTheme.colorScheme.primary
    @Composable fun key(text: String, press: () -> Unit) = TextButton(press, Modifier.heightIn(min = 48.dp)) { Text(tr(text), color = ink) }
    val light = p.status(id).opt("light")
    if (p.can(id, "light") && light is Boolean) key(if (light) "Light off" else "Light on") { p.act("light", "on" to !light) }
    if (c.on) { key("Save the picture") { c.save() }; key(if (full) "Smaller" else "Whole screen") { c.full = !full } }
    if (!full) key("Camera off") { p.remember(id, "camera", false) }
}
