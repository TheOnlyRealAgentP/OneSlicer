package org.orcaport.mobile.examples

import org.orcaport.mobile.engine.jobj
import org.json.JSONObject
import org.orcaport.mobile.ui.DeskCheck
import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.parts.LessonCard
import bench.parts.LessonMark
import bench.parts.LessonStep
import bench.model.Units
import bench.parts.LocalLessonPlaces
import bench.parts.lessonTarget
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.orcaport.mobile.AppState
import org.orcaport.mobile.look.isWide
import org.orcaport.mobile.MainTab
import org.orcaport.mobile.prepare.PanelButton
import org.orcaport.mobile.ui.DeskInput
import org.orcaport.mobile.ui.desk
import org.orcaport.mobile.ui.deskText
import org.orcaport.mobile.ui.tr

/** The bar at the top of the Models tab. Nothing here ever opens by itself. */
@Composable
fun ExamplesBar(app: AppState) {
    val x = app.examples
    LaunchedEffect(app.ready) { x.load() }
    val c = desk()
    Row(Modifier.fillMaxWidth().background(c.header).clickable { x.fold(!x.folded) }.heightIn(min = 44.dp).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(tr("Examples and useful objects"), Modifier.weight(1f), style = deskText(15, FontWeight.SemiBold), maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(tr(if (x.folded) "Show" else "Hide"), style = deskText(13, color = c.accent))
    }
}

/**
 * Learn and the shelf. It does not scroll by itself: the screen around it does. A wide window shows both; a phone one of
 * the two, chosen at the top, so that nobody pushes past ten guides to reach the objects.
 */
@Composable
fun ExamplesContent(app: AppState, modifier: Modifier = Modifier) {
    val x = app.examples
    val wide = isWide()
    // the guide that sends to an object's button needs the objects
    val sent = x.running?.let { it.example.steps.getOrNull(it.step)?.target?.startsWith("change:") } == true
    val learning = x.learning && !sent
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val gap = 10.dp
        val columns = if (wide) maxOf(1, ((maxWidth - 32.dp + gap) / (220.dp + gap)).toInt()) else if (maxWidth >= 320.dp) 2 else 1
        val card = (maxWidth - 32.dp - gap * (columns - 1)) / columns
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(gap)) {
            if (!wide) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Chosen(tr("Useful objects") + " (${x.shelf.all})", !learning, Modifier.weight(1f)) { x.side(false) }
                Chosen(tr("Learn") + " (${x.list.size})", learning, Modifier.weight(1f)) { x.side(true) }
            }
            // what was searched for stands right under the field: the guides give way
            if (if (wide) x.search.isBlank() else learning) Guides(app, wide, columns, card, gap)
            if ((wide || !learning) && x.shelf.all > 0) Objects(app, wide, columns, card, gap)
        }
    }
}

@Composable
private fun Chosen(name: String, on: Boolean, modifier: Modifier = Modifier, pick: () -> Unit) {
    val c = desk()
    Box(modifier.clip(RoundedCornerShape(org.orcaport.mobile.ui.Skin.corner(3.dp))).background(if (on) c.selection else c.header).border(org.orcaport.mobile.ui.Skin.line, if (on) c.accent else c.border, RoundedCornerShape(org.orcaport.mobile.ui.Skin.corner(3.dp)))
        .clickable(onClick = pick).heightIn(min = 44.dp).padding(horizontal = 14.dp), Alignment.Center) { Text(name, style = deskText(13), maxLines = 1, overflow = TextOverflow.Ellipsis) }
}

