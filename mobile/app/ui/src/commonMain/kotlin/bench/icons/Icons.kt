// Made by ui/icons/make.py from own.txt and lucide.txt. Do not change by hand.
// The names under "ordinary things" are drawings of Lucide (https://lucide.dev), ISC license, see ui/icons/lucide-license.txt.
package bench.icons

import androidx.compose.ui.graphics.vector.ImageVector

object Icons {
    // the slicer's and the designer's things
    val Layers: ImageVector by icon("layers", "f M3 3.5h18v3H3z M3 8.2h18v3H3z M3 12.9h18v3H3z M3 17.6h18v3H3z")
    val Wall: ImageVector by icon("wall", "f M3 3h18v18H3z M6.2 6.2v11.6h11.6V6.2z", "s M10 10h4v4h-4z")
    val Surface: ImageVector by icon("surface", "f M3 3h18v4.5H3z", "s M4 10v10.1h16V10 M8 13.5l-4 4 M14 13.5l-6.6 6.6 M20 13.5l-6.6 6.6")
    val Infill: ImageVector by icon("infill", "s M3.9 3.9h16.2v16.2H3.9z M3.9 12L12 3.9 M3.9 20.1L20.1 3.9 M12 20.1l8.1-8.1")
    val Supports: ImageVector by icon("supports", "f M3 3h18v4.6h-9.6V21H3z", "s M14.6 9.2V20 M18.8 9.2V20 M12.8 20.1H21")
    val Brim: ImageVector by icon("brim", "f M7.5 3h9v12.4h-9z M2 17.4h20v3.2H2z")
    val Raft: ImageVector by icon("raft", "f M7 3h10v8H7z", "s M2.5 13.9h19 M2.5 20.1h19 M6 13.9v6.2 M12 13.9v6.2 M18 13.9v6.2")
    val Skirt: ImageVector by icon("skirt", "f M8.4 8.4h7.2v7.2H8.4z", "s M3.4 3.4h17.2v17.2H3.4z")
    val Seam: ImageVector by icon("seam", "s M5 5.4v13.2c0 1.6 3.1 2.8 7 2.8s7-1.2 7-2.8V5.4 M5 5.4c0-1.6 3.1-2.8 7-2.8s7 1.2 7 2.8-3.1 2.8-7 2.8-7-1.2-7-2.8z", "f M10.8 10.4h2.4v2.6h-2.4z M10.8 14.4h2.4v2.6h-2.4z")
    val Ironing: ImageVector by icon("ironing", "f M3 14.4a7.4 7.4 0 0 1 7.4-7.4H18.6l2.4 7.4z M10.2 9.8v1.9h5.6V9.8z", "s M3 18.4h18")
    val Tower: ImageVector by icon("tower", "f M7 3h10v3.3H7z M7 7.9h10v3.3H7z M7 12.8h10v3.3H7z M7 17.7h10V21H7z", "s M2.5 20.1h2.8 M18.7 20.1h2.8")
    val Nozzle: ImageVector by icon("nozzle", "f M6.5 3h11v6.6l-3.4 6h-4.2l-3.4-6z", "s M12 17.4v3.6")
    val Bed: ImageVector by icon("bed", "f M1.5 16.6h21v3.4h-21z", "s M6.3 5.9h11.4l3.6 8.9H2.7z")
    val Spool: ImageVector by icon("spool", "s M12 3.4a8.6 8.6 0 1 0 0 17.2 8.6 8.6 0 1 0 0-17.2z M12 3.4h9.4", "f M12 8.6a3.4 3.4 0 1 0 0 6.8 3.4 3.4 0 1 0 0-6.8z")
    val Overhang: ImageVector by icon("overhang", "f M3 3h6.4l11.2 9.4H8.6V21H3z", "s M13 20.1h8 M13.4 14.8v5.3")
    val Layflat: ImageVector by icon("layflat", "f M4 11.6h16v5.6H4z", "s M2.5 20.6h19 M6.6 7.4c1.6-3 5.2-4.2 8.2-3 M6.2 3.2v4.6h4.6")
    val Turn: ImageVector by icon("turn", "f M9 9h6v6H9z", "s M20.2 12a8.2 8.2 0 1 1-2.7-6.1 M18.2 2v4.4h-4.4")
    val Size: ImageVector by icon("size", "f M3 12.6h8.4V21H3z", "s M3.9 9.4V3.9h16.2v16.2h-5.5 M13 11l4.6-4.6 M13.4 6.3h4.3v4.3")
    val Move: ImageVector by icon("move", "f M9.6 9.6h4.8v4.8H9.6z", "s M12 7V2.6 M9.2 5.2L12 2.4l2.8 2.8 M12 17v4.4 M9.2 18.8l2.8 2.8 2.8-2.8 M7 12H2.6 M5.2 9.2L2.4 12l2.8 2.8 M17 12h4.4 M18.8 9.2l2.8 2.8-2.8 2.8")
    val Copies: ImageVector by icon("copies", "f M3 8.6h12.4V21H3z", "s M8 5.8V3.9h12.1V16h-1.9")
    val Cut: ImageVector by icon("cut", "f M4 3h16v6H4z M4 15h16v6H4z", "s M1.5 12h3.6 M7.4 12H11 M13.3 12h3.6 M19.2 12h3.3")
    val Arrange: ImageVector by icon("arrange", "f M3 3h8v11H3z M13 3h8v6h-8z M13 11h8v10h-8z M3 16h8v5H3z")
    val Split: ImageVector by icon("split", "f M3 4h6.4v16H3z M14.6 4H21v16h-6.4z", "s M12 2.5v3.6 M12 8.4V12 M12 14.3v3.6 M12 20.2v1.6")
    val Combine: ImageVector by icon("combine", "f M3 3h11.4v6.6H21V21H9.6v-6.6H3z")
    val Subtract: ImageVector by icon("subtract", "f M3 3h11.4v6.6H9.6v4.8H3z", "s M12.4 12.4h7.7v7.7h-7.7z")
    val Measure: ImageVector by icon("measure", "s M3.4 4v16 M20.6 4v16 M4 12h16 M8 8.4L4.4 12 8 15.6 M16 8.4l3.6 3.6-3.6 3.6")
    val Modifier: ImageVector by icon("modifier", "f M3 3h12.4v4.4H8.6v9.2h6.8V21H3z", "s M11.5 10.3h9.6v3.4h-9.6z")
    val Vase: ImageVector by icon("vase", "s M7.4 3.4h9.2 M8 3.4c0 4.3-3.9 5.9-3.9 10.7 0 3.4 1.7 6.5 3.6 6.5h8.6c1.9 0 3.6-3.1 3.6-6.5 0-4.8-3.9-6.4-3.9-10.7 M5 11l14-2.4 M4.3 15.8l15.4-2.7")
    val Fuzzy: ImageVector by icon("fuzzy", "f M3 11.4h18V21H3z", "s M3 8.4l2.25-3.4L7.5 8.4 9.75 5 12 8.4 14.25 5l2.25 3.4L18.75 5 21 8.4")
    val Printer: ImageVector by icon("printer", "s M3.9 3.4h16.2v17.2H3.9z M3.9 16.9h16.2 M7.4 14h9.2", "f M9.8 5.8h4.4v3l-1.3 2.4h-1.8L9.8 8.8z")
    val Printeropen: ImageVector by icon("printeropen", "s M5.4 20.1V3.9h13.2v16.2 M2 20.1h20 M5.4 8.6h13.2 M7.4 16.6h9.2", "f M10 7h4v3.4l-1.2 2h-1.6l-1.2-2z")
    val Slice: ImageVector by icon("slice", "f M8.8 3h6.4v3H8.8z M7.2 8h9.6v3H7.2z M5.6 13h12.8v3H5.6z M4 18h16v3H4z")
    val Preview: ImageVector by icon("preview", "f M3 12.8h11v3H3z M3 17.6h11v3H3z M16.6 10.4h5.2v3.4h-5.2z", "s M3 9.3h11 M3 4.6h11 M19.2 3v5.8 M19.2 15.4V21")
    val Sketch: ImageVector by icon("sketch", "s M5.4 16.4V7.6h7.8a5.4 5.4 0 0 1 5.4 5.4v3.4", "f M3.2 16.6h4.4V21H3.2z M3.2 3h4.4v4.4H3.2z M16.4 16.6h4.4V21h-4.4z")
    val Pull: ImageVector by icon("pull", "f M4 14h16v7H4z", "s M12 11.6V3.2 M8 7l4-4 4 4")
    val Round: ImageVector by icon("round", "f M3 21V11.4A8.4 8.4 0 0 1 11.4 3H21v18z", "s M3.4 7.2V3.4h3.8")
    val Chamfer: ImageVector by icon("chamfer", "f M3 21v-9.6L11.4 3H21v18z", "s M3.4 7.2V3.4h3.8")
    val Hole: ImageVector by icon("hole", "f M3 3h18v18H3z M12 7.4a4.6 4.6 0 1 0 0 9.2 4.6 4.6 0 1 0 0-9.2z")
    val Pattern: ImageVector by icon("pattern", "f M3 3h4.6v4.6H3z M9.7 3h4.6v4.6H9.7z M16.4 3H21v4.6h-4.6z M3 9.7h4.6v4.6H3z M9.7 9.7h4.6v4.6H9.7z M16.4 9.7H21v4.6h-4.6z M3 16.4h4.6V21H3z M9.7 16.4h4.6V21H9.7z M16.4 16.4H21V21h-4.6z")
    val Mirror: ImageVector by icon("mirror", "f M9.6 4v16H2.4z", "s M15 5.6v13.5h5.6z M12.3 2.4v4 M12.3 8.8v3.4 M12.3 14.6V18 M12.3 20.4v1.2")
    val Box: ImageVector by icon("box", "f M3 7.6l8.6 4.2v9.6L3 17.2z", "s M12 3.2l8.4 4.1L12 11.4 3.6 7.3z M20.4 7.6v9.5L12.6 21")
    val Cylinder: ImageVector by icon("cylinder", "f M12 2.8c4.6 0 8.3 1.5 8.3 3.3S16.6 9.4 12 9.4 3.7 7.9 3.7 6.1 7.4 2.8 12 2.8z", "s M4.6 8.6v9.6c0 1.6 3.3 2.7 7.4 2.7s7.4-1.1 7.4-2.7V8.6")
    val Ball: ImageVector by icon("ball", "s M12 3.4a8.6 8.6 0 1 0 0 17.2 8.6 8.6 0 1 0 0-17.2z M3.4 12c0 1.9 3.9 3.4 8.6 3.4s8.6-1.5 8.6-3.4")
    val Cone: ImageVector by icon("cone", "f M12 2.4L3.6 17.6h16.8z", "s M4.4 18c0 1.7 3.4 2.9 7.6 2.9s7.6-1.2 7.6-2.9")
    val Tube: ImageVector by icon("tube", "f M12 2.8c4.6 0 8.3 1.5 8.3 3.3S16.6 9.4 12 9.4 3.7 7.9 3.7 6.1 7.4 2.8 12 2.8z M12 4.8c-2.2 0-3.8.6-3.8 1.3S9.8 7.4 12 7.4s3.8-.6 3.8-1.3S14.2 4.8 12 4.8z", "s M4.6 8.6v9.6c0 1.6 3.3 2.7 7.4 2.7s7.4-1.1 7.4-2.7V8.6")
    val Wedge: ImageVector by icon("wedge", "f M3 20L21 7.4V20z")
    val Compare: ImageVector by icon("compare", "f M3 4h8v16H3z", "s M13.6 4.6h6.8v14.8h-6.8")
    val RoundEdge: ImageVector by icon("roundedge", "f M3 21V3h8.4A9.6 9.6 0 0 1 21 12.6V21z")
    val BevelEdge: ImageVector by icon("beveledge", "f M3 21V3h9.6L21 11.4V21z")
    val Hollow: ImageVector by icon("hollow", "f M3 3h3.8v14.2h10.4V3H21v18H3z")
    val ScrewThread: ImageVector by icon("screwthread", "s M7 21V3h10v18z", "s M7 8.6l10-3M7 13.4l10-3M7 18.2l10-3")
    val Screw: ImageVector by icon("screw", "f M4 16.4h16V21H4z", "s M8 16V3h8v13", "s M8 8l8-2.4M8 12.4l8-2.4")
    val HexNut: ImageVector by icon("hexnut", "s M7 3.6h10L21.8 12 17 20.4H7L2.2 12z", "s M12 7.8a4.2 4.2 0 1 0 0 8.4 4.2 4.2 0 1 0 0-8.4z")
    val Cog: ImageVector by icon("cog", "s M19.0 10.2L21.5 10.5L21.5 13.5L19.0 13.8L18.2 15.7L19.8 17.6L17.6 19.8L15.7 18.2L13.8 19.0L13.5 21.5L10.5 21.5L10.2 19.0L8.3 18.2L6.4 19.8L4.2 17.6L5.8 15.7L5.0 13.8L2.5 13.5L2.5 10.5L5.0 10.2L5.8 8.3L4.2 6.4L6.4 4.2L8.3 5.8L10.2 5.0L10.5 2.5L13.5 2.5L13.8 5.0L15.7 5.8L17.6 4.2L19.8 6.4L18.2 8.3z", "s M12 9.2a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 1 0 0-5.6z")
    val ScrewCap: ImageVector by icon("screwcap", "f M3.6 4h16.8v3.6H3.6z", "s M4.4 7.6V20h15.2V7.6", "s M8.2 11v5.6M12 11v5.6M15.8 11v5.6")
    val Line: ImageVector by icon("line", "s M5.6 18.4L18.4 5.6", "f M3 16h5v5H3z M16 3h5v5h-5z")
    val Rectangle: ImageVector by icon("rectangle", "s M5.4 6.4h13.2v11.2H5.4z", "f M3 15.2h4.8V20H3z M16.2 4H21v4.8h-4.8z")
    val Circle: ImageVector by icon("circle", "s M12 3.9a8.1 8.1 0 1 0 0 16.2 8.1 8.1 0 1 0 0-16.2z", "f M10 10h4v4h-4z")
    val Arc: ImageVector by icon("arc", "s M5.2 16.6a6.8 6.8 0 0 1 13.6 0", "f M2.8 15.2h4.8V20H2.8z M16.4 15.2h4.8V20h-4.8z")
    val Trim: ImageVector by icon("trim", "s M2.5 12h5.9 M15.6 12h5.9 M8.4 4v16 M15.6 4v16 M10.4 10.4l3.2 3.2 M13.6 10.4l-3.2 3.2")
    val Pointer: ImageVector by icon("pointer", "f M5 2.6l14.4 8.6-6.6 1.5L9.4 19.4z")
    val Thread: ImageVector by icon("thread", "f M6.6 2.6h10.8v4.2H6.6z M10.2 8h3.6v13h-3.6z", "s M8 10h8 M8 13.2h8 M8 16.4h8")
    val Hook: ImageVector by icon("hook", "s M12 3v5.4a5 5 0 1 1-5 5", "f M8.4 2.6h7.2v2.8H8.4z")
    val Parallel: ImageVector by icon("parallel", "s M5.6 20L12 4 M12 20l6.4-16")
    val Square: ImageVector by icon("square", "s M5 4v15.1h15 M5 14h5.1v5.1")
    val Equal: ImageVector by icon("equal", "s M4 9h16 M4 15h16")
    val Level: ImageVector by icon("level", "s M3 12h18", "f M3 9.4h2.4v5.2H3z M18.6 9.4H21v5.2h-2.4z")
    val Upright: ImageVector by icon("upright", "s M12 3v18", "f M9.4 3h5.2v2.4H9.4z M9.4 18.6h5.2V21H9.4z")
    val Touch: ImageVector by icon("touch", "s M12 5.4a6.6 6.6 0 1 0 0 13.2 6.6 6.6 0 1 0 0-13.2z", "f M12 9.4a2.6 2.6 0 1 0 0 5.2 2.6 2.6 0 1 0 0-5.2z")
    val Tangent: ImageVector by icon("tangent", "s M3 19.4h18 M12 5.6a6.9 6.9 0 1 0 0 13.8 6.9 6.9 0 1 0 0-13.8z")
    val Symmetry: ImageVector by icon("symmetry", "f M3 7.4h5.6v9.2H3z", "s M12 2.6V21.4 M16 8.3h4.1v7.4H16z")
    val Faces: ImageVector by icon("faces", "f M3 3h10.4v10.4H3z", "s M16 7.4h4.1v12.7H7.4V16")
    val Steps: ImageVector by icon("steps", "s M3 20.1h4.9v-4.4h4.4v-4.4h4.4V6.9h4.4")
    val Drawing: ImageVector by icon("drawing", "s M3.9 3.4h16.2v17.2H3.9z M12.6 16.4h7.5 M12.6 16.4v4.2 M7 13V7h6.4v6z M7 10h2.4")
    val Onplate: ImageVector by icon("onplate", "f M7.4 3h9.2v8.2H7.4z", "s M2.6 20.4h18.8l-3-5.6H5.6z")
    val Fit: ImageVector by icon("fit", "s M3.4 8.4v-5h5 M15.6 3.4h5v5 M20.6 15.6v5h-5 M8.4 20.6h-5v-5", "f M8.6 8.6h6.8v6.8H8.6z")
    val Seq: ImageVector by icon("seq", "f M3 3h7.4v7.4H3z", "s M13.9 13.9h6.2v6.2h-6.2z M13.4 6.7h5.4 M16 3.9l2.8 2.8L16 9.5")
    val Sizes: ImageVector by icon("sizes", "s M3.4 3v18 M20.6 3v18 M4 7.6h16 M7.4 4.8L4.6 7.6l2.8 2.8 M16.6 4.8l2.8 2.8-2.8 2.8", "f M7 13.4h10V21H7z")
    val View: ImageVector by icon("view", "s M12 20.4V11.6 M12 11.6L4.4 7.2 M12 11.6l7.6-4.4", "f M10.8 18.2h2.4l-1.2 3.4z M5.2 5.6L4 7.7 2 5.8z M18.8 5.6L20 7.7l2-1.9z")
    val Queue: ImageVector by icon("queue", "f M3 3.6h18v4.6H3z", "s M3.9 11.4h16.2v3.4H3.9z M3.9 17.6h16.2V21H3.9z")
    val Slots: ImageVector by icon("slots", "f M3 3h7.6v7.6H3z M13.4 13.4H21V21h-7.6z", "s M14.3 3.9h5.8v5.8h-5.8z M3.9 14.3h5.8v5.8H3.9z")
    val Many: ImageVector by icon("many", "s M3.6 6.4l2 2 3.8-4.2 M3.6 16.2l2 2 3.8-4.2 M12.8 6.6h7.8 M12.8 16.4h7.8")
    val Home: ImageVector by icon("home", "s M3.6 10.6L12 3.7l8.4 6.9v9.8H3.6z", "f M9.6 13.6h4.8v6.8H9.6z")
    // ordinary things
    val Undo: ImageVector by icon("undo", "l M9 14 4 9l5-5", "l M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5 5.5 5.5 0 0 1-5.5 5.5H11")
    val Redo: ImageVector by icon("redo", "l m15 14 5-5-5-5", "l M20 9H9.5A5.5 5.5 0 0 0 4 14.5 5.5 5.5 0 0 0 9.5 20H13")
    val Search: ImageVector by icon("search", "l m21 21-4.34-4.34", "l M3 11a8 8 0 1 0 16 0a8 8 0 1 0 -16 0z")
    val Gear: ImageVector by icon("gear", "l M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915", "l M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z")
    val Close: ImageVector by icon("close", "l M18 6 6 18", "l m6 6 12 12")
    val Check: ImageVector by icon("check", "l M20 6 9 17l-5-5")
    val Plus: ImageVector by icon("plus", "l M5 12h14", "l M12 5v14")
    val Minus: ImageVector by icon("minus", "l M5 12h14")
    val Right: ImageVector by icon("right", "l m9 18 6-6-6-6")
    val Left: ImageVector by icon("left", "l m15 18-6-6 6-6")
    val Up: ImageVector by icon("up", "l m18 15-6-6-6 6")
    val Down: ImageVector by icon("down", "l m6 9 6 6 6-6")
    val Menu: ImageVector by icon("menu", "l M4 5h16", "l M4 12h16", "l M4 19h16")
    val More: ImageVector by icon("more", "l M11 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z", "l M11 5a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z", "l M11 19a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z")
    val Info: ImageVector by icon("info", "l M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0z", "l M12 16v-4", "l M12 8h.01")
    val Warn: ImageVector by icon("warn", "l m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3", "l M12 9v4", "l M12 17h.01")
    val Bad: ImageVector by icon("bad", "l M12 16h.01", "l M12 8v4", "l M15.312 2a2 2 0 0 1 1.414.586l4.688 4.688A2 2 0 0 1 22 8.688v6.624a2 2 0 0 1-.586 1.414l-4.688 4.688a2 2 0 0 1-1.414.586H8.688a2 2 0 0 1-1.414-.586l-4.688-4.688A2 2 0 0 1 2 15.312V8.688a2 2 0 0 1 .586-1.414l4.688-4.688A2 2 0 0 1 8.688 2z")
    val Good: ImageVector by icon("good", "l M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0z", "l m16 9-5.5 5.5L8 12")
    val Failed: ImageVector by icon("failed", "l M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0z", "l m15 9-6 6", "l m9 9 6 6")
    val Help: ImageVector by icon("help", "l M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0z", "l M9 9.5a3 2.5 0 0 1 6 0c0 2-2 2-3 3.5", "l M12 17h.01")
    val Learn: ImageVector by icon("learn", "l M21.42 10.922a1 1 0 0 0-.019-1.838L12.83 5.18a2 2 0 0 0-1.66 0L2.6 9.08a1 1 0 0 0 0 1.832l8.57 3.908a2 2 0 0 0 1.66 0z", "l M22 10v6", "l M6 12.5V16a6 3 0 0 0 12 0v-3.5")
    val Plugins: ImageVector by icon("plugins", "l M15.39 4.39a1 1 0 0 0 1.68-.474 2.5 2.5 0 1 1 3.014 3.015 1 1 0 0 0-.474 1.68l1.683 1.682a2.414 2.414 0 0 1 0 3.414L19.61 15.39a1 1 0 0 1-1.68-.474 2.5 2.5 0 1 0-3.014 3.015 1 1 0 0 1 .474 1.68l-1.683 1.682a2.414 2.414 0 0 1-3.414 0L8.61 19.61a1 1 0 0 0-1.68.474 2.5 2.5 0 1 1-3.014-3.015 1 1 0 0 0 .474-1.68l-1.683-1.682a2.414 2.414 0 0 1 0-3.414L4.39 8.61a1 1 0 0 1 1.68.474 2.5 2.5 0 1 0 3.014-3.015 1 1 0 0 1-.474-1.68l1.683-1.682a2.414 2.414 0 0 1 3.414 0z")
    val Look: ImageVector by icon("look", "l M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0z", "l M12 18a6 6 0 0 0 0-12z")
    val Folder: ImageVector by icon("folder", "l m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2")
    val Save: ImageVector by icon("save", "l M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z", "l M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7", "l M7 3v4a1 1 0 0 0 1 1h7")
    val Share: ImageVector by icon("share", "l M15 5a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z", "l M3 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z", "l M15 19a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z", "l M8.59 13.51L15.42 17.49", "l M15.41 6.51L8.59 10.49")
    val Download: ImageVector by icon("download", "l M12 15V3", "l M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4", "l m7 10 5 5 5-5")
    val Upload: ImageVector by icon("upload", "l M12 3v12", "l m17 8-5-5-5 5", "l M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4")
    val Globe: ImageVector by icon("globe", "l M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0z", "l M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20", "l M2 12h20")
    val Out: ImageVector by icon("out", "l M15 3h6v6", "l M10 14 21 3", "l M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6")
    val Lock: ImageVector by icon("lock", "l M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-7a2 2 0 0 1 2 -2z", "l M7 11V7a5 5 0 0 1 10 0v4")
    val Unlock: ImageVector by icon("unlock", "l M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-7a2 2 0 0 1 2 -2z", "l M7 11V7a5 5 0 0 1 9.9-1")
    val Eye: ImageVector by icon("eye", "l M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0", "l M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z")
    val Hidden: ImageVector by icon("hidden", "l M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.8 10.8 0 0 1-1.444 2.49", "l M14.084 14.158a3 3 0 0 1-4.242-4.242", "l M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143", "l m2 2 20 20")
    val Trash: ImageVector by icon("trash", "l M10 11v6", "l M14 11v6", "l M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6", "l M3 6h18", "l M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2")
    val Pencil: ImageVector by icon("pencil", "l M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z", "l m15 5 4 4")
    val Play: ImageVector by icon("play", "l M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z")
    val Pause: ImageVector by icon("pause", "l M15 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-16a1 1 0 0 1 1 -1z", "l M6 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-16a1 1 0 0 1 1 -1z")
    val Stop: ImageVector by icon("stop", "l M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2z")
    val Camera: ImageVector by icon("camera", "l M13.997 4a2 2 0 0 1 1.76 1.05l.486.9A2 2 0 0 0 18.003 7H20a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h1.997a2 2 0 0 0 1.759-1.048l.489-.904A2 2 0 0 1 10.004 4z", "l M9 13a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z")
    val Wifi: ImageVector by icon("wifi", "l M12 20h.01", "l M2 8.82a15 15 0 0 1 20 0", "l M5 12.859a10 10 0 0 1 14 0", "l M8.5 16.429a5 5 0 0 1 7 0")
    val Usb: ImageVector by icon("usb", "l M9 7a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z", "l M3 20a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z", "l M4.7 19.3 19 5", "l m21 3-3 1 2 2Z", "l M9.26 7.68 5 12l2 5", "l m10 14 5 2 3.5-3.5", "l m18 12 1-1 1 1-1 1Z")
    val Thermo: ImageVector by icon("thermo", "l M14 4v10.54a4 4 0 1 1-4 0V4a2 2 0 0 1 4 0")
    val Fan: ImageVector by icon("fan", "l M10.827 16.379a6.082 6.082 0 0 1-8.618-7.002l5.412 1.45a6.082 6.082 0 0 1 7.002-8.618l-1.45 5.412a6.082 6.082 0 0 1 8.618 7.002l-5.412-1.45a6.082 6.082 0 0 1-7.002 8.618z", "l M12 12v.01")
    val Gauge: ImageVector by icon("gauge", "l m12 14 4-4", "l M3.34 19a10 10 0 1 1 17.32 0")
    val Timer: ImageVector by icon("timer", "l M10 2L14 2", "l M12 14L15 11", "l M4 14a8 8 0 1 0 16 0a8 8 0 1 0 -16 0z")
    val Weight: ImageVector by icon("weight", "l M9 5a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z", "l M6.5 8a2 2 0 0 0-1.905 1.46L2.1 18.5A2 2 0 0 0 4 21h16a2 2 0 0 0 1.925-2.54L19.4 9.5A2 2 0 0 0 17.48 8Z")
    val Coins: ImageVector by icon("coins", "l M13.744 17.736a6 6 0 1 1-7.48-7.48", "l M15 6h1v4", "l m6.134 14.768.866-.5 2 3.464", "l M10 8a6 6 0 1 0 12 0a6 6 0 1 0 -12 0z")
    val Drop: ImageVector by icon("drop", "l M12 22a7 7 0 0 0 7-7c0-2-1-3.9-3-5.5s-3.5-4-4-6.5c-.5 2.5-2 4.9-4 6.5S5 13 5 15a7 7 0 0 0 7 7")
    val Brush: ImageVector by icon("brush", "l m14.622 17.897-10.68-2.913", "l M18.376 2.622a1 1 0 1 1 3.002 3.002L17.36 9.643a.5.5 0 0 0 0 .707l.944.944a2.41 2.41 0 0 1 0 3.408l-.944.944a.5.5 0 0 1-.707 0L8.354 7.348a.5.5 0 0 1 0-.707l.944-.944a2.41 2.41 0 0 1 3.408 0l.944.944a.5.5 0 0 0 .707 0z", "l M9 8c-1.804 2.71-3.97 3.46-6.583 3.948a.507.507 0 0 0-.302.819l7.32 8.883a1 1 0 0 0 1.185.204C12.735 20.405 16 16.792 16 15")
    val Crosshair: ImageVector by icon("crosshair", "l M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0z", "l M22 12L18 12", "l M6 12L2 12", "l M12 6L12 2", "l M12 22L12 18")
    val Braces: ImageVector by icon("braces", "l M8 3H7a2 2 0 0 0-2 2v5a2 2 0 0 1-2 2 2 2 0 0 1 2 2v5c0 1.1.9 2 2 2h1", "l M16 21h1a2 2 0 0 0 2-2v-5c0-1.1.9-2 2-2a2 2 0 0 1-2-2V5a2 2 0 0 0-2-2h-1")
    val Terminal: ImageVector by icon("terminal", "l M12 19h8", "l m4 17 6-6-6-6")
    val Text: ImageVector by icon("text", "l M12 4v16", "l M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2", "l M9 20h6")
    val Package: ImageVector by icon("package", "l M11 21.73a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73z", "l M12 22V12", "l M3.29 7L12 12L20.71 7", "l m7.5 4.27 9 5.15")
    val Magnet: ImageVector by icon("magnet", "l m12 15 4 4", "l M2.352 10.648a1.205 1.205 0 0 0 0 1.704l2.296 2.296a1.205 1.205 0 0 0 1.704 0l6.029-6.029a1 1 0 1 1 3 3l-6.029 6.029a1.205 1.205 0 0 0 0 1.704l2.296 2.296a1.205 1.205 0 0 0 1.704 0l6.365-6.367A1 1 0 0 0 8.716 4.282z", "l m5 8 4 4")
    val History: ImageVector by icon("history", "l M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8", "l M3 3v5h5", "l M12 7v5l4 2")
    val Star: ImageVector by icon("star", "l M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.12 2.12 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.12 2.12 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.12 2.12 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.12 2.12 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.12 2.12 0 0 0 1.597-1.16z")
    val Filter: ImageVector by icon("filter", "l M2 5h20", "l M6 12h12", "l M9 19h6")
    val Sun: ImageVector by icon("sun", "l M8 12a4 4 0 1 0 8 0a4 4 0 1 0 -8 0z", "l M12 2v2", "l M12 20v2", "l m4.93 4.93 1.41 1.41", "l m17.66 17.66 1.41 1.41", "l M2 12h2", "l M20 12h2", "l m6.34 17.66-1.41 1.41", "l m19.07 4.93-1.41 1.41")
    val Moon: ImageVector by icon("moon", "l M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401")
    val Monitor: ImageVector by icon("monitor", "l M4 3h16a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2z", "l M8 21L16 21", "l M12 17L12 21")
    val Refresh: ImageVector by icon("refresh", "l M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8", "l M21 3v5h-5", "l M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16", "l M8 16H3v5")
    val Back: ImageVector by icon("back", "l m12 19-7-7 7-7", "l M19 12H5")
    val Go: ImageVector by icon("go", "l M5 12h14", "l m12 5 7 7-7 7")
    val Keyboard: ImageVector by icon("keyboard", "l M10 8h.01", "l M12 12h.01", "l M14 8h.01", "l M16 12h.01", "l M18 8h.01", "l M6 8h.01", "l M7 16h10", "l M8 12h.01", "l M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2z")
    val Grip: ImageVector by icon("grip", "l M8 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z", "l M8 5a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z", "l M8 19a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z", "l M14 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z", "l M14 5a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z", "l M14 19a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z")
    val Bolt: ImageVector by icon("bolt", "l M15.914 4a1.5 1.5 0 0 0-2.474-1.561l-9 9A1.5 1.5 0 0 0 5.5 14h4.002a.5.5 0 0 1 .471.666L8.086 20a1.5 1.5 0 0 0 2.475 1.56l9-9A1.5 1.5 0 0 0 18.5 10h-3.997a.5.5 0 0 1-.472-.667z")
    val Shield: ImageVector by icon("shield", "l M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z", "l m9 12 2 2 4-4")
    val File: ImageVector by icon("file", "l M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z", "l M14 2v5a1 1 0 0 0 1 1h5")
    val Newfile: ImageVector by icon("newfile", "l M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z", "l M14 2v5a1 1 0 0 0 1 1h5", "l M9 15h6", "l M12 18v-6")
    val Bulb: ImageVector by icon("bulb", "l M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5", "l M9 18h6", "l M10 22h4")
    val Reset: ImageVector by icon("reset", "l M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8", "l M3 3v5h5")
    val Key: ImageVector by icon("key", "l M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z", "l M16 7.5a0.5 0.5 0 1 0 1 0a0.5 0.5 0 1 0 -1 0z")
    val Ruler: ImageVector by icon("ruler", "l M21.3 15.3a2.4 2.4 0 0 1 0 3.4l-2.6 2.6a2.4 2.4 0 0 1-3.4 0L2.7 8.7a2.41 2.41 0 0 1 0-3.4l2.6-2.6a2.41 2.41 0 0 1 3.4 0Z", "l m14.5 12.5 2-2", "l m11.5 9.5 2-2", "l m8.5 6.5 2-2", "l m17.5 15.5 2-2")

