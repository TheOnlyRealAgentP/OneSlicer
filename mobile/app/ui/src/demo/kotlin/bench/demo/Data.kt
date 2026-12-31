package bench.demo

import androidx.compose.ui.graphics.Color
import bench.icons.Icons
import bench.model.*
import bench.parts.HistoryItem
import bench.parts.LessonStep
import bench.parts.LineKind
import bench.parts.Tone
import bench.scene.P3
import bench.theme.Palette
import bench.theme.SCHEMES
import androidx.compose.ui.text.AnnotatedString

/** What the pretend engine knows. Values are those of a real system preset (K1C, 0.4 mm, 0.20 mm Standard, Generic PLA). */
object Data {
    val materials = listOf(
        Material("pla", "PLA", "Generic", Color(0xFFB9BEC4), "light gray", 220, 50, "Easy to print, stiff, not for heat", 20f),
        Material("petg", "PETG", "Generic", Color(0xFF3B6EA8), "blue", 250, 70, "Tough, takes sun and water", 22f),
        Material("abs", "ABS", "Generic", Color(0xFF26282B), "black", 260, 90, "Takes heat, needs a closed printer", 21f),
        Material("asa", "ASA", "Generic", Color(0xFFDCD8CC), "natural", 260, 90, "Like ABS, lasts outdoors", 28f),
        Material("tpu", "TPU", "Generic", Color(0xFFC4472F), "red", 230, 40, "Soft like rubber, prints slowly", 32f),
        Material("pacf", "PA-CF", "Generic", Color(0xFF3A3A3C), "carbon black", 300, 100, "Very strong, needs a hard nozzle", 60f),
    )
    private fun spools(vararg s: Spool) = s.toList()
    val printers = listOf(
        Printer("k1c", "K1C", 0.4f, P3(220f, 220f, 250f), Load.Closed, Ready.Ready, spools = spools(Spool(0, "PLA", "Generic", Color(0xFFB9BEC4), "light gray", 640)), via = "Creality", nozzleNow = 28, bedNow = 24),
        Printer("k2", "K2 Plus", 0.4f, P3(350f, 350f, 350f), Load.Closed, Ready.Printing, 134, 61, "Housing", spools(Spool(1, "PLA", "Generic", Color(0xFFB9BEC4), "light gray", 410), Spool(2, "PETG", "Generic", Color(0xFF3B6EA8), "blue", 880), Spool(3, "PLA", "Generic", Color(0xFFC4472F), "red", 120), Spool(4, "PLA", "Generic", Color(0xFF26282B), "black", 760)), "Creality", 220, 55),
        Printer("k1max", "K1 Max", 0.4f, P3(300f, 300f, 300f), Load.Closed, Ready.Finished, spools = spools(Spool(0, "ABS", "Generic", Color(0xFF26282B), "black", 300)), via = "Creality", nozzleNow = 41, bedNow = 38),
        Printer("e3", "Ender-3 V3", 0.4f, P3(220f, 220f, 250f), Load.Open, Ready.Offline, spools = spools(Spool(0, "TPU", "Generic", Color(0xFFC4472F), "red")), via = "Creality"),
        Printer("a1", "A1", 0.4f, P3(256f, 256f, 256f), Load.Open, Ready.Attention, spools = spools(Spool(1, "PLA", "Generic", Color(0xFFDCD8CC), "natural", 520), Spool(2, "PLA", "Generic", Color(0xFF3B6EA8), "blue", 90), Spool(3, "PETG", "Generic", Color(0xFF26282B), "black", 610)), via = "Bambu Lab", nozzleNow = 30, bedNow = 25),
    )
    val catalog = printers.map { it.copy(ready = Ready.Ready) } + listOf(
        Printer("p1s", "P1S", 0.4f, P3(256f, 256f, 256f), Load.Closed, via = "Bambu Lab"), Printer("mk4s", "MK4S", 0.4f, P3(250f, 210f, 220f), Load.Open, via = "Prusa"), Printer("core", "Core One", 0.4f, P3(250f, 220f, 270f), Load.Closed, via = "Prusa"),
        Printer("cc", "Centauri Carbon", 0.4f, P3(256f, 256f, 256f), Load.Closed, via = "Elegoo"), Printer("ko", "Kobra 3", 0.4f, P3(250f, 250f, 260f), Load.Open, via = "Anycubic"), Printer("ad", "Adventurer 5M", 0.4f, P3(220f, 220f, 220f), Load.Open, via = "Flashforge"), Printer("sv", "SV08", 0.4f, P3(350f, 350f, 345f), Load.Open, via = "Sovol"),
        Printer("v400", "V400", 0.4f, P3(300f, 300f, 410f), Load.Delta, via = "FLSun"), Printer("q1", "Q1 Pro", 0.4f, P3(245f, 245f, 240f), Load.Closed, via = "Qidi"), Printer("neptune", "Neptune 4", 0.4f, P3(225f, 225f, 265f), Load.Open, via = "Elegoo"),
    )
    val qualities = listOf(Quality("fine", "Fine", 0.12f, "0.12 mm Fine"), Quality("standard", "Standard", 0.20f, "0.20 mm Standard"), Quality("fast", "Fast", 0.28f, "0.28 mm Extra draft"))
    /** as lookkit/src/easy.rs says it for a K1C with PLA */
    val profile = bench.model.Profile(
        listOf(Strength("light", "Light", 2, 10, "Display and drafts"), Strength("standard", "Standard", 2, 15, "Everyday things", on = true), Strength("strong", "Strong", 4, 30, "Hooks and brackets"), Strength("extra", "Extra strong", 6, 40, "Heavy loads"), Strength("impact", "Impact", 4, 60, "Takes knocks and drops", waves = true)),
        extras = listOf(Extra("smooth", "Smooth look", "Even walls, seam at the back"), Extra("fit", "Exact fit", "Holes and pegs that fit"), Extra("water", "Watertight", "Planters and boxes that hold water"), Extra("quiet", "Quiet", "Gentle and slow, for the night"), Extra("tall", "Tall and thin", "Slower where it would swing")),
        title = "Standard strength, no extras", name = "Standard")
    private fun line(key: String, name: String, plain: String, group: String, was: String, to: String, unit: String, by: String, now: String = to, of: String = "", number: Boolean = true) = ProfileLine(key, of, name, plain, group, was, to, now, unit, number, by, if (now == to) ProfileLine.State.On else if (now == was) ProfileLine.State.Off else ProfileLine.State.Hand)
    val ways = listOf(Way("easy", "Easy to remove", "Thin tips that touch the part little", on = true), Way("balanced", "Balanced", "As the preset has it"), Way("smooth", "Smooth underside", "A closed layer close under the part"))
    /** Impact and Watertight, one line switched off and one set by hand */
    val impact = profile.copy(ways = ways,
        strengths = profile.strengths.map { it.copy(on = it.id == "impact", known = mapOf("standard" to "46 min · 14 g", "strong" to "1 h 2 min · 21 g", "impact" to "1 h 38 min · 33 g")[it.id].orEmpty()) }, extras = profile.extras.map { it.copy(on = it.id == "water") }, changed = true,
        lines = listOf(line("wall_loops", "Wall loops", "Number of walls", "walls", "2", "4", "", "Impact", "5"), line("sparse_infill_density", "Sparse infill density", "Amount of infill", "infill", "15", "60", "%", "Impact"), line("sparse_infill_pattern", "Sparse infill pattern", "Pattern of the infill", "infill", "Grid", "Gyroid", "", "Impact", number = false),
            line("top_shell_layers", "Top shell layers", "Layers on top", "surface", "5", "6", "", "Impact"), line("bottom_shell_layers", "Bottom shell layers", "Layers at the bottom", "surface", "3", "5", "", "Impact"), line("infill_wall_overlap", "Infill/wall overlap", "", "", "15", "25", "%", "Watertight"), line("staggered_inner_seams", "Staggered inner seams", "", "", "Off", "On", "", "Watertight", number = false),
            line("outer_wall_speed", "Outer wall speed", "Outer wall", "speed", "200", "100", "mm/s", "Impact", "200"), line("inner_wall_speed", "Inner wall speed", "Inner walls", "speed", "250", "165", "mm/s", "Impact"), line("nozzle_temperature", "Nozzle temperature", "Nozzle temperature", "heat", "220", "230", "°C", "Impact", of = "Generic PLA")),
        title = "Impact + Watertight, changed", name = "Impact, changed", count = "9 settings changed", notes = listOf("come" to "The underside gets a little rougher than with a closed layer.", "strength" to "PLA breaks without warning. PETG, ASA or TPU takes knocks much better.", "extras" to "Try it with water before you rely on it. Not for food or drink.", "lines" to "3 parts have values of their own and keep them."))
    val vase = profile.copy(strengths = profile.strengths.map { it.copy(on = false) }, off = "With the vase on there is one wall and no infill.", extras = profile.extras.map { if (it.id == "water") it.copy(off = "With the vase on there is one wall and no infill.") else it.copy(on = it.id == "quiet") }, title = "Vase + Quiet", name = "Vase")

