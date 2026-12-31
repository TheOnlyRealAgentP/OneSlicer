package bench.demo

import androidx.compose.ui.graphics.Color
import bench.model.ShelfField
import bench.model.ShelfFilter
import bench.model.SpoolOpen
import bench.model.SpoolRow
import bench.model.SpoolSlot
import bench.model.Spools

/** Answers of lookkit/src/stock.rs, written down for the pictures. */
object DemoShelf {
    private fun row(n: Int, title: String, about: String, color: Long, left: String, share: Int, low: Boolean = false, place: String? = null, note: String = "") = SpoolRow("s$n", n, title, about, Color(0xFF000000 or color), left, "of 1 kg", share, low, false, place, note)
    private val rows = listOf(
        row(12, "Inland PLA+", "Black", 0x141414, "640 g", 64, place = "K1C, filament 1"), row(11, "Inland PLA+", "White", 0xF4F4F2, "1 kg", 100), row(10, "Inland PLA+", "White", 0xF4F4F2, "1 kg", 100), row(9, "Bambu PLA Basic", "Red", 0xC8323C, "87 g", 9, low = true, note = "Brittle, dry it first"),
        row(8, "Polymaker PolyTerra", "Charcoal, PLA", 0x3A3A3C, "412 g", 41), row(7, "Prusament PETG", "Orange", 0xE8702A, "733 g", 73, note = "Box 2"), row(6, "Overture TPU", "Blue", 0x2A64B8, "590 g", 59), row(5, "Generic ASA with a very long name of its own", "Light gray", 0xB9BDC4, "980 g", 98, note = "For outside"), row(4, "eSUN PLA-Silk", "Gold", 0xC9A23C, "155 g", 16, low = true),
    )
    private val filters = listOf(ShelfFilter("all", "All", 9), ShelfFilter("low", "Running low", 2), ShelfFilter("PLA", "PLA", 6), ShelfFilter("PETG", "PETG", 1), ShelfFilter("TPU", "TPU", 1), ShelfFilter("ASA", "ASA", 1), ShelfFilter("gone", "Used up", 3))
    private val slots = listOf(SpoolSlot(1, "Inland PLA+", Color(0xFF141414), "s12"), SpoolSlot(2, "Bambu PLA Basic", Color(0xFFC8323C)))
    val list = Spools(rows, 9, filters, "9 spools, 5.6 kg, worth about \$121.40", chosen = slots, printer = "Creality K1C")
    private fun f(what: String, label: String, value: String, unit: String = "", kind: String = "text", hint: String = "") = ShelfField("s12:$what", label, value, unit, kind, hint)
    val open = list.copy(undo = "the change of spool 12", open = SpoolOpen(rows[0], "2 more of the same, 2.64 kg together", f("weigh", "Weigh it with the filament on", "", "g", "number", "212 g is subtracted for the empty spool"), price = f("price", "What you paid", "17.99", "\$", "number", "Counts in \"What it costs\" while it hangs in the printer"), fields = listOf(
        "Weight" to listOf(f("left", "Filament left", "640", "g", "number"), f("full", "Weight when new", "1000", "g", "number"), f("empty", "Empty spool weight", "212", "g", "number")),
        "Filament" to listOf(f("brand", "Brand", "Inland"), f("name", "Name", "PLA+"), f("kind", "Material", "PLA"), f("color", "Color", "#141414", kind = "color"), f("color_name", "Name of the color", "", hint = "Black")),
        "Days and note" to listOf(f("opened", "Opened", "2026-12-04", kind = "day", hint = "December 4"), f("dried", "Dried", "", kind = "day"), f("note", "Note", "")),
    ), prints = listOf(listOf("Bearing bracket", "yesterday", "44 g"), listOf("Cable clips", "December 27", "61 g"))))
    val empty = Spools(none = "Nothing here yet. Add the filament you have at home. Before a print you then see whether a spool still has enough.", chosen = slots.take(1), printer = "Creality K1C")
    val adding = list.copy(form = bench.model.SpoolForm(2, "Bambu PLA Basic", "#C8323C", ShelfField("price", "What you paid", "19.99", "\$", hint = "As for spool 9"), ShelfField("full", "Filament on it", "1000", "g"), listOf("1000" to "1 kg", "750" to "750 g", "500" to "500 g", "250" to "250 g"), true))
    /** the empty spool was never weighed, and it belongs to Spoolman */
    val unknown = open.copy(open = open.open!!.let { o -> o.copy(row = o.row.copy(low = true), weigh = o.weigh.copy(hint = "Empty spool weight not known yet"), usual = "What is the empty spool made of? Weighing one is more accurate." to listOf("170" to "Cardboard, about 170 g", "230" to "Plastic, about 230 g", "0" to "A refill without a spool"), from = "From Spoolman, number 7, Shelf 2") })
    val limits = list.copy(limits = listOf(ShelfField(":low", "Every material", "150", "g", hint = "All spools of the same filament and color together"), ShelfField("PLA:low", "PLA", "", "g", hint = "As every material"), ShelfField("PETG:low", "PETG", "", "g", hint = "As every material"), ShelfField("TPU:low", "TPU", "80", "g")))
    val pick = bench.model.Ask.PickSpool(1, "Inland PLA+", "s12", rows.mapIndexed { i, r -> bench.model.SpoolChoice(r, i !in 5..7, r.share > 20) })
}
