// Made by lookkit (cargo run --bin tokens -- kotlin FILE). Do not change by hand: change the rules in lookkit/src/scheme.rs.
package bench.theme

import androidx.compose.ui.graphics.Color

/** Every color by what it is for. One set of roles for all schemes, the rules for contrast are tested in lookkit. */
@androidx.compose.runtime.Immutable
class Palette(private val c: IntArray) {
    init { require(c.size == ROLES.size) { "${c.size} colors for ${ROLES.size} roles" } }

    /** behind everything, and around the plate */
    val ground get() = Color(c[0])
    /** the strip at the top and the path at the bottom */
    val frame get() = Color(c[1])
    /** panels, sheets and the tool column */
    val panel get() = Color(c[2])
    /** what stands out of a panel: a card, an open menu */
    val raised get() = Color(c[3])
    /** a surface under the pointer */
    val hover get() = Color(c[4])
    /** a surface being pressed */
    val press get() = Color(c[5])
    /** a well a value sits in: number fields, scales, code */
    val field get() = Color(c[6])
    /** hairlines between areas */
    val line get() = Color(c[7])
    /** the outline of a control */
    val edge get() = Color(c[8])
    /** main text */
    val ink get() = Color(c[9])
    /** text that explains */
    val ink2 get() = Color(c[10])
    /** quiet text: units, notes */
    val ink3 get() = Color(c[11])
    /** text of what cannot be used now */
    val inkOff get() = Color(c[12])
    /** the fill of the one main action */
    val main get() = Color(c[13])
    /** main action under the pointer */
    val mainHover get() = Color(c[14])
    /** main action being pressed */
    val mainPress get() = Color(c[15])
    /** text and marks on the main color */
    val onMain get() = Color(c[16])
    /** thin marks of the main color: the selection, the needle, an active outline */
    val signal get() = Color(c[17])
    /** text in the main color */
    val signalInk get() = Color(c[18])
    /** the ground of what is selected */
    val mainSoft get() = Color(c[19])
    /** all is well: text and icon */
    val good get() = Color(c[20])
    /** ground of a good notice */
    val goodSoft get() = Color(c[21])
    /** look at this: text and icon */
    val warn get() = Color(c[22])
    /** ground of a warning */
    val warnSoft get() = Color(c[23])
    /** this stops the print: text and icon */
    val bad get() = Color(c[24])
    /** ground of an error */
    val badSoft get() = Color(c[25])
    /** busy or good to know: text and icon */
    val info get() = Color(c[26])
    /** ground of an information */
    val infoSoft get() = Color(c[27])
    /** the fill of a button that destroys something */
    val badFill get() = Color(c[28])
    /** text on it */
    val onBad get() = Color(c[29])
    /** tooltips, turned around against the rest */
    val tip get() = Color(c[30])
    /** text in tooltips */
    val onTip get() = Color(c[31])
    /** 3D view: the space around the plate */
    val sceneGround get() = Color(c[32])
    /** 3D view: what that turns into toward the top; the same where the background is plain */
    val sceneSky get() = Color(c[33])
    /** 3D view: the plate */
    val scenePlate get() = Color(c[34])
    /** 3D view: grid lines, every 10 mm */
    val sceneGrid get() = Color(c[35])
    /** 3D view: grid lines, every 50 mm */
    val sceneGridBold get() = Color(c[36])
    /** 3D view: the border of the plate */
    val sceneRim get() = Color(c[37])
    /** 3D view: the millimeters along the edges */
    val sceneNumber get() = Color(c[38])
    /** 3D view: a model that has no material color of its own */
    val sceneModel get() = Color(c[39])
    /** 3D view: the line around the selected model */
    val sceneSelect get() = Color(c[40])
    /** 3D view: where nothing may be printed, and what sticks out of the printer */
    val sceneBlocked get() = Color(c[41])
    /** 3D view: size lines and guides */
    val sceneSize get() = Color(c[42])
    /** 3D view: handles to pull */
    val sceneHandle get() = Color(c[43])
    /** 3D view: the X axis */
    val axisX get() = Color(c[44])
    /** 3D view: the Y axis */
    val axisY get() = Color(c[45])
    /** 3D view: the Z axis */
    val axisZ get() = Color(c[46])
    /** 3D view: a part that only changes settings */
    val sceneModifier get() = Color(c[47])
    /** 3D view: a part that takes material away */
    val sceneNegative get() = Color(c[48])
    /** 3D view: places painted or marked for supports */
    val sceneSupportMark get() = Color(c[49])
    /** 3D view: the cut face of a section */
    val sceneCut get() = Color(c[50])
    /** preview: outer wall */
    val pathOuter get() = Color(c[51])
    /** preview: inner walls */
    val pathInner get() = Color(c[52])
    /** preview: gap fill */
    val pathGap get() = Color(c[53])
    /** preview: solid layers inside */
    val pathSolid get() = Color(c[54])
    /** preview: top and bottom surface */
    val pathTop get() = Color(c[55])
    /** preview: ironing */
    val pathIroning get() = Color(c[56])
    /** preview: infill */
    val pathInfill get() = Color(c[57])
    /** preview: bridges */
    val pathBridge get() = Color(c[58])
    /** preview: overhanging walls */
    val pathOverhang get() = Color(c[59])
    /** preview: supports */
    val pathSupport get() = Color(c[60])
    /** preview: the layers between support and model */
    val pathSupportFace get() = Color(c[61])
    /** preview: brim, skirt and raft */
    val pathBrim get() = Color(c[62])
    /** preview: purge tower */
    val pathTower get() = Color(c[63])
    /** preview: moves without printing */
    val pathTravel get() = Color(c[64])
    /** preview: seams */
    val pathSeam get() = Color(c[65])
    /** scale of values (speed, height, heat), low end */
    val ramp0 get() = Color(c[66])
    val ramp1 get() = Color(c[67])
    val ramp2 get() = Color(c[68])
    val ramp3 get() = Color(c[69])
    val ramp4 get() = Color(c[70])
    /** scale of values, high end */
    val ramp5 get() = Color(c[71])