@Composable
private fun Guides(app: AppState, wide: Boolean, columns: Int, card: Dp, gap: Dp) {
    val x = app.examples
    val c = desk()
    // once one guide is done, a wide window keeps to one row, the unfinished first, so that the objects are near
    var all by remember { mutableStateOf(false) }
    val few = wide && !all && x.done.isNotEmpty() && x.list.size > columns
    if (wide) Row(verticalAlignment = Alignment.CenterVertically) {
        Text(tr("Learn"), style = deskText(16, FontWeight.Bold))
        if (wide && x.done.isNotEmpty() && x.list.size > columns) Text(tr(if (few) "Show all" else "Show fewer") + if (few) " (${x.list.size})" else "",
            Modifier.clickable { all = !all }.heightIn(min = 36.dp).padding(horizontal = 14.dp, vertical = 8.dp), style = deskText(13, color = c.accent))
    }
    Text(tr("Short guided examples with parts of ours. Your own project and settings are given back."), style = deskText(13, color = c.textDim))
    fun mark(e: Example) = if (e.id in x.done) "✓ " + tr("done") else ""
    // a phone: a row for each, with a small picture
    if (!wide) for (e in x.list) Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(org.orcaport.mobile.ui.Skin.corner(4.dp))).background(c.header).border(org.orcaport.mobile.ui.Skin.line, c.border, RoundedCornerShape(org.orcaport.mobile.ui.Skin.corner(4.dp))).padding(8.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Picture(e.picture, Modifier.size(90.dp, 68.dp))
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(tr(e.name), Modifier.weight(1f), style = deskText(14, FontWeight.SemiBold), maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(mark(e), style = deskText(12, color = c.accent))
            }
            Text(tr(e.line), style = deskText(12, color = c.textDim), maxLines = 2, overflow = TextOverflow.Ellipsis)
            @OptIn(ExperimentalLayoutApi::class)
            FlowRow(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                PanelButton(tr("Show me"), primary = true) { x.open(e.id, true) }
                PanelButton(tr("Just open it")) { x.open(e.id, false) }
            }
        }
    }
    else {
        val list = if (few) x.list.sortedBy { it.id in x.done }.take(columns) else x.list
        for (row in list.chunked(columns)) Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
            for (e in row) Card(card, e.picture, tr(e.name), tr(e.line), tr("About") + " ${e.minutes} min", mark(e)) {
                PanelButton(tr("Show me"), primary = true) { x.open(e.id, true) }
                PanelButton(tr("Just open it")) { x.open(e.id, false) }
            }
        }
    }
}

@Composable
private fun Objects(app: AppState, wide: Boolean, columns: Int, card: Dp, gap: Dp) {
    val x = app.examples
    val c = desk()
    if (wide) Text(tr("Useful objects"), Modifier.padding(top = 8.dp), style = deskText(16, FontWeight.Bold))
    // the first letter moves the field up, with room for what it finds
    val near = remember { BringIntoViewRequester() }
    val below = with(androidx.compose.ui.platform.LocalDensity.current) { 260.dp.toPx() }
    LaunchedEffect(x.search.isBlank()) { if (x.search.isNotBlank()) { withFrameNanos { }; near.bringIntoView(androidx.compose.ui.geometry.Rect(0f, 0f, 1f, below)) } }
    DeskInput(x.search, true, false, Modifier.fillMaxWidth().widthIn(max = 420.dp).bringIntoViewRequester(near), placeholder = tr("Search"), onType = { x.look(words = it) }) { x.look(words = it) }
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        for ((id, name) in listOf("" to "All") + x.shelf.groups) Chosen(tr(name), x.group == id) { x.look(inGroup = id) }
        Chosen(tr("Surprise me"), false) { x.surprise() }
    }
    if (x.group == "maker") Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        PanelButton(tr("Make this a maker")) { x.askOwn() }
        PanelButton(tr("Add a maker file")) { x.addOwn() }
    }
    x.candidates?.let { OwnMaker(app, it) }
    if (x.shelf.objects.isEmpty()) Text(tr("Nothing by that name."), style = deskText(13, color = c.textDim))
    for (row in x.shelf.objects.chunked(columns)) Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
        for (o in row) ObjectCard(app, card, o)
    }
}

