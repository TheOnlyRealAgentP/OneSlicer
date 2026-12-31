package bench.model

import bench.parts.Draw

/**
 * Drawings for settings that only Pro shows. [value]: what is drawn when the number itself says nothing in a picture (an
 * acceleration, a percentage); [words]: the engine's words in the order of the drawing's choices.
 */
class Also(val draw: Draw, val value: Float? = null, val words: List<String> = emptyList(), val choice: Int? = null)
// the list itself: MiddleTable.kt, made from lookkit/src/middle.rs
