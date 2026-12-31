package bench.demo

import androidx.compose.ui.graphics.Color
import bench.model.Compare
import bench.model.CompareRow
import bench.model.PrintMachine
import bench.model.PrintOpen
import bench.model.PrintReminder
import bench.model.PrintRow
import bench.model.PrintSum
import bench.model.PrintUsed
import bench.model.Prints
import bench.model.PrintsPart
import bench.model.ShelfField
import bench.model.ShelfFilter

/** Answers of lookkit/src/stock.rs about prints, written down for the pictures. */
object DemoPrints {
    private val black = Color(0xFF141414); private val white = Color(0xFFF4F4F2); private val red = Color(0xFFC8323C)
    private fun row(n: Int, title: String, day: String, about: String, grams: String, cost: String?, word: String, tone: String, colors: List<Color>, pieces: String = "", reason: String? = null) =
        PrintRow("p$n", title, day, about, grams, cost, mapOf("good" to "good", "bad" to "failed", "warn" to "stopped", "info" to "printing", "ask" to "unknown").getValue(tone), word, tone, pieces, reason, colors, true)
    private val rows = listOf(
        row(9, "Bearing bracket", "today", "9:40 PM, Creality K1C, 1 h 22 min", "44.1 g", "\$0.79", "Printing", "info", listOf(black)), row(8, "Cable clips, a dozen", "today", "6:05 PM, Creality K1C, 48 min", "21.3 g", "\$0.38", "How did it go?", "ask", listOf(black)),
        row(7, "Vase with a very long name that does not fit into one line of a phone", "yesterday", "8:12 PM, Bambu Lab A1, 3 h 5 min", "68 g", "\$1.36", "Failed", "bad", listOf(white, red), reason = "Came off the plate"), row(6, "Benchy", "yesterday", "5:30 PM, Creality K1C, 31 min", "11.3 g", "\$0.20", "Good", "good", listOf(red), pieces = "7 of 8 parts"),
        row(5, "Drawer front", "December 27", "9:48 AM, Creality K1C, 5 h 40 min", "182 g", "\$3.28", "Good", "good", listOf(white)), row(4, "Phone stand", "December 27", "8:15 AM, Creality K1C, 1 h 50 min", "39.5 g", null, "Stopped", "warn", listOf(black)),
    )
    private val filters = listOf(ShelfFilter("all", "All", 6), ShelfFilter("ask", "Not rated", 1), ShelfFilter("good", "Good", 2), ShelfFilter("failed", "Failed", 2))
    val list = Prints(rows, 6, filters, undo = null, due = listOf(Triple("r1", "Creality K1C: Clean the nozzle", "207 h since last time, due every 200 h")))
    private val reasons = listOf("loose" to "Came off the plate", "clog" to "Nothing came out", "strings" to "Stringing or blobs", "layers" to "Layers shifted or split", "supports" to "Trouble with supports", "empty" to "Filament ran out", "power" to "Power or printer fault", "other" to "Something else")
    val open = list.copy(due = emptyList(), undo = "how the print went", open = PrintOpen(rows[2], listOf(listOf("Printed", "yesterday, 8:12 PM"), listOf("Printer", "Bambu Lab A1, 0.4 mm nozzle"), listOf("Time", "3 h 5 min"), listOf("Filament", "68 g"), listOf("Cost then", "\$1.36"), listOf("How", "Sent to the printer")),
        listOf(PrintUsed(1, "Inland PLA+", white, "41 g", "10.3 g taken from spool 11", "s11"), PrintUsed(2, "Bambu PLA Basic", red, "27 g", "6.8 g taken from spool 9", "s9")), 25, "loose", reasons, ShelfField("note", "Note", "Plate was not clean", kind = "text"), true))
    val sums = Prints(part = PrintsPart.Sums, total = 6, filters = filters, sums = listOf(PrintSum("month:2026-12", "December 2026", "38 prints, 3 failed", "96 h", "2.41 kg", "\$44.10"), PrintSum("month:2026-11", "November 2026", "21 prints", "52.4 h", "1.18 kg", "\$22.75"), PrintSum("month:2026-10", "October 2026", "9 prints, 2 failed", "18.9 h", "402 g", "\$7.90")))
    val printers = Prints(part = PrintsPart.Printers, total = 6, filters = filters, ideas = listOf("Clean the nozzle" to 200, "Clean and grease the rods or rails" to 500, "Check the belts" to 500, "Change the nozzle" to 1000), machines = listOf(
        PrintMachine("Creality K1C", "612 h", listOf("0.4" to "0.4 mm nozzle: 341 h since October 4"), listOf(PrintReminder("r1", "Clean the nozzle", ShelfField("r1:hours", "Every", "200", "h"), true, "7 h overdue", 100), PrintReminder("r2", "Clean and grease the rods or rails", ShelfField("r2:hours", "Every", "500", "h"), false, "Due in 158 h", 68))),
        PrintMachine("Bambu Lab A1", "88 h", listOf("0.4" to "0.4 mm nozzle: 88 h"), emptyList())))

    private val fine = CompareRow("quality:fine", "Fine", "0.12 mm", false, "done", 100, "", "2 h 1 min", "+50 min", "45.2 g", "+1.1 g", "\$0.86", "+\$0.04")
    private val now = CompareRow("quality:standard", "Standard", "0.20 mm", true, "done", 100, "", "1 h 11 min", "", "44.1 g", "", "\$0.82", "", Triple(false, false, false))
    private val fast = CompareRow("quality:fast", "Fast", "0.28 mm", false, "done", 100, "", "52 min", "\u221219 min", "43.4 g", "\u22120.7 g", "\$0.80", "\u2212\$0.02", Triple(true, true, true))
    val compared = Compare("quality", listOf(fine, now, fast), "Your project stays unchanged until you choose one.")
    val comparing = Compare("own", listOf(now.copy(id = "now", name = "Current settings", about = "0.20mm Standard"), CompareRow("p1", "0.20mm Strong", "0.20 mm", false, "slicing", 42, ""), CompareRow("p2", "My preset for large vases with a long name", "0.32 mm", false, "error", 0, "The layer height is more than the nozzle allows."), CompareRow("p3", "0.16mm Optimal", "0.16 mm", false, "waiting", 0, "")), "2 of 4 are done. Your project stays unchanged until you choose one.", true, listOf("p1" to "0.20mm Strong", "p2" to "My preset for large vases with a long name", "p3" to "0.16mm Optimal", "p4" to "0.24mm Draft", "p5" to "0.28mm Extra draft"), listOf("p1", "p2", "p3"))
}