    val bracket = Item("bracket", "Bearing bracket", "bracket", 92f, 112f, size = P3(107f, 56f, 66f), lo = P3(-45f, -28f, 0f), selected = true, grams = 38.4f, triangles = 84212, supports = true)
    val many = listOf(
        bracket.copy(x = 84f, y = 150f, ownSettings = 2, parts = listOf(Piece("b1", "Body", PieceKind.Solid), Piece("b2", "Bearing seat, 100 % infill", PieceKind.Modifier, 2, true), Piece("b3", "No supports in the bore", PieceKind.NoSupports), Piece("b4", "Part number", PieceKind.Text))),
        Item("impeller", "Compressor wheel", "impeller", 158f, 56f, 12f, P3(84f, 84f, 36f), grams = 41.7f, triangles = 214880),
        Item("spacer", "Hex spacer", "spacer", 34f, 40f, size = P3(24f, 21f, 16f), copies = 2, more = listOf(72f to 40f), grams = 3.1f, triangles = 1240),
        Item("clip", "Cable clip", "clip", 34f, 84f, size = P3(32f, 21f, 12f), grams = 2.2f, triangles = 3602),
    )

    fun kinds(c: Palette) = listOf(
        LineKind("outer", "Outer wall", c.pathOuter, 27.4f, 8.9f), LineKind("inner", "Inner walls", c.pathInner, 21.8f, 8.2f), LineKind("gap", "Gap fill", c.pathGap, 0.8f, 0.2f), LineKind("solid", "Solid infill", c.pathSolid, 17.2f, 7.6f), LineKind("top", "Upper surface", c.pathTop, 5.3f, 2.1f),
        LineKind("infill", "Infill", c.pathInfill, 19.6f, 7.7f), LineKind("bridge", "Bridges", c.pathBridge, 1.6f, 0.5f), LineKind("overhang", "Overhangs", c.pathOverhang, 1.1f, 0.3f), LineKind("support", "Supports", c.pathSupport, 8.4f, 2.2f), LineKind("supportface", "Under the part", c.pathSupportFace, 3.1f, 0.7f),
        LineKind("travel", "Moves", c.pathTravel, 5.2f, null, false), LineKind("seam", "Seams", c.pathSeam, 0.5f, null))
    fun sliced(c: Palette) = Sliced(112, 38.4f, 12.87f, 0.77f, 330, 0.2f, kinds(c))
    val code = listOf(";TYPE:Outer wall", ";WIDTH:0.42", "G1 F12000", "G1 X71.842 Y121.306 E.01873", "G1 X72.417 Y121.988 E.02641", "G1 X73.084 Y122.584 E.02649", "G1 X73.829 Y123.081 E.02650")