/** One useful object. Where a few sizes say it all, the card asks them before it is made. */
@Composable
private fun ObjectCard(app: AppState, width: Dp, o: Shelved) {
    val x = app.examples
    val c = desk()
    val asks = o.design.isNotEmpty() && (o.sizes.isNotEmpty() || o.texts.isNotEmpty())
    var open by remember(o.id) { mutableStateOf(false) }
    // what was typed means something in the unit it was typed in
    val typed = remember(o.id, Units.inches) { androidx.compose.runtime.mutableStateMapOf<String, String>() }
    fun number(v: Double) = if (v == Math.rint(v)) v.toLong().toString() else v.toString()
    // lengths are kept in mm and shown in the unit that is set; an angle stays an angle
    fun shown(z: Size, v: Double) = if (z.unit == "mm") Units.field(v) else number(v)
    fun unit(z: Size) = if (z.unit == "mm") Units.name else z.unit
    fun size(z: Size): Double? {
        val text = typed[z.name] ?: return z.value
        val v = if (z.unit == "mm") Units.read(text) else text.trim().replace(',', '.').toDoubleOrNull()
        // half a shown step of give, so that a limit typed in inches is the limit
        val give = if (z.unit == "mm" && Units.inches) 0.02 else 0.0
        return v?.takeIf { it >= z.min - give && it <= z.max + give }?.coerceIn(z.min, z.max)
    }
    val wrong = o.sizes.any { size(it) == null } || o.texts.any { t -> (typed["t${t.step}"] ?: t.value).trim().let { it.isEmpty() || it.length > t.max } }
    fun sizes() = if (open) o.sizes.associate { it.name to size(it)!! } else emptyMap()
    fun texts() = if (open) o.texts.associate { it.step.toString() to (typed["t${it.step}"] ?: it.value) } else emptyMap()
    Card(width, o.picture, tr(o.name), tr(o.line), if (o.colors > 1) "${o.colors} " + tr("colors") else "", "", extra = {
        if (open) Column(Modifier.padding(top = 6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            for (z in o.sizes) Field(width, tr(z.label)) { m ->
                DeskInput(typed[z.name] ?: shown(z, z.value), true, !Units.inches, m, unit(z), onType = { typed[z.name] = it }) { typed[z.name] = it }
            }
            for (t in o.texts) Field(width, tr(t.label)) { m ->
                DeskInput(typed["t${t.step}"] ?: t.value, true, false, m, onType = { typed["t${t.step}"] = it }) { typed["t${t.step}"] = it }
            }
            for (z in o.sizes) if (size(z) == null) Text(tr(z.label) + ": ${shown(z, z.min)} " + tr("to") + " ${shown(z, z.max)} ${unit(z)}", style = deskText(12, color = c.modified))
            for (t in o.texts) if ((typed["t${t.step}"] ?: t.value).trim().length !in 1..t.max) Text(tr(t.label) + ": 1 " + tr("to") + " ${t.max} " + tr("letters"), style = deskText(12, color = c.modified))
        }
        if (asks) Text(tr(if (open) "As it comes" else "Set sizes"), Modifier.clickable { open = !open; typed.clear() }.heightIn(min = 36.dp).padding(top = 6.dp), style = deskText(13, color = c.accent))
        @Composable fun Link(words: String, press: () -> Unit) = Text(tr(words), Modifier.clickable(onClick = press).heightIn(min = 36.dp).padding(top = 8.dp), style = deskText(13, color = c.accent))
        Link(if (o.favorite) "Remove from favorites" else "Add to favorites") { x.favorite(o.id) }
        if (o.own) Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) { Link("Share") { x.shareOwn(o.id, o.name) }; Link("Remove") { x.removeOwn(o.id) } }
    }) {
        if (o.maker) { PanelButton(tr("Make it"), primary = true) { x.used(o.id); app.look?.make("open", o.id) }; return@Card }
        PanelButton(tr("Print it"), primary = true) { if (!open || !wrong) { x.used(o.id); x.print(o.id, sizes(), texts()) } }
        if (o.design.isNotEmpty() && app.look != null) Box(Modifier.lessonTarget("change:${o.id}")) { PanelButton(tr("Change it")) { if (!open || !wrong) { x.used(o.id); x.change(o.id, sizes(), texts()) } } }
    }
}

