package com.universalsim.extender

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntSize
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/** Where Remote control's picture goes as the keyboard opens (RemotePlacement.kt). */
class RemotePlacementTest {
    private val aspect = 1.5f
    private val full = IntSize(900, 1800)
    private val small = IntSize(900, 900)

    private fun RemotePlacement.show(f: Rect, zoomIn: Boolean = false) = showing(f, aspect, zoomIn, 24f, 50f)
    private fun RemotePlacement.middleOf(f: Rect): Offset {
        val fit = RemotePlacement.fitted(aspect, area)
        return Offset(
            area.width / 2f + (f.center.x - 0.5f) * fit.width * scale + offset.x,
            area.height / 2f + (f.center.y - 0.5f) * fit.height * scale + offset.y,
        )
    }

    @Test fun `the bottom edge of a zoomed picture stays on the bar and comes back`() {
        val at = RemotePlacement(full, 4f, Offset(100f, 150f))
        // Bottom edge of the area, as a distance down the picture, is unchanged.
        assertEquals(Offset(100f, -300f), at.offsetIn(small, aspect, true))
        assertEquals(at.offset, at.offsetIn(full, aspect, false))
    }

    @Test fun `a picture that fits stands on the keys`() {
        assertEquals(150f, RemotePlacement(full).offsetIn(small, aspect, true).y, 0.01f)
    }

    @Test fun `a field in sight moves nothing`() {
        val p = RemotePlacement(small, 3f, headroom = 100f)
        assertSame(p, p.show(Rect(0.45f, 0.45f, 0.55f, 0.55f)))
    }

    @Test fun `a hidden field comes into sight at the same zoom`() {
        val f = Rect(0.8f, 0.1f, 0.9f, 0.12f)
        val p = RemotePlacement(small, 3f, headroom = 100f).show(f)
        assertEquals(3f, p.scale, 0f)
        val m = p.middleOf(f)
        assertTrue("$m", m.x in 24f..876f && m.y in 100f..876f)
        assertSame(p, p.show(f))
    }

    @Test fun `all of a wide field at the top edge shows, clear of the top bar`() {
        val f = Rect(0.75f, 0f, 0.98f, 0.04f)
        val p = RemotePlacement(small, 3f, headroom = 100f).show(f)
        val m = p.middleOf(f)
        assertTrue("$m", m.x + 0.23f * 900 * 3 / 2 <= 876.5f && m.x - 0.23f * 900 * 3 / 2 >= 23.5f)
        assertTrue("$m", m.y - 0.04f * 600 * 3 / 2 >= 99.5f)
        assertEquals("kept as the area is worked out again", p.offset, p.offsetIn(small, aspect, true))
    }

    @Test fun `an unzoomed picture zooms in only when asked`() {
        val f = Rect(0.4f, 0.85f, 0.6f, 0.88f)
        val flat = RemotePlacement(small, 1f, Offset(0f, 150f))
        assertEquals(1f, flat.show(f).scale, 0f)
        assertEquals(50f / (0.03f * 600f), flat.show(f, zoomIn = true).scale, 0.01f)
    }

    @Test fun `the field's place is read from the computer's message`() {
        assertEquals(Rect(0f, 1f, 1f, 2f), ExtenderSession.parseFocus(byteArrayOf(0, 0, -1, -1, -1, -1, -1, -1)))
        assertNull(ExtenderSession.parseFocus(ByteArray(8)))
        assertNull(ExtenderSession.parseFocus(null))
    }
}