    /** every setting of the engine: made by src/demo/make_settings.py from its source and a system preset */
    val raw: List<RawSetting> by lazy {
        val text = Data::class.java.getResourceAsStream("/demo/settings.tsv")!!.bufferedReader().readText()
        val old = mapOf("sparse_infill_density" to ("25" to "15"), "outer_wall_speed" to ("120" to "200"), "seam_position" to ("Back" to "Aligned"))
        text.lines().filter { it.isNotEmpty() }.map { l ->
            val f = l.split('\t'); val o = old[f[3]]
            RawSetting(when (f[0]) { "print" -> Tab.Print; "filament" -> Tab.Material; else -> Tab.Printer }, f[1], f[2], f[3], f[4], o?.first ?: f[5], f[6], when (f[7]) { "number" -> RawKind.Number; "switch" -> RawKind.Switch; "choice" -> RawKind.Choice; else -> RawKind.Text }, f[8].split('|').filter { it.isNotEmpty() }, f[9], o?.second)
        }.distinctBy { it.tab.name + it.key }
    }
    private val base: Map<String, String> by lazy { raw.associate { it.key to (it.old ?: it.value) } + mapOf("curr_bed_type" to "Textured PEI Plate", "enable_support" to "1", "support_type" to "tree(auto)", "brim_type" to "auto_brim", "sparse_infill_pattern" to "gyroid", "enable_prime_tower" to "0", "filament_retraction_length" to "0.8", "top_surface_pattern" to "monotonicline", "ironing_type" to "no ironing", "fuzzy_skin" to "none", "print_sequence" to "by layer", "wall_generator" to "classic", "seam_position" to "aligned", "support_threshold_angle" to "30", "wall_loops" to "2") }
    fun groups(changed: Map<String, String> = emptyMap()) = middleGroups({ changed[it] ?: base[it] }, { base[it] })

