package bench.demo

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import bench.scene.SceneSpec
import bench.theme.Palette

private val ROLES = listOf("sceneGround", "scenePlate", "sceneGrid", "sceneGridBold", "sceneRim", "sceneNumber", "sceneModel", "sceneSelect", "sceneBlocked", "axisX", "axisY", "axisZ", "ink", "pathOuter", "pathInner", "pathSolid", "pathTop", "pathInfill", "pathOverhang", "pathSupport", "pathSupportFace", "ramp0", "ramp1", "ramp2", "ramp3", "ramp4", "ramp5")

private fun hex(c: Color) = "\"#" + (c.toArgb() and 0xFFFFFF).toString(16).padStart(6, '0') + "\""

/** The order for one picture, as lookkit's scene::Spec reads it. */
fun sceneJson(s: SceneSpec, c: Palette, dark: Boolean, width: Int, height: Int, density: Float): String = buildString {
    fun f(v: Float) = if (v >= 1e8f) "1000000000.0" else v.toString()
    append("{\"width\":$width,\"height\":$height,\"density\":${f(density)},\"free\":[${f(s.free.left)},${f(s.free.top)},${f(s.free.right)},${f(s.free.bottom)}],")
    append("\"target\":[${f(s.eye.target.x)},${f(s.eye.target.y)},${f(s.eye.target.z)}],\"dist\":${f(s.eye.dist)},\"azimuth\":${f(s.eye.azimuth)},\"elevation\":${f(s.eye.elevation)},\"fov\":${f(s.eye.fov)},")
    append("\"plate\":[${f(s.plate.first)},${f(s.plate.second)}],\"numbers\":${s.numbers},\"look\":\"${s.look.name.lowercase()}\",\"cut\":${f(s.cut)},\"layer\":${f(s.layer)},\"shade\":\"${s.shade.name.lowercase()}\",\"dark\":$dark,")
    append("\"blocked\":[${s.blocked.joinToString(",") { "[${f(it.left)},${f(it.top)},${f(it.right)},${f(it.bottom)}]" }}],")
    append("\"parts\":[${s.parts.joinToString(",") { p -> "{\"shape\":\"${p.shape}\",\"x\":${f(p.x)},\"y\":${f(p.y)},\"z\":${f(p.z)},\"turn\":${f(p.turn)}," + (if (p.color != null) "\"color\":${hex(p.color)}," else "") + "\"selected\":${p.selected},\"blocked\":${p.blocked},\"supports\":${p.supports},\"ghost\":${p.ghost}}" }}],")
    append("\"colors\":{${ROLES.joinToString(",") { "\"$it\":${hex(c.role(it))}" }}}}")
}