    fun role(name: String): Color = Color(c[ROLES.indexOf(name).also { require(it >= 0) { "no color role $name" } }])
    override fun equals(other: Any?) = other is Palette && c.contentEquals(other.c)
    override fun hashCode() = c.contentHashCode()

    companion object {
        val ROLES = listOf(
            "ground", "frame", "panel", "raised", "hover", "press", "field", "line",
            "edge", "ink", "ink2", "ink3", "inkOff", "main", "mainHover", "mainPress",
            "onMain", "signal", "signalInk", "mainSoft", "good", "goodSoft", "warn", "warnSoft",
            "bad", "badSoft", "info", "infoSoft", "badFill", "onBad", "tip", "onTip",
            "sceneGround", "sceneSky", "scenePlate", "sceneGrid", "sceneGridBold", "sceneRim", "sceneNumber", "sceneModel",
            "sceneSelect", "sceneBlocked", "sceneSize", "sceneHandle", "axisX", "axisY", "axisZ", "sceneModifier",
            "sceneNegative", "sceneSupportMark", "sceneCut", "pathOuter", "pathInner", "pathGap", "pathSolid", "pathTop",
            "pathIroning", "pathInfill", "pathBridge", "pathOverhang", "pathSupport", "pathSupportFace", "pathBrim", "pathTower",
            "pathTravel", "pathSeam", "ramp0", "ramp1", "ramp2", "ramp3", "ramp4", "ramp5",
        )
    }
}

/** A scheme with its dark and its light version. */
class Scheme(val id: String, val name: String, val note: String, val strong: Boolean, val dark: Palette, val light: Palette)

