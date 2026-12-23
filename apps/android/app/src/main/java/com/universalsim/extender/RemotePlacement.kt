package com.universalsim.extender

import androidx.compose.animation.core.Animatable
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.unit.IntSize

/**
 * Where Remote control's picture sits: fitted into [area], scaled about the
 * area's centre, then moved by [offset]. Matches the iPhone's `RemotePlacement`.
 */
internal data class RemotePlacement(
    val area: IntSize = IntSize.Zero,
    val scale: Float = 1f,
    val offset: Offset = Offset.Zero,
    /** What the top bar covers: a zoomed picture may come down clear of it. */
    val headroom: Float = 0f,
) {
    /**
     * The offset in another area: the same part of a zoomed picture stays at the
     * bottom edge, so it slides up and down with the bar. One that fits stays
     * where it is until the keys reach it, then stands on them.
     */
    fun offsetIn(now: IntSize, aspect: Float, typing: Boolean): Offset {
        val was = fitted(aspect, area)
        val fit = fitted(aspect, now)
        if (was.height <= 0f) return Offset.Zero
        val k = fit.height / was.height
        val over = (fit.height * scale - now.height) / 2f
        if (typing && over <= 0f) {
            val top = (area.height - was.height * scale) / 2f + offset.y
            return Offset(clamp(offset * k, scale, fit, now, true, headroom).x, (top + over).coerceIn(over, -over))
        }
        val y = now.height / 2f - (area.height / 2f - offset.y) * k
        return clamp(Offset(offset.x * k, y), scale, fit, now, typing, headroom)
    }

    /**
     * This placement moved so [field] (0..1 of the picture) is in sight while
     * typing: only when it isn't, and only as far as it takes. The zoom is kept,
     * except that with [zoomIn] an unzoomed picture comes up to a readable size,
     * a line of text about [line] tall. All of the field, if it fits, clear of
     * the top bar and [edge] from the sides. Matches the iPhone's `showField`.
     */
    fun showing(field: Rect, aspect: Float, zoomIn: Boolean, edge: Float, line: Float): RemotePlacement {
        val fit = fitted(aspect, area)
        // The field's middle, from the picture's middle, before any zoom.
        val mid = Offset((field.center.x - 0.5f) * fit.width, (field.center.y - 0.5f) * fit.height)
        val centre = Offset(area.width / 2f, area.height / 2f)
        val at = centre + mid * scale + offset
        var s = scale
        if (zoomIn && scale <= 1.01f) {
            s = minOf(line / maxOf(field.height * fit.height, 1f), area.width * 0.9f / maxOf(field.width * fit.width, 1f))
                .coerceIn(1.5f, 4f)
        }
        // Out of sight along one axis: a little further in than the edge, so the
        // next few letters or the next line don't move it again.
        fun into(v: Float, length: Float, from: Float, to: Float, more: Float): Float {
            val half = minOf(length * s, to - from) / 2f
            val lo = from + half
            val hi = maxOf(lo, to - half)
            if (s == scale && v in lo - 0.5f..hi + 0.5f) return v
            val inset = minOf(more, (hi - lo) / 3f)
            return v.coerceIn(lo + inset, hi - inset)
        }
        val want = Offset(
            into(at.x, field.width * fit.width, edge, maxOf(edge, area.width - edge), edge * 2),
            into(at.y, field.height * fit.height, headroom, maxOf(headroom, area.height - edge), edge),
        )
        if (s == scale && want == at) return this
        return copy(scale = s, offset = clamp(want - centre - mid * s, s, fit, area, true, headroom))
    }

    companion object {
        /** The picture's size at 1×. */
        fun fitted(aspect: Float, area: IntSize): Size = when {
            area.height <= 0 || aspect <= 0f -> Size(area.width.toFloat(), area.height.toFloat())
            area.width.toFloat() / area.height > aspect -> Size(area.height * aspect, area.height.toFloat())
            else -> Size(area.width.toFloat(), area.width / aspect)
        }

        /**
         * Never pan past the picture's own edge, but for [headroom] at the top. Along an axis it doesn't fill it
         * is centred, except that while typing it stands on the keys.
         */
        fun clamp(o: Offset, scale: Float, fitted: Size, area: IntSize, typing: Boolean, headroom: Float): Offset {
            val overX = (fitted.width * scale - area.width) / 2f
            val overY = (fitted.height * scale - area.height) / 2f
            return Offset(
                if (overX > 0f) o.x.coerceIn(-overX, overX) else 0f,
                if (overY > 0f) o.y.coerceIn(-overY, overY + headroom) else if (typing) -overY else 0f,
            )
        }
    }
}

/** The picture going from one placement to another; [progress] runs 0 to 1. */
internal class RemoteMove(val from: RemotePlacement, val to: RemotePlacement) {
    val progress = Animatable(if (from == to) 1f else 0f)

    val scale: Float get() = from.scale + (to.scale - from.scale) * progress.value

    /** Both ends follow the area as the keyboard slides, so the two moves are one. */
    fun offsetIn(area: IntSize, aspect: Float, typing: Boolean): Offset =
        lerp(from.offsetIn(area, aspect, typing), to.offsetIn(area, aspect, typing), progress.value)
}
