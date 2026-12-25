package com.universalsim.extender

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PastedTextTest {
    @Test
    fun `lines are kept or joined`() {
        val text = PastedText("one\r\ntwo\n\nthree\n")
        assertEquals(listOf("one", "two", "", "three"), text.lines)
        assertEquals(listOf("one", null, "two", null, null, "three"), text.pieces(enter = true))
        assertEquals("one two  three", text.pieces(enter = false).joinToString(""))
        assertFalse(text.pieces(enter = false).contains(null))
    }

    @Test
    fun `long text goes in pieces a Mac takes whole`() {
        val address = "https://opensource.unisim.co.uk/screens/connect"
        val pieces = PastedText(address).pieces(enter = true).map { it!! }
        assertEquals(address, pieces.joinToString(""))
        assertTrue(pieces.all { it.length <= 20 })
    }

    @Test
    fun `an emoji or an accent is never cut in two`() {
        val family = "\uD83D\uDC69\u200D\uD83D\uDC67\u200D\uD83D\uDC66" // eight units
        for (before in 0..16) {
            val text = "x".repeat(before) + family + "e\u0301" + "y".repeat(20)
            val pieces = PastedText(text).pieces(enter = true).map { it!! }
            assertEquals(text, pieces.joinToString(""))
            assertEquals(1, pieces.count { family in it })
            assertEquals(1, pieces.count { "e\u0301" in it })
        }
    }

    @Test
    fun `nothing to paste, and too much`() {
        assertTrue(PastedText("\n\n").isEmpty)
        assertFalse(PastedText(" ").isEmpty)
        assertTrue(PastedText("x".repeat(PastedText.MAX_LENGTH + 1)).tooLong)
    }
}
