package com.caverock.androidsvg

import android.graphics.Canvas
import org.jetbrains.skia.Data
import org.jetbrains.skia.svg.SVGDOM
import org.jetbrains.skia.svg.SVGLengthUnit
import org.jetbrains.skia.svg.SVGPreserveAspectRatio

/** Vector drawings, read and drawn by Skia. */
class SVG private constructor(private val dom: SVGDOM) {
    private var w = 0f; private var h = 0f
    val documentWidth: Float; val documentHeight: Float
    init { val r = dom.root; documentWidth = r?.width?.value ?: -1f; documentHeight = r?.height?.value ?: -1f }
    fun setDocumentWidth(v: Float) { w = v }
    fun setDocumentHeight(v: Float) { h = v }
    fun renderToCanvas(c: Canvas) {
        // a drawing without a viewBox has its own size as one, or a new size would cut it instead of scaling it
        val root = dom.root
        if (root != null && root.viewBox == null && root.width.unit != SVGLengthUnit.PERCENTAGE) root.viewBox = org.jetbrains.skia.Rect.makeWH(root.width.value, root.height.value)
        root?.width = org.jetbrains.skia.svg.SVGLength(w); root?.height = org.jetbrains.skia.svg.SVGLength(h)
        dom.setContainerSize(w, h); dom.render(c.skia)
    }
    companion object {
        // Skia's reader knows the attribute form only: style="fill:#fff;stroke:none" becomes fill="#fff" stroke="none"
        private val style = Regex("""\sstyle\s*=\s*"([^"]*)"""")
        fun getFromString(s: String) = SVG(SVGDOM(Data.makeFromBytes(style.replace(s) { m ->
            m.groupValues[1].split(';').mapNotNull { p -> p.split(':', limit = 2).takeIf { it.size == 2 }?.let { (k, v) -> " ${k.trim()}=\"${v.trim()}\"" } }.joinToString("") }.toByteArray())))
        fun getFromInputStream(s: java.io.InputStream) = getFromString(s.readBytes().decodeToString())
    }
}