    val changes = listOf(Change("Outer wall speed", "200", "120", "mm/s", "outer_wall_speed"), Change("Seam", "In one line", "At the back", "", "seam_position"))
    val changedKeys = mapOf("outer_wall_speed" to "120", "seam_position" to "back")

    fun checks(supported: Boolean) = listOf(CheckLine(true, "Fits the K1C", "220 × 220 × 250 mm"), CheckLine(true, "Stands firmly", "On a flat foot of 47 cm²"), CheckLine(supported, "One arm hangs in the air", if (supported) "Supports are added for it" else "It needs supports"))
    fun needle(layer: Int) = Needle(P3(70.5f, 115f, layer * 0.2f), "Infill", listOf("270" to "mm/s", "11.4" to "mm³/s", "220" to "°C"))

    val recents = listOf(Recent("Bearing bracket", "Today", "1 part, 38 g, K1C", "bracket"), Recent("Compressor wheel", "Yesterday", "1 part, 42 g, K2 Plus", "impeller"), Recent("Sensor housing", "27 Dec", "2 parts, 96 g, K1 Max", "housing"), Recent("Cable clips", "22 Dec", "12 parts, 26 g, K1C", "clip"))

    val sites = listOf(
        Site("printables", "Printables", "printables.com", "Many tested models, most with print notes", "https://www.printables.com/model"),
        Site("makerworld", "MakerWorld", "makerworld.com", "Ready-made print profiles, often for Bambu printers", "https://makerworld.com/models"),
        Site("thingiverse", "Thingiverse", "thingiverse.com", "The oldest and largest collection", "https://www.thingiverse.com"),
        Site("thangs", "Thangs", "thangs.com", "Search by shape, also finds technical parts", "https://thangs.com"),
        Site("creality", "Creality Cloud", "crealitycloud.com", "Models and profiles for Creality printers", "https://www.crealitycloud.com"),
    )
    val origin = Origin("Printables", "printables.com/model/bearing-bracket", "workshop_nine", "CC BY-NC 4.0", "You may print and change it. Name the author. Not for selling.")