    /** all of them, for the overview picture and the tests */
    val all: Map<String, () -> ImageVector> = mapOf(
        "layers" to { Layers },
        "wall" to { Wall },
        "surface" to { Surface },
        "infill" to { Infill },
        "supports" to { Supports },
        "brim" to { Brim },
        "raft" to { Raft },
        "skirt" to { Skirt },
        "seam" to { Seam },
        "ironing" to { Ironing },
        "tower" to { Tower },
        "nozzle" to { Nozzle },
        "bed" to { Bed },
        "spool" to { Spool },
        "overhang" to { Overhang },
        "layflat" to { Layflat },
        "turn" to { Turn },
        "size" to { Size },
        "move" to { Move },
        "copies" to { Copies },
        "cut" to { Cut },
        "arrange" to { Arrange },
        "split" to { Split },
        "combine" to { Combine },
        "subtract" to { Subtract },
        "measure" to { Measure },
        "modifier" to { Modifier },
        "vase" to { Vase },
        "fuzzy" to { Fuzzy },
        "printer" to { Printer },
        "printeropen" to { Printeropen },
        "slice" to { Slice },
        "preview" to { Preview },
        "sketch" to { Sketch },
        "pull" to { Pull },
        "round" to { Round },
        "chamfer" to { Chamfer },
        "hole" to { Hole },
        "pattern" to { Pattern },
        "mirror" to { Mirror },
        "box" to { Box },
        "cylinder" to { Cylinder },
        "ball" to { Ball },
        "cone" to { Cone },
        "tube" to { Tube },
        "compare" to { Compare }, "roundedge" to { RoundEdge }, "beveledge" to { BevelEdge }, "hollow" to { Hollow }, "screwthread" to { ScrewThread }, "screw" to { Screw }, "hexnut" to { HexNut }, "screwcap" to { ScrewCap }, "cog" to { Cog },
        "wedge" to { Wedge },
        "line" to { Line },
        "rectangle" to { Rectangle },
        "circle" to { Circle },
        "arc" to { Arc },
        "trim" to { Trim },
        "pointer" to { Pointer },
        "thread" to { Thread },
        "hook" to { Hook },
        "parallel" to { Parallel },
        "square" to { Square },
        "equal" to { Equal },
        "level" to { Level },
        "upright" to { Upright },
        "touch" to { Touch },
        "tangent" to { Tangent },
        "symmetry" to { Symmetry },
        "faces" to { Faces },
        "steps" to { Steps },
        "drawing" to { Drawing },
        "onplate" to { Onplate },
        "fit" to { Fit },
        "seq" to { Seq },
        "sizes" to { Sizes },
        "view" to { View },
        "queue" to { Queue },
        "slots" to { Slots },
        "undo" to { Undo },
        "redo" to { Redo },
        "search" to { Search },
        "gear" to { Gear },
        "close" to { Close },
        "check" to { Check },
        "plus" to { Plus },
        "minus" to { Minus },
        "right" to { Right },
        "left" to { Left },
        "up" to { Up },
        "down" to { Down },
        "menu" to { Menu },
        "more" to { More },
        "info" to { Info },
        "warn" to { Warn },
        "bad" to { Bad },
        "good" to { Good }, "failed" to { Failed },
        "help" to { Help },
        "learn" to { Learn },
        "plugins" to { Plugins },
        "look" to { Look },
        "folder" to { Folder },
        "save" to { Save },
        "share" to { Share },
        "download" to { Download },
        "upload" to { Upload },
        "globe" to { Globe },
        "out" to { Out },
        "lock" to { Lock },
        "unlock" to { Unlock },
        "eye" to { Eye },
        "hidden" to { Hidden },
        "trash" to { Trash },
        "pencil" to { Pencil },
        "play" to { Play },
        "pause" to { Pause },
        "stop" to { Stop },
        "camera" to { Camera },
        "wifi" to { Wifi },
        "usb" to { Usb },
        "thermo" to { Thermo },
        "fan" to { Fan },
        "gauge" to { Gauge },
        "timer" to { Timer },
        "weight" to { Weight },
        "coins" to { Coins },
        "drop" to { Drop },
        "brush" to { Brush },
        "crosshair" to { Crosshair },
        "braces" to { Braces },
        "terminal" to { Terminal },
        "text" to { Text },
        "package" to { Package },
        "magnet" to { Magnet },
        "history" to { History },
        "star" to { Star },
        "filter" to { Filter },
        "sun" to { Sun },
        "moon" to { Moon },
        "monitor" to { Monitor },
        "refresh" to { Refresh },
        "back" to { Back },
        "go" to { Go },
        "keyboard" to { Keyboard },
        "grip" to { Grip },
        "bolt" to { Bolt },
        "shield" to { Shield },
        "file" to { File },
        "newfile" to { Newfile },
        "bulb" to { Bulb },
        "reset" to { Reset },
        "key" to { Key },
        "ruler" to { Ruler },
    )
}
