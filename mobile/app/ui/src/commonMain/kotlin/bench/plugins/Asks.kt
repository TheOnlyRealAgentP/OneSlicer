package bench.plugins

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import bench.icons.Icons
import bench.parts.*
import bench.theme.Bench
import bench.theme.Gap

/** Before a plugin from somebody else runs for the first time: who made it, what it is, what it can reach. [q]: "plugin_consent" of the engine. */
@Composable
fun ConsentCard(q: Fields, onAnswer: (Boolean) -> Unit, modifier: Modifier = Modifier) {
    val c = Bench.colors
    val r = q.sub("reach")?.reach() ?: Reach(emptyList(), emptyList(), emptyList(), emptyList())
    val changed = q.yes("changed")
    DialogCard(if (q.yes("new")) "Install this plugin?" else "Turn this plugin on?", { onAnswer(false) }, modifier.widthIn(max = 520.dp), foot = {
        Btn("No", { onAnswer(false) }, kind = BtnKind.Quiet); Main(if (q.yes("new")) "Install and turn on" else "Turn on", { onAnswer(true) })
    }) {
        Column(Modifier.padding(Gap.l)) {
            Title(q.text("name"))
            Txt(listOf(if (q.text("author").isEmpty()) "It does not say who made it" else "Says it is made by ${q.text("author")}", q.text("version").let { if (it.isEmpty()) "" else "version $it" }).filter { it.isNotEmpty() }.joinToString(", "), style = Bench.type.note, color = c.ink2)
            if (q.text("description").isNotEmpty()) Txt(q.text("description"), Modifier.padding(top = Gap.s))
            if (changed) Notice(Tone.Warn, "Its file was changed", Modifier.padding(top = Gap.m), "It is not the same file you said yes to before.")
            q["replaces"]?.let { Notice(Tone.Info, "It takes the place of the one you have", Modifier.padding(top = Gap.m), "Now installed: $it") }
            Notice(Tone.Warn, "A plugin is a real program", Modifier.padding(top = Gap.m), "It runs inside the slicer and can do harm. The list below comes from reading its text, and a program can hide what it does. Say yes only if you trust where it is from.")
            ReachList(r, Modifier.padding(top = Gap.s))
        }
    }
}

/** The setting "Post-processing scripts" before it runs for the first time. Answers "run", "without" or nothing. */
@Composable
fun ScriptCard(text: String, android: Boolean, onAnswer: (String) -> Unit, modifier: Modifier = Modifier) {
    val c = Bench.colors
    DialogCard("These settings start a command", { onAnswer("") }, modifier.widthIn(max = 560.dp), foot = {
        Btn("Cancel", { onAnswer("") }, kind = BtnKind.Quiet); Btn("Run it", { onAnswer("run") }); Main("Go on without it", { onAnswer("without") })
    }) {
        Column(Modifier.padding(Gap.l)) {
            Txt("The process settings of this project have a post-processing script. It works on every finished print file:")
            androidx.compose.foundation.text.selection.SelectionContainer { Txt(text, Modifier.padding(vertical = Gap.m).fillMaxWidth().background(c.field, bench.theme.Corner.control).padding(Gap.s), Bench.type.code) }
            Notice(Tone.Warn, "It can do anything the app can do", text = "Projects from the internet can bring such commands along. Run it only if you know it. You are asked again when the text changes.")
            if (android) Txt("Scripts made for a computer mostly do not work on Android: only the small commands of the system are there, like sed.", Modifier.padding(top = Gap.m), Bench.type.note, c.ink2)
        }
    }
}

/**
 * Over everything, in every look: who takes long, with a stop button; the question after a while; and the way out when a
 * plugin does not let go of the app.
 */
@Composable
fun BoxScope.RunningPlugins(s: Studio) {
    val c = Bench.colors
    val stuck = s.running.values.firstOrNull { it.stuck }
    val ask = s.running.values.firstOrNull { it.asking && !it.stopping }
    when {
        stuck != null -> Veiled { DialogCard("“${s.nameOf(stuck.plugin)}” does not stop", null, it, foot = { Btn("Wait", { s.running.remove(stuck.id) }, kind = BtnKind.Quiet); Main("Restart the app", s.host::restart) }) {
            Txt("It is in the middle of something that cannot be interrupted. A restart of the app ends it. Your project is saved and comes back; the plugin stays off.", Modifier.padding(Gap.l))
        } }
        ask != null -> Veiled { DialogCard("“${s.nameOf(ask.plugin)}” is still running", { s.keepWaiting(ask.id) }, it, foot = { Btn("Keep waiting", { s.keepWaiting(ask.id) }, kind = BtnKind.Quiet); Main("Stop it", { s.stop(ask.id) }, Icons.Stop) }) {
            Txt("It has worked for ${ask.seconds} seconds" + when (ask.lane) { "slicing" -> " on this slicing."; "loading" -> " and is not turned on yet."; "engine" -> ". Until it is done, the rest of the slicer waits."; else -> "." }, Modifier.padding(Gap.l))
        } }
        else -> s.running.values.maxByOrNull { it.seconds }?.let { r ->
            Row(Modifier.align(Alignment.BottomCenter).padding(bottom = 88.dp, start = Gap.l, end = Gap.l).floating(c.edge, raised = true).padding(start = Gap.l, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
                Txt(if (r.stopping) "Stopping “${s.nameOf(r.plugin)}”" else "“${s.nameOf(r.plugin)}” is working, ${r.seconds} s", Modifier.weight(1f, false).padding(vertical = Gap.m), lines = 1); Spacer(Modifier.width(Gap.s))
                Btn("Stop", { s.stop(r.id) }, icon = Icons.Stop, kind = BtnKind.Quiet, enabled = !r.stopping)
            }
        }
    }
}

@Composable
private fun BoxScope.Veiled(card: @Composable (Modifier) -> Unit) { Veil(null, Modifier.matchParentSize()); card(Modifier.align(Alignment.Center).padding(Gap.l).widthIn(max = 440.dp)) }