/** "Make this a maker": which sizes and texts of the open design stay open, what they are called and how far they go. */
@Composable
private fun OwnMaker(app: AppState, candidates: List<JSONObject>) {
    val x = app.examples
    val c = desk()
    val typed = x.ownTyped
    val open = x.ownOpen
    // lengths are shown and typed in the unit that is set; the engine takes mm
    fun shown(q: JSONObject, part: String) = if (q.getString("kind") == "size") Units.field(q.optDouble(part)) else q.optString(part)
    fun value(key: String, part: String, start: String) = typed["$key $part ${Units.name}"] ?: start
    Column(Modifier.fillMaxWidth().widthIn(max = 640.dp).border(1.dp, c.border, RoundedCornerShape(4.dp)).padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(tr("What may be changed in your maker?"), style = deskText(15, FontWeight.SemiBold))
        DeskInput(x.ownName, true, false, Modifier.fillMaxWidth(), placeholder = tr("Name of the maker"), onType = { x.ownName = it }) { x.ownName = it }
        for (q in candidates) {
            val key = q.getString("key")
            val text = q.getString("kind") == "text"
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                DeskCheck(open[key] == true) { open[key] = it }
                Text(q.optString("label") + ": " + shown(q, "value") + if (q.getString("kind") == "size") " " + Units.name else "", Modifier.weight(1f), style = deskText(13))
            }
            if (open[key] == true) Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                DeskInput(value(key, "label", q.optString("label")), true, false, Modifier.fillMaxWidth(), placeholder = tr("What it is called"), onType = { typed["$key label ${Units.name}"] = it }) { typed["$key label ${Units.name}"] = it }
                if (!text) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for ((part, words) in listOf("min" to "Smallest", "max" to "Largest")) DeskInput(value(key, part, shown(q, part)), true, !Units.inches, Modifier.weight(1f), tr(words), onType = { typed["$key $part ${Units.name}"] = it }) { typed["$key $part ${Units.name}"] = it }
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            PanelButton(tr("Save the maker"), primary = true) {
                x.makeOwn(x.ownName, candidates.filter { open[it.getString("key")] == true }.map { q ->
                    val key = q.getString("key")
                    fun number(part: String): Double {
                        val text = typed["$key $part ${Units.name}"]?.trim() ?: return q.optDouble(part)
                        return (if (q.getString("kind") == "size") Units.read(text) else text.replace(',', '.').toDoubleOrNull()) ?: 0.0
                    }
                    jobj("key" to key, "label" to value(key, "label", q.optString("label")), "min" to number("min"), "max" to number("max"))
                })
            }
            PanelButton(tr("Cancel")) { x.noOwn() }
        }
    }
}

/** A size's name beside its field, or over it where the card is narrow. */
@Composable
private fun Field(card: Dp, label: String, input: @Composable (Modifier) -> Unit) {
    if (card < 220.dp) Column { Text(label, style = deskText(12)); input(Modifier.fillMaxWidth()) }
    else Row(verticalAlignment = Alignment.CenterVertically) { Text(label, Modifier.weight(1f), style = deskText(12), maxLines = 2); input(Modifier.width(112.dp)) }
}