    val plugins = listOf(
        Plugin("cost", "Cost sheet", "Bench Tools", "1.4", "Adds up material, power and machine time for each part", listOf(Reach.Project, Reach.Files, Reach.Page), true, "page"),
        Plugin("number", "Part numbers", "Own", "0.3", "Engraves the file name and today's date under every part", listOf(Reach.Project, Reach.ChangeProject), true, "script", own = true),
        Plugin("cool", "Even cooling", "R. Lindqvist", "2.0.1", "Keeps the time of all layers alike, so that walls get an even gloss", listOf(Reach.Lines), true, "lines"),
        Plugin("spool", "Spool stock", "Bench Tools", "3.2", "Books the used material with a Spoolman server in your network", listOf(Reach.Project, Reach.Network, Reach.Printer), false, "agent"),
        Plugin("tex", "Knurling", "K. Adeyemi", "1.1", "Puts knurls and grip patterns on round faces", listOf(Reach.ChangeProject, Reach.Files), false, "texture", problem = "Line 42: the radius of the face is missing."),
        Plugin("queue", "Night queue", "Own", "0.1", "Sends finished jobs to free printers after 20:00", listOf(Reach.Printer, Reach.Network), false, "agent", own = true),
    )

    private fun st(t: String?, n: String, x: String) = LessonStep(t, n, x)
    val lessons = listOf(
        Lesson("first", "Your first print", "From a file to a part on the plate, with every step explained once", 5, listOf(
            st("main", "Open a model", "Take a file of your own or the example."), st("printer", "Check the printer", "Size and heat follow from it. It has to be the one you really use."), st("material", "Check the material", "It has to be what hangs on the printer."),
            st("supports", "Turn on supports", "The arm starts 46 mm above the plate. Without supports its first lines fall."), st("main", "Slice", "The model is cut into layers. Then you see each line and the time."), st("layers", "Look inside", "Drag the scale down to layer 1. The first layer should cover the plate without gaps."), st("main", "Send it", "Watch the first layer on the printer. If it sticks, the rest usually does too.")), 3, "Print", Icons.Printer),
        Lesson("supports", "When a part needs supports", "See what hangs in the air, and turn the part so that less does", 3, List(5) { st(null, "", "") }, 5, "Print", Icons.Supports),
        Lesson("strong", "Make a part stronger", "Walls, infill and direction: what helps and what only costs time", 4, List(6) { st(null, "", "") }, 0, "Print", Icons.Wall),
        Lesson("plate", "When it does not stick", "First layer, plate and brim, in the order in which one checks them", 3, List(5) { st(null, "", "") }, 0, "Print", Icons.Brim),
        Lesson("shapes", "A part from simple shapes", "A plate, a boss, four screw holes", 3, listOf(
            st("tools", "Take a box", "Drag it onto the plane. Type 80 × 50 × 12."), st("tools", "Put a cylinder on it", "Drop it near the right side. A line shows when it sits in the middle."), st("height", "Set the height to 28 mm", "Drag the arrow, or tap the number and type 28."), st("tools", "Drill it", "Take the hole and tap the upper face."), st("main", "Print this", "The part goes onto the plate as it is.")), 0, "Design", Icons.Box),
        Lesson("sketch", "Sketch and pull", "Draw an outline, give it sizes, pull it up", 3, List(6) { st(null, "", "") }, 0, "Design", Icons.Sketch),
        Lesson("change", "Change a downloaded model", "Make a hole larger, cut a piece off, add a text", 3, List(5) { st(null, "", "") }, 0, "Design", Icons.Pencil),
        Lesson("setting", "Seams", "Where a layer starts, and how to hide it", 2, List(4) { st(null, "", "") }, 0, "Settings", Icons.Seam),
        Lesson("speed", "Faster without losing quality", "Which speeds one sees and which one does not", 3, List(5) { st(null, "", "") }, 0, "Settings", Icons.Gauge),
    )

