package org.orcaport.mobile.plugins

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import bench.platform.LocalPlatform
import bench.plugins.*
import bench.theme.BenchTheme
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.MainTab
import org.orcaport.mobile.engine.Ask
import org.orcaport.mobile.engine.EngineException
import org.orcaport.mobile.engine.Native
import org.orcaport.mobile.look.LookState
import org.orcaport.mobile.look.platformOf
import java.io.File

/** JSON as plain maps and lists, for screens that do not know Android. */
private fun plain(x: Any?): Any? = when (x) {
    is JSONObject -> buildMap { for (k in x.keys()) put(k, plain(x.opt(k))) }
    is JSONArray -> List(x.length()) { plain(x.opt(it)) }
    JSONObject.NULL -> null
    else -> x
}
private fun json(args: Array<out Pair<String, Any?>>) = JSONObject().apply { for ((k, v) in args) if (v != null) put(k, v) }

/** The way from the plugin pages (bench.plugins) to the engine. */
class AppPlugins(private val app: AppState) : PluginHost {
    override val events = MutableSharedFlow<Pair<String, Fields>>(extraBufferCapacity = 256)
    val studio by lazy { Studio(this, app.scope) }
    var open by mutableStateOf(false)
    private val ctx: Context get() = app.appContext!!

    /** from AppState.onEvent */
    suspend fun heard(kind: String, data: JSONObject) {
        if (kind != "plugins" && kind != "plugin_ran" && kind != "plugin_watch" && kind != "slice" && kind != "slice_finished") return
        val e = plain(data).fields()
        studio.event(kind, e)
        events.emit(kind to e)
    }

    private fun <T> said(f: () -> T): T = try { f() } catch (e: EngineException) { throw PluginError(e.message.orEmpty()) }
    override fun now(cmd: String, vararg args: Pair<String, Any?>): Any? = said {
        val r = JSONObject(Native.pure("maker.$cmd", json(args).toString()))
        if (r.has("error")) throw EngineException(r.getString("error"))
        plain(r.opt("ok"))
    }
    override suspend fun ask(cmd: String, vararg args: Pair<String, Any?>): Any? = try { plain(app.engine.call("maker.$cmd", json(args))) } catch (e: EngineException) { throw PluginError(e.message.orEmpty()) }

    override fun openPage(id: String) { open = false; app.look?.page(bench.model.Page.Path, null); app.pluginPage = id; app.tab = MainTab.Plugin }
    override fun openModel() { open = false; app.look?.page(bench.model.Page.Path, null); app.tab = MainTab.Preview }
    override fun shareFile(name: String): String = File(ctx.cacheDir, "share").apply { deleteRecursively(); mkdirs() }.resolve(name).path
    override fun share(path: String) {
        val uri = androidx.core.content.FileProvider.getUriForFile(ctx, ctx.packageName + ".files", File(path))
        val i = Intent(Intent.ACTION_SEND).setType("text/x-python").putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        ctx.startActivity(Intent.createChooser(i, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** the picker on the screen now (PluginLayer) */
    var picker: ((Array<String>) -> Unit)? = null
    private var picked: CompletableDeferred<Uri?>? = null
    fun onPicked(uri: Uri?) { picked?.complete(uri) }
    override suspend fun pick(): Pair<String, String>? {
        val open = picker ?: return null
        val answer = CompletableDeferred<Uri?>().also { picked = it }
        open(arrayOf("*/*"))   // systems do not agree on what a .py or .whl file is
        val uri = answer.await() ?: return null
        return withContext(Dispatchers.IO) {
            val name = ctx.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "plugin.py"
            val f = File(ctx.cacheDir, "pick").apply { mkdirs() }.resolve("plugin")
            // more than the largest plugin is not read: the engine then says that it is too large
            runCatching { ctx.contentResolver.openInputStream(uri)!!.use { i -> f.outputStream().use { o -> val b = ByteArray(1 shl 16); var n = 0L; while (n < 70L shl 20) { val k = i.read(b); if (k < 0) break; o.write(b, 0, k); n += k } } } }.getOrElse { throw PluginError("The file cannot be read.") }
            f.path to name
        }
    }
    override fun restart() = restartApp(ctx, "hang")
}

/** The plugin pages, and over everything the plugins that take long. */
@Composable
fun PluginLayer(app: AppState) {
    val st = remember(app) { app.look ?: LookState(app).also { app.look = it } }
    val platform = remember(st) { platformOf(app, st) }
    val p = app.plugins
    @Composable fun Themed(content: @Composable () -> Unit) = CompositionLocalProvider(LocalPlatform provides platform) { BenchTheme(st.look, content) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { p.onPicked(it) }
    SideEffect { p.picker = { launcher.launch(it) } }
    if (p.open) { BackHandler { if (!p.studio.back()) p.open = false }; Themed { PluginStudio(p.studio) { p.open = false } } }
    if (app.ready) LaunchedEffect(p) { p.studio.refresh() }
    val running = p.studio.running.values
    if (running.isNotEmpty()) {
        // a window of its own when something is asked: over dialogs and over the plugin's windows
        if (running.any { it.stuck || it.asking && !it.stopping }) Dialog({}, DialogProperties(dismissOnBackPress = false, dismissOnClickOutside = false, usePlatformDefaultWidth = false)) { Themed { Box(Modifier.fillMaxSize()) { RunningPlugins(p.studio) } } }
        else Themed { Box(Modifier.fillMaxSize()) { RunningPlugins(p.studio) } }
    }
}

/** "plugin_consent" and "script_consent": the engine waits for the answer. */
@Composable
fun ConsentAsk(app: AppState, ask: Ask) {
    val st = remember(app) { app.look ?: LookState(app).also { app.look = it } }
    val platform = remember(st) { platformOf(app, st) }
    val q = remember(ask) { plain(ask.request).fields() }
    Dialog({ ask.reply(JSONObject().put("ok", false)) }, DialogProperties(usePlatformDefaultWidth = false)) {
        CompositionLocalProvider(LocalPlatform provides platform) { BenchTheme(st.look) { Box(Modifier.padding(16.dp), Alignment.Center) {
            if (q.text("kind") == "script_consent") ScriptCard(q.text("text"), true, { ask.reply(JSONObject().put("answer", it)) })
            else ConsentCard(q, { ask.reply(JSONObject().put("ok", it)) })
        } } }
    }
}
