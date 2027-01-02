package bench.demo

import bench.scene.P3
import bench.model.*
import bench.theme.Look
import bench.theme.Palette
import bench.theme.SCHEMES

/** One situation worth a picture. */
class Shot(val id: String, val title: String, /** the size of things in inches */ val inches: Boolean = false, val state: (Palette) -> UiState)

private fun sliced(c: Palette) = Data.base(c).copy(step = Step.Preview, sliced = Data.sliced(c))

/** Every screen of the app once, in the order in which a person meets them. */
val SHOTS: List<Shot> = listOf(
    Shot("01-welcome-printer", "First start: which printer") { Data.base(it).copy(page = Page.Welcome, welcome = 0, printers = Data.catalog) },
    Shot("02-welcome-material", "First start: which materials") { Data.base(it).copy(page = Page.Welcome, welcome = 1) },
    Shot("03-welcome-mode", "First start: how much to see, and the colors") { Data.base(it).copy(page = Page.Welcome, welcome = 2) },
    Shot("04-begin", "Nothing on the plate: three ways to begin") { Data.base(it).copy(items = emptyList(), project = "Untitled", canUndo = false) },
    Shot("05-model-easy", "Model, Easy") { Data.base(it) },
    Shot("06-model-intermediate", "Model, Intermediate, turning the part") { Data.base(it).copy(mode = Mode.Intermediate, tool = "turn", items = listOf(Data.bracket.copy(turn = 30f))) },
    Shot("07-model-pro", "Model, Pro, parts and their own settings") { Data.base(it).copy(mode = Mode.Pro, items = Data.many, project = "Bearing kit") },
    Shot("08-settings-easy", "Settings, Easy") { Data.base(it).copy(step = Step.Settings) },
    Shot("09-settings-intermediate", "Settings, Intermediate, with the drawing of the open setting") { Data.base(it).copy(mode = Mode.Intermediate, step = Step.Settings, groups = Data.groups(Data.changedKeys), changes = Data.changes, group = "layers", open = "layer_height") },
    Shot("10-settings-pro", "Settings, Pro, everything the engine has") { Data.base(it).copy(mode = Mode.Pro, step = Step.Settings, rawPage = "Strength") },
    Shot("11-settings-pro-search", "Settings, Pro, searching all of them") { Data.base(it).copy(mode = Mode.Pro, step = Step.Settings, search = "overhang") },
    Shot("12-slicing", "Slicing") { Data.base(it).copy(step = Step.Preview, slicing = 46, slicingText = "Infill and surfaces") },
    Shot("13-preview-easy", "Preview, Easy") { sliced(it).copy(layer = 232) },
    Shot("14-preview-intermediate", "Preview, Intermediate") { sliced(it).copy(mode = Mode.Intermediate, layer = 118, needle = Data.needle(118), move = 0.62f) },
    Shot("15-preview-pro", "Preview, Pro, colored by speed") { sliced(it).copy(mode = Mode.Pro, layer = 176, needle = Data.needle(176), move = 0.38f, colorBy = ColorBy.Speed, fromLayer = 1) },
    Shot("16-print-easy", "Print, Easy") { sliced(it).copy(step = Step.Print) },
    Shot("17-print-pro", "Print, Pro, all printers and their materials") { sliced(it).copy(step = Step.Print, mode = Mode.Pro, printer = Data.printers[1].copy(ready = Ready.Ready), printers = Data.printers.map { p -> if (p.id == "k2") p.copy(ready = Ready.Ready) else p }, slots = mapOf(0 to 1)) },
    Shot("18-printing", "A print running") { sliced(it).copy(step = Step.Print, mode = Mode.Intermediate, running = Data.running) },
    Shot("19-warning", "A warning with its fix") { Data.base(it).copy(supportsAuto = false, checks = Data.checks(false), notices = listOf(Data.overhang), items = listOf(Data.bracket.copy(supports = false, problem = "The arm hangs in the air"))) },
    Shot("20-problem", "A problem that stops the print, with three ways out") { Data.base(it).copy(notices = listOf(Data.tooTall), items = listOf(Data.bracket.copy(blocked = true, problem = "Too tall"))) },
    Shot("21-customized", "Easy shows what was changed elsewhere, and the way back") { Data.base(it).copy(step = Step.Settings, groups = Data.groups(Data.changedKeys), changes = Data.changes, ask = Ask.Customized(Data.changes)) },
    Shot("22-sites", "The five model sites") { Data.base(it).copy(page = Page.Sites) },
    Shot("23-site", "A model site inside the app") { Data.base(it).copy(page = Page.Site, site = "printables") },
    Shot("24-print-or-edit", "Print or edit: where the model is from and what is allowed") { Data.base(it).copy(items = emptyList(), project = "Untitled", ask = Ask.PrintOrEdit("Bearing bracket", "107 × 56 × 66 mm, 84,212 triangles", "bracket", Data.origin, Mode.Easy)) },
    Shot("25-prepare", "Pro asks once how a mesh is prepared") { Data.base(it).copy(mode = Mode.Pro, ask = Ask.Prepare("Bearing bracket", 84212, "It is closed. 31 flat faces and 14 round holes can be found.")) },
    Shot("26-design-easy", "Design, Easy") { Data.base(it).copy(page = Page.Design, project = "Mounting plate", design = Data.design.copy(sketch = false, shape = "plate", tool = null)) },
    Shot("27-design-size", "Design: a tap on a size opens the keys") { Data.base(it).copy(page = Page.Design, project = "Mounting plate", mode = Mode.Intermediate, design = Data.design.copy(sketch = false, shape = "plate", tool = null, sizeOpen = "Height", typed = "28")) },
    Shot("28-design-pro", "Design, Pro: sketch with sizes, history with its marker") { Data.base(it).copy(page = Page.Design, project = "Mounting plate", mode = Mode.Pro, design = Data.design) },
    Shot("29-lesson", "A lesson points at the next thing") { Data.base(it).copy(step = Step.Settings, supportsAuto = false, supportsNote = "Needed here: under the arm", lesson = Data.lessons[0], lessonStep = 3) },
    Shot("30-lesson-3d", "A lesson over the 3D view") { Data.base(it).copy(page = Page.Design, project = "Lesson", design = Data.design.copy(sketch = false, shape = "plate", tool = null), lesson = Data.lessons[4], lessonStep = 2) },
    Shot("31-learn", "All lessons") { Data.base(it).copy(page = Page.Learn) },
    Shot("32-look", "Look") { Data.base(it).copy(page = Page.Look) },
    Shot("75-look-own", "Make your own look, beside the program") { Data.base(it).copy(page = Page.LookOwn, step = Step.Model, look = ownLook()) },
    Shot("76-look-mine", "Look, a light one, with two of one's own") { Data.base(it).copy(page = Page.Look, look = ownLook().copy(scheme = "paper", light = bench.theme.Light.Light)) },
    Shot("77-look-clock", "Look, changing by the clock") { Data.base(it).copy(page = Page.Look, look = bench.theme.Look("arctic", bench.theme.Light.Clock, night = "midnight")) },
    Shot("33-plugins", "Plugins and what each can reach") { Data.base(it).copy(page = Page.Plugins, mode = Mode.Pro) },
    Shot("34-find", "One field for everything") { Data.base(it).copy(page = Page.Command, mode = Mode.Pro, search = "seam") },
    Shot("35-cad-empty", "Design tool: the beginning") { Data.base(it).copy(page = Page.Design, project = "New part", cad = CadState(hint = "Start with a shape, or open a model.")) },
    Shot("36-cad-shape", "Design tool: a shape is selected") { Data.base(it).copy(page = Page.Design, project = "Mounting plate", cad = Data.cad) },
    Shot("37-cad-armed", "Design tool: the next touch says where the hole goes") { Data.base(it).copy(page = Page.Design, project = "Mounting plate", cad = Data.cad.copy(selected = "none", values = emptyList(), handles = emptyList(), marks = emptyList(), how = null, spot = null, armed = "hole", hint = "Touch the face the hole goes into.")) },
    Shot("38-cad-opened", "Design tool: a downloaded model, and what was done to it") { Data.base(it).copy(page = Page.Design, project = "Bearing bracket", mode = Mode.Pro, cad = Data.cadOpened) },
    Shot("39-cad-busy", "Design tool: a model is prepared") { Data.base(it).copy(page = Page.Design, project = "New part", cad = CadState(busy = CadBusy("Finding the faces of Bearing bracket", 62, true))) },
    Shot("40-cad-lesson", "Design tool: a lesson") { Data.base(it).copy(page = Page.Design, project = "Lesson", cad = Data.cad, lesson = Lesson("name-tag", "A name tag", "", 2, List(5) { bench.parts.LessonStep("tool:hole", "A hole for the ring", "Tap Hole and touch the plate near its right end.") }, 0, "Designing", bench.icons.Icons.Sketch), lessonStep = 3) },
    Shot("41-prepare-steps", "Pro: each step of the preparation") { Data.base(it).copy(mode = Mode.Pro, ask = Ask.PrepareSteps("Bearing bracket", withUnit = true)) },
    Shot("42-cad-round", "Design tool: a rounding that is too large, and what fits") { Data.base(it).copy(page = Page.Design, project = "Mounting plate", cad = Data.cad.copy(name = "Rounding", kind = "round", how = null,
        values = listOf(bench.model.CadValue("size", "Radius", "30", "mm")), marks = Data.cad.marks.take(1).map { m -> m.copy(key = "size", name = "Radius", value = "30", lead = "R", a = m.fromB, b = m.fromB, fromA = m.fromB) },
        message = "30 mm is too much here. 8 mm is the most.", offer = bench.model.CadOffer(null, "Use 8 mm", "fit"))) },
    Shot("43-cad-changes", "Design tool: what was changed on a downloaded model") { Data.base(it).copy(page = Page.Design, project = "Bearing bracket", mode = Mode.Pro,
        cad = Data.cadOpened.copy(compared = bench.model.CadCompared(1240.0, 410.0, P3(60f, 40f, 12f), 18620.0))) },
    Shot("44-cad-draw", "Design tool: a drawing with a hole, its sizes, ready to be pulled up") { Data.base(it).copy(page = Page.Design, project = "Mounting plate", cad = Data.drawing, eye = bench.scene.Eye(P3(0f, 0f, 0f), 170f, 0f, 89.9f)) },
    Shot("45-cad-hint", "Design tool: a hint of two lines, over the picture and not under the panel") { Data.base(it).copy(page = Page.Design, project = "Mounting plate", cad = Data.cad.copy(name = "Rounding", kind = "round", how = null,
        values = listOf(bench.model.CadValue("size", "Radius", "2", "mm")), marks = Data.cad.marks.take(1), hint = "Touch more edges, or pull the arrow. A rounded edge touched again is taken back.")) },
    Shot("46-cad-rules", "Design tool: two lines are picked, and what can be made of them") { Data.base(it).copy(page = Page.Design, mode = Mode.Intermediate, project = "Mounting plate", cad = Data.rules, eye = bench.scene.Eye(P3(0f, 0f, 0f), 170f, 0f, 89.9f)) },
    Shot("47-cad-flat", "Design tool: a drawing without any part, and the ways to save it") { Data.base(it).copy(page = Page.Design, project = "Gasket", cad = Data.flat) },
    Shot("48-cad-paper", "Design tool: the drawing of a part on paper") { Data.base(it).copy(page = Page.Design, mode = Mode.Intermediate, project = "Mounting plate", cad = Data.onPaper) },
    Shot("59-cad-lesson-touch", "Design tool: a lesson waits for a touch in the picture, and its card keeps off it") { Data.base(it).copy(page = Page.Design, project = "Lesson", cad = Data.cad.copy(selected = "none", values = emptyList(), handles = emptyList(), marks = emptyList(), how = null, spot = null, armed = "hole", hint = "Touch the face the hole goes into."), lesson = Lesson("name-tag", "A name tag", "", 2, List(5) { bench.parts.LessonStep("tool:hole", "A hole for the ring", "Tap Hole and touch the plate near its right end.") }, 0, "Designing", bench.icons.Icons.Sketch), lessonStep = 3) },
    Shot("49-cad-thread", "Design tool: a screw thread on a pin, its size, and what fits") { Data.base(it).copy(page = Page.Design, project = "Knob", cad = Data.cad.copy(name = "Screw thread", kind = "thread", how = null, marks = emptyList(), handles = emptyList(),
        values = listOf(bench.model.CadValue("gap", "Gap", "0.3", "mm"), bench.model.CadValue("length", "Length (0: all of it)", "12", "mm")), pick = bench.model.CadPick("Size", listOf("M8", "M10", "M12", "Own size"), 1), mates = listOf("nut", "cap"),
        filament = listOf("Prints well: with a 0.4 mm nozzle that is so from M8 on.", "The gap is the play between the two threads, half of it on each. Too tight: more. Wobbly: less."))) },
    Shot("50-inches-size", "Sizes in inches, layer heights in mm") { Data.base(it).copy(mode = Mode.Intermediate, tool = "size") }.inches(),
    Shot("52-cost", "What it costs: four filaments, one white and one black, much purged") { Data.base(it).copy(page = Page.Cost, mode = Mode.Intermediate, step = Step.Preview, cost = DemoCost.four) },
    Shot("53-cost-easy", "What it costs: one filament, nothing entered yet") { Data.base(it).copy(page = Page.Cost, step = Step.Preview, cost = DemoCost.one) },
    Shot("54-spools", "My spools: the list, one open beside it") { Data.base(it).copy(page = Page.Spools, spools = DemoShelf.open) },
    Shot("55-spools-list", "My spools: only the list, one filament runs low") { Data.base(it).copy(page = Page.Spools, spools = DemoShelf.list) },
    Shot("56-spools-empty", "My spools: nothing there yet") { Data.base(it).copy(page = Page.Spools, spools = DemoShelf.empty) },
    Shot("57-spools-add", "My spools: a new one in three answers") { Data.base(it).copy(page = Page.Spools, spools = DemoShelf.adding) },
    Shot("58-spools-weigh", "My spools: nobody knows yet how heavy the empty spool is") { Data.base(it).copy(page = Page.Spools, spools = DemoShelf.unknown) },
    Shot("60-spools-low", "My spools: below which weight a filament runs low") { Data.base(it).copy(page = Page.Spools, spools = DemoShelf.limits) },
    Shot("61-spool-pick", "Which spool hangs in this slot") { Data.base(it).copy(ask = DemoShelf.pick) },
    Shot("62-prints", "Prints: the list, one that failed open beside it") { Data.base(it).copy(page = Page.Prints, prints = DemoPrints.open) },
    Shot("63-prints-list", "Prints: only the list, one is waiting for a word, one thing to do at the printer") { Data.base(it).copy(page = Page.Prints, prints = DemoPrints.list) },
    Shot("64-prints-sums", "Prints: what each month took") { Data.base(it).copy(page = Page.Prints, prints = DemoPrints.sums) },
    Shot("65-prints-printers", "Prints: hours of the printers, and what is to be done") { Data.base(it).copy(page = Page.Prints, prints = DemoPrints.printers) },
    Shot("66-compare", "Compare: Fine, Standard and Fast, all done") { Data.base(it).copy(page = Page.Compare, step = Step.Preview, compare = DemoPrints.compared) },
    Shot("67-compare-running", "Compare: one done, one slicing, one that does not work") { Data.base(it).copy(page = Page.Compare, step = Step.Preview, compare = DemoPrints.comparing) },
    Shot("68-strength-impact", "Easy: Impact and Watertight, with time and grams where they are known") { Data.base(it).copy(step = Step.Settings, sheetLarge = true, profile = Data.impact) },
    Shot("69-profile-folded", "Intermediate: the choice in one line") { Data.base(it).copy(mode = Mode.Intermediate, step = Step.Settings, sheetLarge = true, profile = Data.impact, groups = Data.groups(Data.changedKeys), changes = Data.changes, group = "walls") },
    Shot("70-profile-open", "Intermediate: the choice open, every line can be changed") { Data.base(it).copy(mode = Mode.Intermediate, step = Step.Settings, sheetLarge = true, profile = Data.impact.copy(open = true)) },
    Shot("74-supports-ways", "Intermediate: how supports come off, with a second filament that can do it") { Data.base(it).copy(mode = Mode.Intermediate, step = Step.Settings, sheetLarge = true, group = "supports", profile = Data.impact.copy(ways = Data.ways.map { w -> w.copy(on = false) } + Way("other2", "From the other filament", "PETG, filament 2: it doesn't weld to PLA", on = true), notes = listOf("come" to "Each layer with both filaments needs a change, which takes time and material."))) },
    Shot("79-cad-inside", "Design tool: a look into the part, cut open from the front") { Data.base(it).copy(page = Page.Design, project = "Mounting plate", cad = Data.cad.copy(selected = "none", name = "", values = emptyList(), marks = emptyList(), how = null, spot = null,
        handles = listOf(bench.model.CadHandle("section", P3(0f, 0f, 14f), P3(0f, -1f, 0f))), inside = bench.model.CadInside("front", 25.0, 50.0, "25"))) },
    Shot("71-profile-vase", "Easy: with the vase on some of it can do nothing") { Data.base(it).copy(step = Step.Settings, sheetLarge = true, profile = Data.vase) },
    Shot("72-what-changes", "What changes, as a list") { Data.base(it).copy(step = Step.Settings, profile = Data.impact, ask = Ask.WhatChanges) },
    Shot("73-by-hand", "Strong would replace a value set by hand") { Data.base(it).copy(step = Step.Settings, profile = Data.impact, ask = Ask.Replace("Strong replaces a value that you set by hand:", listOf(Change("Wall loops", "5", "4", "", "wall_loops")), "strong")) },
    Shot("51-inches-find", "The search knows the switch") { Data.base(it).copy(page = Page.Command, mode = Mode.Pro, search = "inch") }.inches(),
)

private fun ownLook(): bench.theme.Look {
    fun own(id: String, name: String, from: String, vararg more: Pair<String, String>) = bench.theme.Looks.presets.first { it.id == from }.with("id" to id, "name" to name, "note" to "", *more).text
    return bench.theme.Look("m1", mine = listOf(own("m1", "Garage", "foundry", "main" to "#FF6A3D", "second" to "#5CD6C0", "sky" to "#33505E"), own("m2", "Night shift", "midnight", "main" to "#F2C14E")))
}
private fun Shot.inches() = Shot(id, title, true, state)

/** on small screens the page of plugins starts with the list, without one chosen */
fun Shot.on(phone: Boolean): (Palette) -> UiState = { c -> state(c).let { s -> if (phone && s.page == Page.Plugins) s.copy(plugin = null) else s } }

fun palette(look: Look) = SCHEMES.first { it.id == look.scheme }.let { if (look.light == bench.theme.Light.Light) it.light else it.dark }