    val overhang = NoticeInfo(Tone.Warn, "The arm hangs in the air", "It starts 46 mm above the plate with nothing under it. Its first lines would fall.", listOf(FixInfo("supports-on", "Turn on supports", icon = Icons.Supports), FixInfo("lay-flat", "Lay it down", icon = Icons.Layflat)))
    val tooTall = NoticeInfo(Tone.Bad, "Too tall for the K1C", "The part is 264 mm high, the printer reaches 250 mm. 14 mm stick out.", listOf(FixInfo("shrink", "Make it 94 % as large", true, Icons.Size), FixInfo("cut", "Cut it in two", icon = Icons.Cut), FixInfo("other-printer", "Print on the K2 Plus", icon = Icons.Printer)))

    private fun wave(n: Int, base: Float, amp: Float, rise: Int) = List(n) { i -> if (i < rise) 24f + (base - 24f) * (1 - kotlin.math.exp(-3.2f * i / rise)) else base + amp * kotlin.math.sin(i * 1.7f) * (0.6f + 0.4f * kotlin.math.cos(i * 0.6f)) }
    val running = Running(42, 65, 47, 139, 330, 220 to 220, 55 to 55, 38, 100, 100, 16.1f, 38.4f, wave(60, 220f, 1.6f, 1).map { it.coerceAtLeast(190f) }, wave(60, 55f, 0.6f, 14), "15:42")

    val design = DesignState("Mounting plate", listOf(
        HistoryItem("o", "Origin", Icons.View), HistoryItem("s1", "Sketch 1", Icons.Sketch), HistoryItem("e1", "Extrude 1", Icons.Pull, AnnotatedString("12 mm")), HistoryItem("h1", "Hole 1", Icons.Hole, AnnotatedString("4× Ø 5.5")), HistoryItem("s2", "Sketch 2", Icons.Sketch, AnnotatedString("open")), HistoryItem("e2", "Extrude 2", Icons.Pull, AnnotatedString("16 mm")), HistoryItem("f1", "Fillet 1", Icons.Round, AnnotatedString("R 2"))),
        "s2", "dimension", sketch = true, free = 1, marker = 5, shape = "plate-solid")

    fun base(c: Palette = SCHEMES[0].dark) = UiState(
        project = "Bearing bracket", items = listOf(bracket), printer = printers[0], printers = printers, material = materials[0], materials = materials, qualities = qualities, quality = "standard", profile = profile,
        supportsAuto = true, supportsNote = "Here: under the arm", groups = groups(), group = "layers", raw = raw, rawPage = "Quality", canUndo = true, layer = 330, lessons = lessons, recents = recents, sites = sites, plugins = plugins, plugin = "cool", plates = 2, code = code, calibrations = bench.screens.CALIBRATIONS, has = Has.entries.toSet() - Has.Classic - Has.Station, checks = checks(true), moves = 1486, ramp = Ramp("30", "500", "mm/s"),
        options = mapOf("level" to true, "have:pla" to true, "have:petg" to true, "have:tpu" to true), design = null)

