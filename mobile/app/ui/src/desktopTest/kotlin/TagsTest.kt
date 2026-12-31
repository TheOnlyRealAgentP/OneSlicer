import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import bench.parts.clear
import bench.screens.apart
import kotlin.math.abs
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertTrue

/** Size tags over the picture never lie on each other, and working that out always comes to an end. (It did not, in 0.9.) */
class TagsTest {
    @Test fun tagsKeepApart() {
        val r = Random(7)
        repeat(200_000) {
            val scale = listOf(1f, 1.5f, 1.75f, 2.625f).random(r); val wide = 84f * scale; val high = 32f * scale
            val at = List(r.nextInt(2, 8)) { Offset(400f + r.nextFloat() * 60f, 300f + r.nextFloat() * 200f) }
            val out = apart(at, wide, high)
            assertTrue(out.size == at.size)
            for (i in out.indices) for (k in 0 until i) assertTrue(abs(out[i].x - out[k].x) >= wide || abs(out[i].y - out[k].y) >= high - 0.51f, "$at at $scale")
        }
    }

    /** The bar over what is selected keeps off the tags: it goes up, else aside, or stays where it was when there is no room. */
    @Test fun theBarKeepsOffTheTags() {
        val r = Random(8); var up = 0; var aside = 0; var stayed = 0
        repeat(200_000) {
            val room = Rect(0f, r.nextFloat() * 200f, 1080f, 1200f)
            val bar = Rect(Offset(r.nextFloat() * 380f, room.top + r.nextFloat() * 700f), Size(300f + r.nextFloat() * 400f, 120f))
            val off = List(r.nextInt(0, 8)) { Rect(Offset(r.nextFloat() * 860f, r.nextFloat() * 900f), Size(220f, 84f)) }
            fun free(at: Offset) = off.none { it.overlaps(Rect(at, bar.size)) }
            val to = clear(bar, off, room)
            assertTrue(to.y <= bar.top && to.y >= room.top && to.x >= 0f && to.x + bar.width <= 1081f && (free(to) || to == bar.topLeft), "$off, $bar: $to")
            if (free(bar.topLeft)) assertTrue(to == bar.topLeft) else if (to == bar.topLeft) stayed++ else if (to.x == bar.left) up++ else aside++
        }
        assertTrue(up > 1000 && aside > 1000 && stayed > 100, "$up, $aside, $stayed")
    }
}
