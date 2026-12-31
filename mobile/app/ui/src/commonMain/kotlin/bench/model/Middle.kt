package bench.model

import bench.parts.Draw

/**
 * Intermediate: the settings people really change, in plain words. Each stands for one setting of the engine (its key comes
 * first; more keys follow it to the same value). Names, notes and limits are here; the values come from the engine.
 */
class Def(
    val keys: List<String>, val name: String, val note: String, val draw: Draw, val kind: Setting.Kind = Setting.Kind.Number, val unit: String = "", val decimals: Int = 0,
    val from: Float = 0f, val to: Float = 1f, val step: Float = 1f, val label: Int = 1,
    /** what the person reads, and the engine's word for it */
    val options: List<Pair<String, String>> = emptyList(),
    /** print, filament or project: where the engine keeps it */
    val home: String = "print",
)

class DefGroup(val id: String, val name: String, val icon: androidx.compose.ui.graphics.vector.ImageVector, val defs: List<Def>)

internal fun num(key: String, name: String, note: String, draw: Draw, unit: String, from: Number, to: Number, step: Number, label: Int, decimals: Int = 0, home: String = "print", vararg more: String) =
    Def(listOf(key) + more, name, note, draw, Setting.Kind.Number, unit, decimals, from.toFloat(), to.toFloat(), step.toFloat(), label, home = home)
internal fun switch(key: String, name: String, note: String, draw: Draw, home: String = "print") = Def(listOf(key), name, note, draw, Setting.Kind.Switch, home = home)
internal fun choice(key: String, name: String, note: String, draw: Draw, vararg options: Pair<String, String>, home: String = "print") = Def(listOf(key), name, note, draw, Setting.Kind.Choice, options = options.toList(), home = home)

// the table itself: MiddleTable.kt, made from lookkit/src/middle.rs

/** The groups with the values of now and of the preset. [now] and [preset] give the engine's text for a key. */
fun middleGroups(now: (String) -> String?, preset: (String) -> String?): List<SettingGroup> = MIDDLE.map { g ->
    SettingGroup(g.id, g.name, g.icon, g.defs.map { d ->
        fun read(t: String?): Float = when (d.kind) {
            Setting.Kind.Choice -> d.options.indexOfFirst { it.second.equals(t, true) || it.first.equals(t, true) }.coerceAtLeast(0).toFloat()
            Setting.Kind.Switch -> if (t == "1" || t == "true") 1f else 0f
            Setting.Kind.Number -> t?.trimEnd('%')?.toFloatOrNull() ?: d.from
        }
        // a value of the engine that has no words of ours is shown as the engine calls it, never as something else
        val odd = now(d.keys[0]).takeIf { t -> d.kind == Setting.Kind.Choice && t != null && d.options.none { it.second.equals(t, true) || it.first.equals(t, true) } }
        val options = d.options.map { it.first } + listOfNotNull(odd)
        val on = d.draw == Draw.Brim && d.kind == Setting.Kind.Number
        Setting(d.keys, d.name, d.note, d.draw, d.kind, if (odd != null) options.lastIndex.toFloat() else read(now(d.keys[0])), read(preset(d.keys[0])), d.unit, d.decimals, d.from, d.to, d.step, d.label, options,
            enabled = d.keys[0] == "enable_support" || !(g.id == "supports" && now("enable_support") == "0") && !(d.keys[0] == "support_thin_tips" && now("support_type")?.startsWith("tree") != true),
            second = when { on -> 1f; d.draw == Draw.InfillAmount -> g.defs[1].options.indexOfFirst { it.second.equals(now("sparse_infill_pattern"), true) || it.first.equals(now("sparse_infill_pattern"), true) }.coerceAtLeast(0).toFloat(); else -> 0f }, home = d.home)
    })
}