    /** what the design tool says about a boss on a plate (cadkit, example `state`) */
    private fun p(x: Double, y: Double, z: Double) = bench.scene.P3(x.toFloat(), y.toFloat(), z.toFloat())
    val cad = CadState(
        "Mounting plate", false, "shape", "Cylinder", null, "adds",
        listOf(CadValue("diameter", "Diameter", "30", "mm"), CadValue("height", "Height", "16", "mm", "Wall * 4"), CadValue("left", "From the left edge", "54", "mm"), CadValue("front", "From the front edge", "25", "mm"), CadValue("lift", "Above the face", "0", "mm")),
        listOf(CadHandle("height", p(14.0, 0.0, 28.0), p(0.0, 0.0, 1.0)), CadHandle("diameter", p(29.0, 0.0, 20.0), p(1.0, 0.0, 0.0))),
        listOf(CadMark("diameter", "Diameter", "30", "Ø", p(-1.0, -20.4, 12.0), p(29.0, -20.4, 12.0), p(-1.0, 0.0, 12.0), p(29.0, 0.0, 12.0)), CadMark("height", "Height", "16", "", p(-6.4, 0.0, 12.0), p(-6.4, 0.0, 28.0), p(-1.0, 0.0, 12.0), p(-1.0, 0.0, 28.0)),
            CadMark("left", "From the left edge", "54", "", p(-40.0, 0.0, 12.0), p(14.0, 0.0, 12.0), p(-40.0, 0.0, 12.0), p(14.0, 0.0, 12.0)), CadMark("front", "From the front edge", "25", "", p(14.0, -25.0, 12.0), p(14.0, 0.0, 12.0), p(14.0, -25.0, 12.0), p(14.0, 0.0, 12.0))),
        emptyList(), listOf("copy", "part", "remove"), p(14.0, 0.0, 28.0), size = p(80.0, 50.0, 28.0), volume = 59300.0, parts = 1, canUndo = true,
        steps = listOf(CadStep(1, "Box", null, false), CadStep(2, "Cylinder", null, false)),
    )
    /** a plate with a hole, half drawn: what the tool says of it (cadkit, `ShownPen`) */
    private fun turn(x: Double, y: Double, r: Double) = (0..90).map { k -> val t = k * Math.PI / 45; p(x + r * kotlin.math.cos(t), y + r * kotlin.math.sin(t), 0.0) }
    private val edge = listOf(p(-30.0, -20.0, 0.0), p(30.0, -20.0, 0.0), p(30.0, 20.0, 0.0), p(-30.0, 20.0, 0.0))
    val drawing = CadState(
        "Mounting plate", false, "none", canUndo = true, hint = "Draw from the middle outwards.",
        values = listOf(CadValue("r11", "Width", "60", "mm"), CadValue("r12", "Height", "40", "mm"), CadValue("c14", "Diameter", "12", "mm")),
        marks = listOf(CadMark("r11", "Width", "60", "", p(-30.0, -28.0, 0.0), p(30.0, -28.0, 0.0), edge[0], edge[1]), CadMark("r12", "Height", "40", "", p(38.0, -20.0, 0.0), p(38.0, 20.0, 0.0), edge[1], edge[2]),
            CadMark("c14", "Diameter", "12", "Ø", p(-19.2, -4.2, 0.0), p(-10.8, 4.2, 0.0), p(-19.2, -4.2, 0.0), p(-10.8, 4.2, 0.0))),
        steps = listOf(CadStep(1, "Drawing", null, false)),
        pen = bench.model.CadPen("circle", edge.indices.map { bench.model.CadCurve(listOf(edge[it], edge[(it + 1) % 4])) } + bench.model.CadCurve(turn(-15.0, 0.0, 6.0), true), edge + p(-15.0, 0.0, 0.0),
            listOf(bench.model.CadArea(listOf(edge, turn(-15.0, 0.0, 6.0)), true), bench.model.CadArea(listOf(turn(-15.0, 0.0, 6.0)), false)), p(0.0, 0.0, 1.0), 2, canRaise = true, canTurn = true, picked = true))
    val rules = drawing.copy(hint = "Drag points and lines. Touch a line for its size, or choose an area.", values = drawing.values.take(2), marks = drawing.marks.take(2),
        pen = drawing.pen!!.copy(tool = "move", many = true, free = 3, offers = listOf("parallel" to "Parallel", "square" to "At a right angle", "equal" to "Equally long", "angle" to "Angle", "apart" to "Distance", "mirror" to "Mirror at the last line"),
            rules = listOf("9" to "Level", "10" to "Upright"), curves = drawing.pen!!.curves.mapIndexed { i, x -> x.copy(picked = i < 2, settled = i in 2..3) }))
    val flat = CadState("Gasket", false, "none", canUndo = true, hint = "Touch the drawing to go on with it.", drawing = true, steps = listOf(CadStep(1, "Drawing", null, false)),
        loose = (edge.indices.map { listOf(edge[it], edge[(it + 1) % 4]) } + listOf(turn(-15.0, 0.0, 6.0), turn(12.0, 0.0, 11.0))).map { bench.model.CadCurve(it) } + bench.model.CadCurve(listOf(p(-34.0, 0.0, 0.0), p(34.0, 0.0, 0.0)), help = true))
    /** a plate with a hole on paper: front, left side and from above */
    val onPaper = run {
        fun box(x: Float, y: Float, w: Float, h: Float) = bench.model.PaperLine("outline", 0.4f, emptyList(), floatArrayOf(x, y, x + w, y, x + w, y + h, x, y + h, x, y))
        fun thin(vararg at: Float) = bench.model.PaperLine("sizes", 0.15f, emptyList(), at)
        fun word(x: Float, y: Float, h: Float, t: String, turn: Float = 0f, hold: Int = 1, small: Boolean = false) = bench.model.PaperWord(x, y, h, t, turn, hold, small)
        val hole = FloatArray(98) { i -> val w = i / 2 * Math.PI / 24; (if (i % 2 == 0) 90 + 8 * kotlin.math.cos(w) else 85 + 8 * kotlin.math.sin(w)).toFloat() }
        CadState("Mounting plate", false, "none", canUndo = true, parts = 1, size = p(60.0, 40.0, 10.0), volume = 23500.0,
            leaf = bench.model.CadLeaf(1, "a4", false, "auto", "1:1", listOf("2:1", "1:1", "1:2"), listOf("front", "side", "top", "slanted"), hidden = true, holes = true, cut = false, material = "PLA",
                sizes = listOf(bench.model.CadLeafSize(1, "Ø16"), bench.model.CadLeafSize(2, "30", picked = true)), offers = listOf("across" to "Distance across 30")),
            paper = bench.model.CadPaper(297f, 210f, listOf(box(60f, 140f, 60f, 10f), box(160f, 140f, 40f, 10f), box(60f, 65f, 60f, 40f), bench.model.PaperLine("outline", 0.4f, emptyList(), hole), bench.model.PaperLine("hidden", 0.2f, listOf(2f, 1f), floatArrayOf(82f, 140f, 82f, 150f)),
                bench.model.PaperLine("hidden", 0.2f, listOf(2f, 1f), floatArrayOf(98f, 140f, 98f, 150f)), thin(60f, 139f, 60f, 130f), thin(120f, 139f, 120f, 130f), thin(60f, 132f, 120f, 132f), bench.model.PaperLine("frame", 0.4f, emptyList(), floatArrayOf(10f, 10f, 287f, 10f, 287f, 200f, 10f, 200f, 10f, 10f)),
                bench.model.PaperLine("frame", 0.4f, emptyList(), floatArrayOf(162f, 10f, 162f, 36f, 287f, 36f))),
                listOf(floatArrayOf(60f, 132f, 62.6f, 132.45f, 62.6f, 131.55f), floatArrayOf(120f, 132f, 117.4f, 132.45f, 117.4f, 131.55f)),
                listOf(word(90f, 133f, 2.8f, "60"), word(163.2f, 33.6f, 1.5f, "Part", hold = 0, small = true), word(163.2f, 28.9f, 4f, "Mounting plate", hold = 0), word(75f, 58f, 2.8f, "30")), picked = listOf(hole), size = androidx.compose.ui.geometry.Offset(75f, 59.4f)))
    }
    val cadOpened = cad.copy(title = "Bearing bracket", selected = "feature", name = "Hole", how = null, values = listOf(CadValue("diameter", "Diameter", "5", "mm")), marks = emptyList(), actions = listOf("part", "remove"), source = CadSource("Bearing bracket", "https://www.printables.com/model/123456-bearing-bracket", "CC BY 4.0", original = true),
        report = listOf("Holes in the surface closed: 2", "Flat and round faces were found. They can be pulled and resized."), largestDistance = 0.004,
        steps = listOf(CadStep(1, "Opened model", null, false), CadStep(2, "Hole", "It doesn't touch the part, so nothing is cut.", false), CadStep(3, "Pulled face", "This face can't be moved that far.", true)))
}
