package android.view

import java.awt.event.KeyEvent as Awt

/** A key, with Android's numbers. */
class KeyEvent(val action: Int, val keyCode: Int, val metaState: Int, private val char: Int, val repeatCount: Int = 0) {
    val isCtrlPressed get() = metaState and META_CTRL_ON != 0
    val isShiftPressed get() = metaState and META_SHIFT_ON != 0
    val isAltPressed get() = metaState and META_ALT_ON != 0
    val isMetaPressed get() = metaState and META_META_ON != 0
    val unicodeChar get() = char
    fun getUnicodeChar(meta: Int) = char

    companion object {
        const val ACTION_DOWN = 0; const val ACTION_UP = 1
        const val META_SHIFT_ON = 1; const val META_ALT_ON = 2; const val META_CTRL_ON = 0x1000; const val META_META_ON = 0x10000; const val META_CAPS_LOCK_ON = 0x100000
        const val META_SHIFT_MASK = 0xC1; const val META_ALT_MASK = 0x32; const val META_CTRL_MASK = 0x7000; const val META_META_MASK = 0x70000
        const val KEYCODE_UNKNOWN = 0
        const val KEYCODE_0 = 7
        const val KEYCODE_9 = 16
        const val KEYCODE_DPAD_UP = 19
        const val KEYCODE_DPAD_DOWN = 20
        const val KEYCODE_DPAD_LEFT = 21
        const val KEYCODE_DPAD_RIGHT = 22
        const val KEYCODE_A = 29
        const val KEYCODE_Z = 54
        const val KEYCODE_SHIFT_LEFT = 59
        const val KEYCODE_SHIFT_RIGHT = 60
        const val KEYCODE_TAB = 61
        const val KEYCODE_SPACE = 62
        const val KEYCODE_ENTER = 66
        const val KEYCODE_DEL = 67
        const val KEYCODE_PAGE_UP = 92
        const val KEYCODE_PAGE_DOWN = 93
        const val KEYCODE_ESCAPE = 111
        const val KEYCODE_FORWARD_DEL = 112
        const val KEYCODE_CTRL_LEFT = 113
        const val KEYCODE_CTRL_RIGHT = 114
        const val KEYCODE_MOVE_HOME = 122
        const val KEYCODE_MOVE_END = 123
        const val KEYCODE_INSERT = 124
        const val KEYCODE_F1 = 131
        const val KEYCODE_F12 = 142
        const val KEYCODE_NUMPAD_0 = 144
        const val KEYCODE_NUMPAD_9 = 153
        const val KEYCODE_NUMPAD_DIVIDE = 154
        const val KEYCODE_NUMPAD_MULTIPLY = 155
        const val KEYCODE_NUMPAD_SUBTRACT = 156
        const val KEYCODE_NUMPAD_ADD = 157
        const val KEYCODE_NUMPAD_DOT = 158
        const val KEYCODE_NUMPAD_ENTER = 160

        private val map: Map<Int, Int> = buildMap {
            for (i in 0..25) put(Awt.VK_A + i, KEYCODE_A + i)
            for (i in 0..9) { put(Awt.VK_0 + i, KEYCODE_0 + i); put(Awt.VK_NUMPAD0 + i, KEYCODE_NUMPAD_0 + i) }
            for (i in 0..11) put(Awt.VK_F1 + i, KEYCODE_F1 + i)
            putAll(listOf(Awt.VK_UP to KEYCODE_DPAD_UP, Awt.VK_DOWN to KEYCODE_DPAD_DOWN, Awt.VK_LEFT to KEYCODE_DPAD_LEFT, Awt.VK_RIGHT to KEYCODE_DPAD_RIGHT,
                Awt.VK_KP_UP to KEYCODE_DPAD_UP, Awt.VK_KP_DOWN to KEYCODE_DPAD_DOWN, Awt.VK_KP_LEFT to KEYCODE_DPAD_LEFT, Awt.VK_KP_RIGHT to KEYCODE_DPAD_RIGHT,
                Awt.VK_TAB to KEYCODE_TAB, Awt.VK_SPACE to KEYCODE_SPACE, Awt.VK_BACK_SPACE to KEYCODE_DEL, Awt.VK_DELETE to KEYCODE_FORWARD_DEL, Awt.VK_ESCAPE to KEYCODE_ESCAPE,
                Awt.VK_PAGE_UP to KEYCODE_PAGE_UP, Awt.VK_PAGE_DOWN to KEYCODE_PAGE_DOWN, Awt.VK_HOME to KEYCODE_MOVE_HOME, Awt.VK_END to KEYCODE_MOVE_END, Awt.VK_INSERT to KEYCODE_INSERT,
                Awt.VK_ADD to KEYCODE_NUMPAD_ADD, Awt.VK_SUBTRACT to KEYCODE_NUMPAD_SUBTRACT, Awt.VK_MULTIPLY to KEYCODE_NUMPAD_MULTIPLY, Awt.VK_DIVIDE to KEYCODE_NUMPAD_DIVIDE, Awt.VK_DECIMAL to KEYCODE_NUMPAD_DOT))
        }

        fun from(e: Awt, again: Boolean = false): KeyEvent {
            val right = e.keyLocation == Awt.KEY_LOCATION_RIGHT
            val code = when (e.keyCode) {
                Awt.VK_ENTER -> if (e.keyLocation == Awt.KEY_LOCATION_NUMPAD) KEYCODE_NUMPAD_ENTER else KEYCODE_ENTER
                Awt.VK_SHIFT -> if (right) KEYCODE_SHIFT_RIGHT else KEYCODE_SHIFT_LEFT
                Awt.VK_CONTROL -> if (right) KEYCODE_CTRL_RIGHT else KEYCODE_CTRL_LEFT
                else -> map[e.keyCode] ?: KEYCODE_UNKNOWN
            }
            val m = (if (e.isShiftDown) META_SHIFT_ON else 0) or (if (e.isControlDown) META_CTRL_ON else 0) or (if (e.isAltDown) META_ALT_ON else 0) or (if (e.isMetaDown) META_META_ON else 0)
            // with Ctrl held Java gives control characters: the key itself then
            val c = if (e.keyChar == Awt.CHAR_UNDEFINED) 0 else if (e.keyChar.code < 32) (if (e.keyCode in 33..126) e.keyCode else 0) else e.keyChar.code
            return KeyEvent(if (e.id == Awt.KEY_RELEASED) ACTION_UP else ACTION_DOWN, code, m, c, if (again) 1 else 0)
        }
    }
}
