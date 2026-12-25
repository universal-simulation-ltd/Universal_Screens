package com.universalsim.extender

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TalkTimerTest {
    private val minute = TalkTimer.MINUTE

    @Test
    fun `it goes by the clock, and pausing keeps what is left`() {
        val fresh = TalkTimer(10)
        assertTrue(fresh.fresh)
        val running = fresh.started(1_000)
        assertEquals(10 * minute, running.left(1_000))
        assertEquals(7 * minute, running.left(1_000 + 3 * minute))
        assertEquals(running, running.started(5_000))
        val paused = running.paused(1_000 + 3 * minute)
        assertFalse(paused.running)
        assertEquals(7 * minute, paused.left(99 * minute))
        assertEquals(6 * minute, paused.started(20 * minute).left(21 * minute))
        assertEquals(fresh, paused.reset())
    }

    @Test
    fun `it buzzes at five minutes, one minute and the end`() {
        val t = TalkTimer(10)
        assertEquals(1, t.buzzes(5 * minute + 100, 5 * minute - 100))
        assertEquals(2, t.buzzes(minute + 100, minute))
        assertEquals(3, t.buzzes(100, -100))
        assertEquals(0, t.buzzes(4 * minute, 3 * minute))
        assertEquals(0, t.buzzes(-100, -300))
        // Several passed while the app was away: only the last one matters.
        assertEquals(3, t.buzzes(9 * minute, -minute))
        // A five-minute talk starts at the mark; it does not reach it.
        assertEquals(0, TalkTimer(5).buzzes(5 * minute, 5 * minute - 200))
    }

    @Test
    fun `the time reads as a clock`() {
        assertEquals("20:00", TalkTimer.text(20 * minute))
        assertEquals("20:00", TalkTimer.text(20 * minute - 1))
        assertEquals("19:59", TalkTimer.text(20 * minute - 1000))
        assertEquals("1:05:00", TalkTimer.text(65 * minute))
        assertEquals("0:00", TalkTimer.text(0))
        assertEquals("0:00", TalkTimer.text(-500))
        assertEquals("+0:12", TalkTimer.text(-12_000))
    }
}