@Composable
private fun Picture(path: String, modifier: Modifier) {
    var image by remember(path) { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(path) { if (path.isNotEmpty()) image = withContext(Dispatchers.IO) { runCatching { BitmapFactory.decodeFile(path)?.asImageBitmap() }.getOrNull() } }
    Box(modifier.background(desk().panel), Alignment.Center) { image?.let { Image(it, null, Modifier.fillMaxSize().padding(4.dp)) } }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Card(width: Dp, picture: String, name: String, line: String, note: String, mark: String, extra: @Composable ColumnScope.() -> Unit = {}, buttons: @Composable RowScope.() -> Unit) {
    val c = desk()
    Column(Modifier.width(width).clip(RoundedCornerShape(org.orcaport.mobile.ui.Skin.corner(4.dp))).background(c.header).border(org.orcaport.mobile.ui.Skin.line, c.border, RoundedCornerShape(org.orcaport.mobile.ui.Skin.corner(4.dp)))) {
        Picture(picture, Modifier.fillMaxWidth().height(104.dp))
        Column(Modifier.padding(horizontal = 10.dp, vertical = 8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(name, Modifier.weight(1f), style = deskText(14, FontWeight.SemiBold), maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(mark, style = deskText(12, color = c.accent))
            }
            Text(line, Modifier.heightIn(min = 34.dp), style = deskText(12, color = c.textDim), maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (note.isNotEmpty()) Text(note, style = deskText(12, color = c.textDim))
            extra()
            FlowRow(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp), content = { buttons() })
        }
    }
}

/** The guide: the thing to touch is marked, one card says one thing. It waits and never locks the screen. */
@Composable
fun GuideLayer(app: AppState) {
    val x = app.examples
    val r = x.running ?: return
    // what the steps watch: looked at again and again, so that no change goes unseen (a setting changed by hand says nothing)
    LaunchedEffect(r.step, app.slices, app.saves) {
        while (true) {
            kotlinx.coroutines.delay(700)
            x.check()
        }
    }
    val step = r.example.steps.getOrNull(r.step)
    val places = LocalLessonPlaces.current
    // what is spoken of scrolls itself into sight
    DisposableEffect(step?.target) { places.wanted = step?.target?.takeIf { it.isNotEmpty() }; onDispose { places.wanted = null } }
    // where the named thing is not on this screen, its counterpart there; a thing that is scrolled away has no size
    fun seen(name: String) = places.at[name]?.takeIf { it.width > 4f && it.height > 4f }
    val at = step?.target?.takeIf { it.isNotEmpty() }?.let { seen(it) ?: when {
        it == "slice" || it == "export" -> seen("main")
        // the tools are in Prepare: the way there is marked
        it.startsWith("tool:") || it == "arrange" -> seen("tab:Prepare") ?: seen("tool:classic")
        it.startsWith("change:") -> seen("tab:Models")
        // on a phone the switches are one step of the path away
        it == "supports" || it == "strength" || it == "hold" || it == "material" -> seen("station:Settings")
        else -> null
    } }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        if (at != null) LessonMark(at, what = "${r.example.id} ${r.step}")
        // below this the screens are the phone's, with the main action along the bottom (LookTheme.isWide)
        val narrow = maxWidth < 840.dp
        // the card stays off the thing it speaks of: above or below it, and on the other side
        // on a phone the part is in the upper half: the card lies over the panel below it, unless the thing it speaks of is there
        val panel = with(androidx.compose.ui.platform.LocalDensity.current) { 150.dp.toPx() }
        val low = if (narrow) at == null || at.center.y < constraints.maxHeight * 0.55f || at.center.y > constraints.maxHeight - panel else at == null || at.center.y < constraints.maxHeight / 2
        // in the design tool the main action sits low on the right: the card takes the other side, past the tools
        val designing = app.look?.designing == true
        val left = designing || at != null && at.center.x > constraints.maxWidth * 0.55f
        // over the preview the ruler of the layers stays free
        val ruler = if (!left && app.tab == MainTab.Preview) 96.dp else 12.dp
        val place = Modifier.align(if (narrow) (if (low) Alignment.BottomCenter else Alignment.TopCenter) else if (low) (if (left) Alignment.BottomStart else Alignment.BottomEnd) else if (left) Alignment.TopStart else Alignment.TopEnd)
            .padding(start = if (designing && !narrow) 96.dp else 12.dp, end = if (narrow) 12.dp else ruler).padding(top = 96.dp, bottom = if (narrow) 132.dp else 20.dp).widthIn(max = if (narrow) 420.dp else 344.dp)
        if (step != null) Column(place) {
            // one step back, to read it again
            if (r.step > 0) Box(Modifier.clip(RoundedCornerShape(org.orcaport.mobile.ui.Skin.corner(4.dp))).background(desk().panel)) { PanelButton(tr("Back")) { x.back() } }
            LessonCard(tr(r.example.name), r.step + 1, r.example.steps.size, LessonStep(step.target, tr(step.title), tr(step.text), step.waits),
                if (step.waits) tr("Waiting for you") else null, { x.leave() }, { x.next() }, onNext = if (step.waits) null else ({ x.next() }))
        } else Column(place.clip(RoundedCornerShape(org.orcaport.mobile.ui.Skin.corner(4.dp))).background(desk().panel).border(org.orcaport.mobile.ui.Skin.line, desk().border, RoundedCornerShape(org.orcaport.mobile.ui.Skin.corner(4.dp))).padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(tr(r.example.name) + ": " + tr("done"), style = deskText(15, FontWeight.SemiBold))
            Text(tr(r.example.learned), style = deskText(14))
            val next = x.list.firstOrNull { it.id == r.example.next }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (next != null) PanelButton(tr("Next:") + " " + tr(next.name), primary = true) { x.open(next.id, true) }
                PanelButton(tr("Finish")) { x.leave() }
            }
            Text(tr("Finish gives you back your plate and settings."), style = deskText(12, color = desk().textDim))
            Text(tr("Keep this part instead"), Modifier.clickable { x.keepIt() }.heightIn(min = 36.dp), style = deskText(13, color = desk().accent))
        }
    }
}
