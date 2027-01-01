// SoftBlur.kt

package com.mochyy.mochymusic.ui.utils

import android.graphics.Bitmap
import coil3.size.Size
import coil3.transform.Transformation
import kotlin.math.roundToInt

// a small heavily blurred copy of an image for backdrops that go soft as you scroll, made once on coil's worker thread and kept in its memory cache so a screen only has to crossfade to it, a live blur gets recomputed on every frame its radius changes which is every frame of a scroll, it also works below android 12 where render effect doesn't exist, and the copy is only the width in px wide and drawn back at full size the bilinear upscale smooths it out
class SoftBlurTransformation(
    private val width: Int = 96,
    private val radius: Int = 2,
) : Transformation() {

    override val cacheKey: String = "soft_blur-$width-$radius"

    override suspend fun transform(input: Bitmap, size: Size): Bitmap {
        val height = (input.height * width / input.width.toFloat()).roundToInt().coerceAtLeast(1)
        val scaled = Bitmap.createScaledBitmap(input, width, height, true)
        val pixels = IntArray(width * height)
        scaled.getPixels(pixels, 0, width, 0, 0, width, height)
        if (scaled !== input) scaled.recycle()

        com.mochyy.mochymusic.VisualNative.blur(pixels, width, height, radius)
        return Bitmap.createBitmap(pixels, width, height, Bitmap.Config.ARGB_8888)
    }

    override fun equals(other: Any?): Boolean =
        other is SoftBlurTransformation && other.width == width && other.radius == radius

    override fun hashCode(): Int = 31 * width + radius
}
