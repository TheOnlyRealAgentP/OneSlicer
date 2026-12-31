package bench.demo

import androidx.compose.ui.graphics.Color
import bench.model.Cost
import bench.model.CostField
import bench.model.CostItem
import bench.model.CostObject
import bench.model.CostShare
import bench.model.CostWaste

/** Answers of lookkit/src/cost.rs, written down for the pictures. */
object DemoCost {
    private fun spool(n: Int, name: String, color: Color, grams: String, amount: String, how: String, from: String = "own", source: String = "your price") = CostItem(
        "filament:$n", name, "pathInner", color, amount, "$grams $how", from, source, listOf(listOf("Model", "21.0 g", "\$0.38"), listOf("Purged at color changes", "9.4 g", "\$0.17")),
        listOf(CostField("spool:$n:price", "What did you pay for the spool?", if (from == "own") "17.99" else "", "\$"), CostField("spool:$n:grams", "Filament on the spool", "1000", "g")), "", true, Triple("all:$n", "For all Inland PLA", true), if (from == "own") "" else "Enter what you paid")
    private val off = listOf(
        CostItem("failed", "Failed prints", "pathBridge", null, null, "A share for prints that go wrong", "off", "", easy = false), CostItem("time", "Your time", "pathOuter", null, null, "Preparing, taking off, cleaning up", "off", "", easy = false),
        CostItem("other", "Other things", "pathBrim", null, null, "Glue, screws, packing", "off", "", easy = false))
    private val power = CostItem("power", "Electricity", "pathSolid", null, "\$0.09", "0.492 kWh at 105 watts for 4 h 36 min, \$0.18 per kWh", "estimate", "estimate")
    private val money = listOf("USD" to "US dollar, USD", "EUR" to "Euro, EUR")
    val four = Cost(
        "\$2.21", "\$2.21", "USD", "Plate 1, Creality K2 Plus, 4 h 36 min, 98.6 g", each = null, time = "4 h 36 min", bar = listOf(CostShare("Filament", 81f, "81 %", "pathInner"), CostShare("Electricity", 4f, "4 %", "pathSolid"), CostShare("Wear", 15f, "15 %", "pathInfill")),
        items = listOf(spool(0, "Inland, PLA+", Color.White, "38.2 g", "\$0.69", "from a spool of 1 kg for \$17.99"), spool(1, "Inland, PLA+ (2)", Color.Black, "30.4 g", "\$0.55", "from a spool of 1 kg for \$17.99"),
            spool(2, "Bambu PLA Basic", Color(0xFFD32941), "18.0 g", "\$0.36", "at \$20.00 for 1 kg", "preset", "typical price"), spool(3, "Generic PETG with a very long name of its own for this one printer", Color(0xFF00AE42), "12.0 g", "\$0.24", "at \$20.00 for 1 kg", "preset", "typical price"),
            power, CostItem("wear", "Wear of the printer", "pathInfill", null, "\$0.32", "\$0.07 an hour for 4 h 36 min", "own", "your values")) + off,
        objects = listOf(CostObject("Bearing bracket", 1, "44.1 g", "\$1.05"), CostObject("clip", 4, "48.6 g", "\$1.16", "\$0.29 each")), objectsNote = "The total, shared by the weight of each part with its supports. With several filaments that is only about right.",
        waste = listOf(CostWaste("colors", "Color changes take 31 % of the filament, 30.5 g or \$0.57. Less can be purged at each change, and fewer changes help most.", "Change what is purged")), sell = "\$3.32", profit = CostField("profit", "On top of the total", "50", "%"), currencies = money)
    val one = Cost("from \$0.23", "\$0.23", "EUR", "Plate 1, K1C, 48 min, 11.3 g", "Without electricity: no price yet.", bar = listOf(CostShare("Filament", 100f, "100 %", "pathInner")),
        items = listOf(spool(0, "Generic PLA", Color(0xFFB9BDC4), "11.3 g", "\$0.23", "at \$20.00 for 1 kg", "preset", "typical price"), power.copy(amount = null, how = "0.071 kWh at 80 watts for 48 min", from = "missing", source = "no price yet", button = "Enter your price"), CostItem("wear", "Wear of the printer", "pathInfill", null, null, "Its price over the hours it lasts, and parts", "off", "", easy = false)) + off,
        profit = CostField("profit", "On top of the total", "", "%"), currencies = money, more = "Wear of the printer, failed prints, your time, other things")
}