val SCHEMES = listOf(
    Scheme("graphite", "Graphite", "Signal yellow on graphite", false,
        Palette(intArrayOf(
            0xFF191B1E.toInt(), 0xFF121416.toInt(), 0xFF222426.toInt(), 0xFF2D2F32.toInt(), 0xFF323437.toInt(), 0xFF393B3E.toInt(), 0xFF131518.toInt(), 0xFF3E4043.toInt(), 0xFF83868B.toInt(), 0xFFF1F4F7.toInt(),
            0xFFBFC3C8.toInt(), 0xFFA2A6AC.toInt(), 0xFF67696C.toInt(), 0xFFFFD606.toInt(), 0xFFFFE47C.toInt(), 0xFFECC600.toInt(), 0xFF0C1014.toInt(), 0xFFFFD606.toInt(), 0xFFFFD606.toInt(), 0xFF373523.toInt(),
            0xFF3EBC76.toInt(), 0xFF283F34.toInt(), 0xFFF28C2D.toInt(), 0xFF453526.toInt(), 0xFFFF807F.toInt(), 0xFF483133.toInt(), 0xFF5CABF2.toInt(), 0xFF2C3B49.toInt(), 0xFFD4212D.toInt(), 0xFFFFFFFF.toInt(),
            0xFFE5E8EB.toInt(), 0xFF141619.toInt(), 0xFF191B1E.toInt(), 0xFF191B1E.toInt(), 0xFF232527.toInt(), 0xFF303235.toInt(), 0xFF444648.toInt(), 0xFF717579.toInt(), 0xFF9B9FA4.toInt(), 0xFFBBBEC1.toInt(),
            0xFFFFD606.toInt(), 0xFFE2484F.toInt(), 0xFFBFC3C8.toInt(), 0xFFF1F4F7.toInt(), 0xFFC25D59.toInt(), 0xFF539156.toInt(), 0xFF4284C5.toInt(), 0xFF61A3E6.toInt(), 0xFF65696F.toInt(), 0xFFA278E4.toInt(),
            0xFFC56A3E.toInt(), 0xFFB8BEC5.toInt(), 0xFF327AC4.toInt(), 0xFF77AAD7.toInt(), 0xFFD07135.toInt(), 0xFFE79A5D.toInt(), 0xFFF0C59A.toInt(), 0xFF61C594.toInt(), 0xFFC34383.toInt(), 0xFFE34453.toInt(),
            0xFFB89CFE.toInt(), 0xFFD9C6FE.toInt(), 0xFF857863.toInt(), 0xFF63626E.toInt(), 0xFF4A7D8D.toInt(), 0xFFF1F4F7.toInt(), 0xFF263690.toInt(), 0xFF6E34B3.toInt(), 0xFFC23492.toInt(), 0xFFF05F5A.toInt(),
            0xFFFF9C3E.toInt(), 0xFFFAE353.toInt())),
        Palette(intArrayOf(
            0xFFDEE0E2.toInt(), 0xFFEFF1F3.toInt(), 0xFFF6F8FA.toInt(), 0xFFFFFFFF.toInt(), 0xFFEBEDEF.toInt(), 0xFFE2E4E6.toInt(), 0xFFFFFFFF.toInt(), 0xFFD2D4D6.toInt(), 0xFF7C7E81.toInt(), 0xFF161719.toInt(),
            0xFF46484B.toInt(), 0xFF606266.toInt(), 0xFF919294.toInt(), 0xFFFFD606.toInt(), 0xFFFFE47C.toInt(), 0xFFECC600.toInt(), 0xFF0D1012.toInt(), 0xFF957C00.toInt(), 0xFF756100.toInt(), 0xFFF8F2D1.toInt(),
            0xFF00723F.toInt(), 0xFFD4EDE2.toInt(), 0xFF985000.toInt(), 0xFFF3E3D2.toInt(), 0xFFBE2132.toInt(), 0xFFF8DDE0.toInt(), 0xFF0965A8.toInt(), 0xFFD9E9F7.toInt(), 0xFFD4212D.toInt(), 0xFFFFFFFF.toInt(),
            0xFF202223.toInt(), 0xFFF7F9FB.toInt(), 0xFFDEE0E2.toInt(), 0xFFDEE0E2.toInt(), 0xFFEDEFF1.toInt(), 0xFFDBDCDF.toInt(), 0xFFC1C3C5.toInt(), 0xFF7C7E81.toInt(), 0xFF616366.toInt(), 0xFF9D9EA0.toInt(),
            0xFF8C7400.toInt(), 0xFFD33944.toInt(), 0xFF46484B.toInt(), 0xFF161719.toInt(), 0xFFBB5753.toInt(), 0xFF4D8B50.toInt(), 0xFF3C7EBE.toInt(), 0xFF3C7EBE.toInt(), 0xFF82878C.toInt(), 0xFF8156C0.toInt(),
            0xFFC56A3E.toInt(), 0xFF7B8187.toInt(), 0xFF0559A0.toInt(), 0xFF5A8BB7.toInt(), 0xFFB55816.toInt(), 0xFFCC8144.toInt(), 0xFFD2A87E.toInt(), 0xFF379F70.toInt(), 0xFF9C1962.toInt(), 0xFFBF1B36.toInt(),
            0xFF8E72D0.toInt(), 0xFFAF9DD3.toInt(), 0xFF7F735E.toInt(), 0xFF9896A4.toInt(), 0xFF508393.toInt(), 0xFF161719.toInt(), 0xFF1D2A84.toInt(), 0xFF6022A2.toInt(), 0xFFAE1B80.toInt(), 0xFFD74745.toInt(),
            0xFFE58212.toInt(), 0xFFDDC52B.toInt()))),
    Scheme("blueprint", "Blueprint", "Drawing-office blue", false,
        Palette(intArrayOf(
            0xFF121C29.toInt(), 0xFF0B1421.toInt(), 0xFF1A2432.toInt(), 0xFF25303E.toInt(), 0xFF2A3544.toInt(), 0xFF313C4B.toInt(), 0xFF0C1623.toInt(), 0xFF364150.toInt(), 0xFF7388A3.toInt(), 0xFFECF4FF.toInt(),
            0xFFAFC4E2.toInt(), 0xFF90A8C8.toInt(), 0xFF5E6A7A.toInt(), 0xFF67C0FB.toInt(), 0xFF7ECAFF.toInt(), 0xFF57B0EA.toInt(), 0xFF000E29.toInt(), 0xFF67C0FB.toInt(), 0xFF67C0FB.toInt(), 0xFF213345.toInt(),
            0xFF3EBC76.toInt(), 0xFF213F3E.toInt(), 0xFFF28C2D.toInt(), 0xFF3E3530.toInt(), 0xFFFF807F.toInt(), 0xFF41313D.toInt(), 0xFF5CABF2.toInt(), 0xFF253B53.toInt(), 0xFFD4212D.toInt(), 0xFFFFFFFF.toInt(),
            0xFFDBE9FC.toInt(), 0xFF0D1623.toInt(), 0xFF121C29.toInt(), 0xFF121C29.toInt(), 0xFF1B2533.toInt(), 0xFF283342.toInt(), 0xFF3B4656.toInt(), 0xFF65768D.toInt(), 0xFF8BA0BD.toInt(), 0xFFB1BFD1.toInt(),
            0xFF67C0FB.toInt(), 0xFFE2484F.toInt(), 0xFFAFC4E2.toInt(), 0xFFECF4FF.toInt(), 0xFFC25D59.toInt(), 0xFF539156.toInt(), 0xFF4284C5.toInt(), 0xFF61A3E6.toInt(), 0xFF65696F.toInt(), 0xFFA278E4.toInt(),
            0xFFC56A3E.toInt(), 0xFFB8BEC5.toInt(), 0xFF327AC4.toInt(), 0xFF77AAD7.toInt(), 0xFFD07135.toInt(), 0xFFE79A5D.toInt(), 0xFFF0C59A.toInt(), 0xFF61C594.toInt(), 0xFFC34383.toInt(), 0xFFE34453.toInt(),
            0xFFB89CFE.toInt(), 0xFFD9C6FE.toInt(), 0xFF857863.toInt(), 0xFF63626E.toInt(), 0xFF4A7D8D.toInt(), 0xFFECF4FF.toInt(), 0xFF263690.toInt(), 0xFF6E34B3.toInt(), 0xFFC23492.toInt(), 0xFFF05F5A.toInt(),
            0xFFFF9C3E.toInt(), 0xFFFAE353.toInt())),
        Palette(intArrayOf(
            0xFFDBE0E8.toInt(), 0xFFECF2F9.toInt(), 0xFFF3F8FF.toInt(), 0xFFFFFFFF.toInt(), 0xFFE8EDF5.toInt(), 0xFFDFE4EC.toInt(), 0xFFFFFFFF.toInt(), 0xFFCFD4DC.toInt(), 0xFF777F89.toInt(), 0xFF14171D.toInt(),
            0xFF414852.toInt(), 0xFF5A636F.toInt(), 0xFF8D939A.toInt(), 0xFF0265B6.toInt(), 0xFF005BA7.toInt(), 0xFF1E75C7.toInt(), 0xFFFFFFFF.toInt(), 0xFF0265B6.toInt(), 0xFF0061B0.toInt(), 0xFFCADFF3.toInt(),
            0xFF00723F.toInt(), 0xFFD2EDE6.toInt(), 0xFF964F00.toInt(), 0xFFF1E3D6.toInt(), 0xFFBE2132.toInt(), 0xFFF5DDE4.toInt(), 0xFF0965A8.toInt(), 0xFFD7E9FB.toInt(), 0xFFD4212D.toInt(), 0xFFFFFFFF.toInt(),
            0xFF1E2227.toInt(), 0xFFF4F9FF.toInt(), 0xFFDBE0E8.toInt(), 0xFFDBE0E8.toInt(), 0xFFEAF0F7.toInt(), 0xFFD7DDE4.toInt(), 0xFFBEC3CA.toInt(), 0xFF777E88.toInt(), 0xFF5B636D.toInt(), 0xFF9A9FA6.toInt(),
            0xFF0265B6.toInt(), 0xFFD33944.toInt(), 0xFF414852.toInt(), 0xFF14171D.toInt(), 0xFFBB5753.toInt(), 0xFF4D8B50.toInt(), 0xFF3C7EBE.toInt(), 0xFF3C7EBE.toInt(), 0xFF82868C.toInt(), 0xFF8156C0.toInt(),
            0xFFC56A3E.toInt(), 0xFF7B8187.toInt(), 0xFF0559A0.toInt(), 0xFF5A8BB7.toInt(), 0xFFB55816.toInt(), 0xFFCC8144.toInt(), 0xFFD2A87E.toInt(), 0xFF379F70.toInt(), 0xFF9C1962.toInt(), 0xFFBF1B36.toInt(),
            0xFF8E72D0.toInt(), 0xFFAF9DD3.toInt(), 0xFF7F735E.toInt(), 0xFF9896A4.toInt(), 0xFF508393.toInt(), 0xFF14171D.toInt(), 0xFF1D2A84.toInt(), 0xFF6022A2.toInt(), 0xFFAE1B80.toInt(), 0xFFD74745.toInt(),
            0xFFE58212.toInt(), 0xFFDDC52B.toInt()))),
    Scheme("forest", "Forest", "Moss and bark", false,
        Palette(intArrayOf(
            0xFF181D17.toInt(), 0xFF111510.toInt(), 0xFF20251F.toInt(), 0xFF2C312B.toInt(), 0xFF313630.toInt(), 0xFF383D36.toInt(), 0xFF121711.toInt(), 0xFF3D423C.toInt(), 0xFF80897E.toInt(), 0xFFEFF6ED.toInt(),
            0xFFBCC6B9.toInt(), 0xFF9EAA9C.toInt(), 0xFF656B64.toInt(), 0xFFB3D763.toInt(), 0xFFBEE36E.toInt(), 0xFFA4C752.toInt(), 0xFF091207.toInt(), 0xFFB3D763.toInt(), 0xFFB3D763.toInt(), 0xFF2E3625.toInt(),
            0xFF3EBC76.toInt(), 0xFF263F2E.toInt(), 0xFFF48D2F.toInt(), 0xFF433620.toInt(), 0xFFFF807F.toInt(), 0xFF46322D.toInt(), 0xFF5EACF3.toInt(), 0xFF2A3C43.toInt(), 0xFFD4212D.toInt(), 0xFFFFFFFF.toInt(),
            0xFFE3EAE2.toInt(), 0xFF131812.toInt(), 0xFF181D17.toInt(), 0xFF181D17.toInt(), 0xFF212620.toInt(), 0xFF2F342E.toInt(), 0xFF424741.toInt(), 0xFF6F776D.toInt(), 0xFF98A296.toInt(), 0xFFB9C0B8.toInt(),
            0xFFB3D763.toInt(), 0xFFE2484F.toInt(), 0xFFBCC6B9.toInt(), 0xFFEFF6ED.toInt(), 0xFFC25D59.toInt(), 0xFF539156.toInt(), 0xFF4284C5.toInt(), 0xFF61A3E6.toInt(), 0xFF666A65.toInt(), 0xFFA278E4.toInt(),
            0xFFC56A3E.toInt(), 0xFFB8BEC5.toInt(), 0xFF327AC4.toInt(), 0xFF77AAD7.toInt(), 0xFFD07135.toInt(), 0xFFE79A5D.toInt(), 0xFFF0C59A.toInt(), 0xFF61C594.toInt(), 0xFFC34383.toInt(), 0xFFE34453.toInt(),
            0xFFB89CFE.toInt(), 0xFFD9C6FE.toInt(), 0xFF857863.toInt(), 0xFF63626E.toInt(), 0xFF4A7D8D.toInt(), 0xFFEFF6ED.toInt(), 0xFF263690.toInt(), 0xFF6E34B3.toInt(), 0xFFC23492.toInt(), 0xFFF05F5A.toInt(),
            0xFFFF9C3E.toInt(), 0xFFFAE353.toInt())),
        Palette(intArrayOf(
            0xFFDDE1DC.toInt(), 0xFFEEF2ED.toInt(), 0xFFF5F9F4.toInt(), 0xFFFFFFFF.toInt(), 0xFFEAEEE9.toInt(), 0xFFE1E5E0.toInt(), 0xFFFFFFFF.toInt(), 0xFFD1D5D0.toInt(), 0xFF7A8079.toInt(), 0xFF151815.toInt(),
            0xFF444943.toInt(), 0xFF5E645C.toInt(), 0xFF90938F.toInt(), 0xFF456823.toInt(), 0xFF3C5E18.toInt(), 0xFF537732.toInt(), 0xFFFFFFFF.toInt(), 0xFF456823.toInt(), 0xFF456823.toInt(), 0xFFD7E0D0.toInt(),
            0xFF00723F.toInt(), 0xFFD4EDDD.toInt(), 0xFF985000.toInt(), 0xFFF2E3CD.toInt(), 0xFFBE2132.toInt(), 0xFFF7DEDB.toInt(), 0xFF0965A8.toInt(), 0xFFD8EAF2.toInt(), 0xFFD4212D.toInt(), 0xFFFFFFFF.toInt(),
            0xFF20231F.toInt(), 0xFFF6FAF5.toInt(), 0xFFDDE1DC.toInt(), 0xFFDDE1DC.toInt(), 0xFFECF0EB.toInt(), 0xFFDADED9.toInt(), 0xFFC0C4BF.toInt(), 0xFF7A8079.toInt(), 0xFF5E645D.toInt(), 0xFF9CA09B.toInt(),
            0xFF456823.toInt(), 0xFFD33944.toInt(), 0xFF444943.toInt(), 0xFF151815.toInt(), 0xFFBB5753.toInt(), 0xFF4D8B50.toInt(), 0xFF3C7EBE.toInt(), 0xFF3C7EBE.toInt(), 0xFF838882.toInt(), 0xFF8156C0.toInt(),
            0xFFC56A3E.toInt(), 0xFF7B8187.toInt(), 0xFF0559A0.toInt(), 0xFF5A8BB7.toInt(), 0xFFB55816.toInt(), 0xFFCC8144.toInt(), 0xFFD2A87E.toInt(), 0xFF379F70.toInt(), 0xFF9C1962.toInt(), 0xFFBF1B36.toInt(),
            0xFF8E72D0.toInt(), 0xFFAF9DD3.toInt(), 0xFF7F735E.toInt(), 0xFF9896A4.toInt(), 0xFF508393.toInt(), 0xFF151815.toInt(), 0xFF1D2A84.toInt(), 0xFF6022A2.toInt(), 0xFFAE1B80.toInt(), 0xFFD74745.toInt(),
            0xFFE58212.toInt(), 0xFFDDC52B.toInt()))),
    Scheme("ember", "Ember", "Glowing red", false,
        Palette(intArrayOf(
            0xFF201918.toInt(), 0xFF181211.toInt(), 0xFF282221.toInt(), 0xFF342E2C.toInt(), 0xFF393331.toInt(), 0xFF403938.toInt(), 0xFF191412.toInt(), 0xFF453E3D.toInt(), 0xFF908380.toInt(), 0xFFFAF1EF.toInt(),
            0xFFCDBFBC.toInt(), 0xFFB1A29F.toInt(), 0xFF6F6765.toInt(), 0xFFF33E61.toInt(), 0xFFFF4D6C.toInt(), 0xFFE83259.toInt(), 0xFF170C0A.toInt(), 0xFFF33F62.toInt(), 0xFFFF7C8A.toInt(), 0xFF3B2527.toInt(),
            0xFF3CBA75.toInt(), 0xFF2D3D30.toInt(), 0xFFF18B2B.toInt(), 0xFF493322.toInt(), 0xFFFF7C98.toInt(), 0xFF4D2E34.toInt(), 0xFF5CABF2.toInt(), 0xFF313945.toInt(), 0xFFD4212D.toInt(), 0xFFFFFFFF.toInt(),
            0xFFEEE6E4.toInt(), 0xFF1A1413.toInt(), 0xFF201918.toInt(), 0xFF201918.toInt(), 0xFF292322.toInt(), 0xFF37312F.toInt(), 0xFF4B4442.toInt(), 0xFF7C7270.toInt(), 0xFFA89B99.toInt(), 0xFFC4BBBA.toInt(),
            0xFFEC375C.toInt(), 0xFFE2484F.toInt(), 0xFFCDBFBC.toInt(), 0xFFFAF1EF.toInt(), 0xFFC25D59.toInt(), 0xFF539156.toInt(), 0xFF4284C5.toInt(), 0xFF61A3E6.toInt(), 0xFF6F6765.toInt(), 0xFFA278E4.toInt(),
            0xFFC56A3E.toInt(), 0xFFB8BEC5.toInt(), 0xFF327AC4.toInt(), 0xFF77AAD7.toInt(), 0xFFD07135.toInt(), 0xFFE79A5D.toInt(), 0xFFF0C59A.toInt(), 0xFF61C594.toInt(), 0xFFC34383.toInt(), 0xFFE34453.toInt(),
            0xFFB89CFE.toInt(), 0xFFD9C6FE.toInt(), 0xFF857863.toInt(), 0xFF63626E.toInt(), 0xFF4A7D8D.toInt(), 0xFFFAF1EF.toInt(), 0xFF263690.toInt(), 0xFF6E34B3.toInt(), 0xFFC23492.toInt(), 0xFFF05F5A.toInt(),
            0xFFFF9C3E.toInt(), 0xFFFAE353.toInt())),
        Palette(intArrayOf(
            0xFFE3DEDD.toInt(), 0xFFF5F0EF.toInt(), 0xFFFCF6F5.toInt(), 0xFFFFFFFF.toInt(), 0xFFF1EBEA.toInt(), 0xFFE8E2E1.toInt(), 0xFFFFFFFF.toInt(), 0xFFD7D2D1.toInt(), 0xFF837C7A.toInt(), 0xFF1A1616.toInt(),
            0xFF4D4645.toInt(), 0xFF68605E.toInt(), 0xFF969190.toInt(), 0xFFBF1B36.toInt(), 0xFFB3002C.toInt(), 0xFFD13144.toInt(), 0xFFFFFFFF.toInt(), 0xFFBF1B36.toInt(), 0xFFBB1333.toInt(), 0xFFF2D1D5.toInt(),
            0xFF00703E.toInt(), 0xFFD9EBDE.toInt(), 0xFF964F00.toInt(), 0xFFF8E1CE.toInt(), 0xFFBB1F54.toInt(), 0xFFFCDBE1.toInt(), 0xFF0965A8.toInt(), 0xFFDEE7F3.toInt(), 0xFFD4212D.toInt(), 0xFFFFFFFF.toInt(),
            0xFF242120.toInt(), 0xFFFCF7F6.toInt(), 0xFFE3DEDD.toInt(), 0xFFE3DEDD.toInt(), 0xFFF3EEED.toInt(), 0xFFE0DBDA.toInt(), 0xFFC6C1C0.toInt(), 0xFF837C7B.toInt(), 0xFF67605F.toInt(), 0xFFA29D9C.toInt(),
            0xFFBF1B36.toInt(), 0xFFD33944.toInt(), 0xFF4D4645.toInt(), 0xFF1A1616.toInt(), 0xFFBB5753.toInt(), 0xFF4D8B50.toInt(), 0xFF3C7EBE.toInt(), 0xFF3C7EBE.toInt(), 0xFF8C8483.toInt(), 0xFF8156C0.toInt(),
            0xFFC56A3E.toInt(), 0xFF7B8187.toInt(), 0xFF0559A0.toInt(), 0xFF5A8BB7.toInt(), 0xFFB55816.toInt(), 0xFFCC8144.toInt(), 0xFFD2A87E.toInt(), 0xFF379F70.toInt(), 0xFF9C1962.toInt(), 0xFFBF1B36.toInt(),
            0xFF8E72D0.toInt(), 0xFFAF9DD3.toInt(), 0xFF7F735E.toInt(), 0xFF9896A4.toInt(), 0xFF508393.toInt(), 0xFF1A1616.toInt(), 0xFF1D2A84.toInt(), 0xFF6022A2.toInt(), 0xFFAE1B80.toInt(), 0xFFD74745.toInt(),
            0xFFE58212.toInt(), 0xFFDDC52B.toInt()))),
    Scheme("violet", "Violet", "Ultraviolet light", false,
        Palette(intArrayOf(
            0xFF1B1A22.toInt(), 0xFF14121B.toInt(), 0xFF24222B.toInt(), 0xFF302E37.toInt(), 0xFF35333C.toInt(), 0xFF3B3943.toInt(), 0xFF16141C.toInt(), 0xFF413F49.toInt(), 0xFF878395.toInt(), 0xFFF4F1FE.toInt(),
            0xFFC3BFD3.toInt(), 0xFFA7A2B8.toInt(), 0xFF696772.toInt(), 0xFFC1A1F8.toInt(), 0xFFCBAEFF.toInt(), 0xFFB192E7.toInt(), 0xFF110C1D.toInt(), 0xFFC1A1F8.toInt(), 0xFFC1A1F8.toInt(), 0xFF332E3E.toInt(),
            0xFF3CBA75.toInt(), 0xFF293D38.toInt(), 0xFFF18B2B.toInt(), 0xFF46332A.toInt(), 0xFFFF7D7D.toInt(), 0xFF492F37.toInt(), 0xFF5CABF2.toInt(), 0xFF2E394D.toInt(), 0xFFD4212D.toInt(), 0xFFFFFFFF.toInt(),
            0xFFE8E6F2.toInt(), 0xFF16151D.toInt(), 0xFF1B1A22.toInt(), 0xFF1B1A22.toInt(), 0xFF25232C.toInt(), 0xFF33313A.toInt(), 0xFF46444E.toInt(), 0xFF757281.toInt(), 0xFF9F9BAE.toInt(), 0xFFBEBCC8.toInt(),
            0xFFC1A1F8.toInt(), 0xFFE2484F.toInt(), 0xFFC3BFD3.toInt(), 0xFFF4F1FE.toInt(), 0xFFC25D59.toInt(), 0xFF539156.toInt(), 0xFF4284C5.toInt(), 0xFF61A3E6.toInt(), 0xFF69686E.toInt(), 0xFFA278E4.toInt(),
            0xFFC56A3E.toInt(), 0xFFB8BEC5.toInt(), 0xFF327AC4.toInt(), 0xFF77AAD7.toInt(), 0xFFD07135.toInt(), 0xFFE79A5D.toInt(), 0xFFF0C59A.toInt(), 0xFF61C594.toInt(), 0xFFC34383.toInt(), 0xFFE34453.toInt(),
            0xFFB89CFE.toInt(), 0xFFD9C6FE.toInt(), 0xFF857863.toInt(), 0xFF63626E.toInt(), 0xFF4A7D8D.toInt(), 0xFFF4F1FE.toInt(), 0xFF263690.toInt(), 0xFF6E34B3.toInt(), 0xFFC23492.toInt(), 0xFFF05F5A.toInt(),
            0xFFFF9C3E.toInt(), 0xFFFAE353.toInt())),
        Palette(intArrayOf(
            0xFFE0DEE5.toInt(), 0xFFF1F0F7.toInt(), 0xFFF8F7FD.toInt(), 0xFFFFFFFF.toInt(), 0xFFEDECF2.toInt(), 0xFFE4E3E9.toInt(), 0xFFFFFFFF.toInt(), 0xFFD4D2D9.toInt(), 0xFF7E7C86.toInt(), 0xFF17161B.toInt(),
            0xFF48464F.toInt(), 0xFF62606B.toInt(), 0xFF929197.toInt(), 0xFF6F41C1.toInt(), 0xFF6535B6.toInt(), 0xFF7D51D2.toInt(), 0xFFFFFFFF.toInt(), 0xFF6F41C1.toInt(), 0xFF6F41C1.toInt(), 0xFFE1D8F3.toInt(),
            0xFF00703E.toInt(), 0xFFD6ECE4.toInt(), 0xFF964F00.toInt(), 0xFFF5E2D4.toInt(), 0xFFBE2132.toInt(), 0xFFF9DCE2.toInt(), 0xFF0965A8.toInt(), 0xFFDBE8FA.toInt(), 0xFFD4212D.toInt(), 0xFFFFFFFF.toInt(),
            0xFF222126.toInt(), 0xFFF9F7FE.toInt(), 0xFFE0DEE5.toInt(), 0xFFE0DEE5.toInt(), 0xFFEFEEF5.toInt(), 0xFFDCDBE2.toInt(), 0xFFC3C1C8.toInt(), 0xFF7E7C85.toInt(), 0xFF62616A.toInt(), 0xFF9F9DA4.toInt(),
            0xFF6F41C1.toInt(), 0xFFD33944.toInt(), 0xFF48464F.toInt(), 0xFF17161B.toInt(), 0xFFBB5753.toInt(), 0xFF4D8B50.toInt(), 0xFF3C7EBE.toInt(), 0xFF3C7EBE.toInt(), 0xFF86858C.toInt(), 0xFF8156C0.toInt(),
            0xFFC56A3E.toInt(), 0xFF7B8187.toInt(), 0xFF0559A0.toInt(), 0xFF5A8BB7.toInt(), 0xFFB55816.toInt(), 0xFFCC8144.toInt(), 0xFFD2A87E.toInt(), 0xFF379F70.toInt(), 0xFF9C1962.toInt(), 0xFFBF1B36.toInt(),
            0xFF8E72D0.toInt(), 0xFFAF9DD3.toInt(), 0xFF7F735E.toInt(), 0xFF9896A4.toInt(), 0xFF508393.toInt(), 0xFF17161B.toInt(), 0xFF1D2A84.toInt(), 0xFF6022A2.toInt(), 0xFFAE1B80.toInt(), 0xFFD74745.toInt(),
            0xFFE58212.toInt(), 0xFFDDC52B.toInt()))),
    Scheme("contrast", "High contrast", "Black, white, no half-tones", true,
        Palette(intArrayOf(
            0xFF000000.toInt(), 0xFF000000.toInt(), 0xFF000000.toInt(), 0xFF0F0F0F.toInt(), 0xFF1F1F1F.toInt(), 0xFF2B2B2B.toInt(), 0xFF000000.toInt(), 0xFF868686.toInt(), 0xFFD1D1D1.toInt(), 0xFFFFFFFF.toInt(),
            0xFFCFCFCF.toInt(), 0xFFB7B7B7.toInt(), 0xFF929292.toInt(), 0xFFFDE10B.toInt(), 0xFFFFED84.toInt(), 0xFFEBD100.toInt(), 0xFF0F0F0F.toInt(), 0xFFFDE10B.toInt(), 0xFFFDE10B.toInt(), 0xFF383202.toInt(),
            0xFF54CE87.toInt(), 0xFF0B2115.toInt(), 0xFFFFA255.toInt(), 0xFF281706.toInt(), 0xFFFF9D9A.toInt(), 0xFF2B1313.toInt(), 0xFF78BEFF.toInt(), 0xFF101D29.toInt(), 0xFFB4001B.toInt(), 0xFFFFFFFF.toInt(),
            0xFFE8E8E8.toInt(), 0xFF161616.toInt(), 0xFF000000.toInt(), 0xFF000000.toInt(), 0xFF070707.toInt(), 0xFF3D3D3D.toInt(), 0xFF717171.toInt(), 0xFF787878.toInt(), 0xFF9E9E9E.toInt(), 0xFFBEBEBE.toInt(),
            0xFFFDE10B.toInt(), 0xFFE2484F.toInt(), 0xFFCFCFCF.toInt(), 0xFFFFFFFF.toInt(), 0xFFC25D59.toInt(), 0xFF539156.toInt(), 0xFF4284C5.toInt(), 0xFF73B6FA.toInt(), 0xFF80787A.toInt(), 0xFFB58BF9.toInt(),
            0xFFD97C50.toInt(), 0xFFCBD2D9.toInt(), 0xFF458CD8.toInt(), 0xFF8ABDEB.toInt(), 0xFFE48349.toInt(), 0xFFFBAD70.toInt(), 0xFFFFDAB6.toInt(), 0xFF75D9A6.toInt(), 0xFFD85695.toInt(), 0xFFF95964.toInt(),
            0xFFC8B5FF.toInt(), 0xFFE9DEFF.toInt(), 0xFF988A75.toInt(), 0xFF747380.toInt(), 0xFF5C8F9F.toInt(), 0xFFFFFFFF.toInt(), 0xFF263690.toInt(), 0xFF6E34B3.toInt(), 0xFFC23492.toInt(), 0xFFF05F5A.toInt(),
            0xFFFF9C3E.toInt(), 0xFFFAE353.toInt())),
        Palette(intArrayOf(
            0xFFFFFFFF.toInt(), 0xFFFFFFFF.toInt(), 0xFFFFFFFF.toInt(), 0xFFFFFFFF.toInt(), 0xFFEBEBEB.toInt(), 0xFFDEDEDE.toInt(), 0xFFFFFFFF.toInt(), 0xFF555555.toInt(), 0xFF2E2E2E.toInt(), 0xFF000000.toInt(),
            0xFF353535.toInt(), 0xFF454545.toInt(), 0xFF696969.toInt(), 0xFF000000.toInt(), 0xFF000000.toInt(), 0xFF000000.toInt(), 0xFFFFFFFF.toInt(), 0xFF000000.toInt(), 0xFF000000.toInt(), 0xFFC7C7C7.toInt(),
            0xFF00502B.toInt(), 0xFFDCF2E6.toInt(), 0xFF6C3700.toInt(), 0xFFFBE8D6.toInt(), 0xFF90001C.toInt(), 0xFFFFE3E4.toInt(), 0xFF00487B.toInt(), 0xFFE1EFFB.toInt(), 0xFFB4001B.toInt(), 0xFFFFFFFF.toInt(),
            0xFF222222.toInt(), 0xFFF8F8F8.toInt(), 0xFFFFFFFF.toInt(), 0xFFFFFFFF.toInt(), 0xFFF3F3F3.toInt(), 0xFFB7B7B7.toInt(), 0xFF808080.toInt(), 0xFF6D6D6D.toInt(), 0xFF515151.toInt(), 0xFF9E9E9E.toInt(),
            0xFF000000.toInt(), 0xFFCC323E.toInt(), 0xFF353535.toInt(), 0xFF000000.toInt(), 0xFFB14F4C.toInt(), 0xFF3D7C41.toInt(), 0xFF2E71B0.toInt(), 0xFF286CAB.toInt(), 0xFF7A7274.toInt(), 0xFF7044AC.toInt(),
            0xFFB1582B.toInt(), 0xFF6A6F76.toInt(), 0xFF004886.toInt(), 0xFF4879A3.toInt(), 0xFF9F4800.toInt(), 0xFFB86F30.toInt(), 0xFFBF956C.toInt(), 0xFF1D8C5E.toInt(), 0xFF860051.toInt(), 0xFFA70029.toInt(),
            0xFF7D60BC.toInt(), 0xFF9D8AC0.toInt(), 0xFF6E614D.toInt(), 0xFF868492.toInt(), 0xFF3E7181.toInt(), 0xFF000000.toInt(), 0xFF1D2A84.toInt(), 0xFF6022A2.toInt(), 0xFFAE1B80.toInt(), 0xFFD74745.toInt(),
            0xFFE58212.toInt(), 0xFFDDC52B.toInt()))),
)
