package com.mochyy.mochymusic.ui.screens.setup.onboarding

import android.content.res.Resources
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.datastore.preferences.core.stringPreferencesKey
import com.mochyy.mochymusic.R
import com.mochyy.mochymusic.utils.rememberPreference
import kotlin.math.sin

internal val VipThemeKey = stringPreferencesKey("vipCardArt")

// Precomputed palette lookup from each bundled image's RGB histogram. Keep the dark
// shades for surfaces and the high-luminance swatches for labels on the left.
internal enum class VipTheme(
    val art: Int, val base: Int, val surface: Int, val accent: Int,
    val secondary: Int, val title: Int, val muted: Int, val strip: Int,
) {
    Neon(R.drawable.vip_neon, 0xFF060216.toInt(), 0xFF271548.toInt(), 0xFF87F8FB.toInt(),
        0xFFF8C7FB.toInt(), 0xFFF9F9FC.toInt(), 0xFFE7D7FA.toInt(), 0xE513072A.toInt()),
    Storm(R.drawable.vip_storm, 0xFF000B15.toInt(), 0xFF0A2435.toInt(), 0xFFF5C857.toInt(),
        0xFFF89726.toInt(), 0xFFF5E7C6.toInt(), 0xFFE6C897.toInt(), 0xE5071824.toInt()),
    Koi(R.drawable.vip_koi, 0xFF070201.toInt(), 0xFF360909.toInt(), 0xFFF7A589.toInt(),
        0xFFD71717.toInt(), 0xFFFBC9B4.toInt(), 0xFFF9BAA4.toInt(), 0xE5260908.toInt()),
    Aurora(R.drawable.vip_aurora, 0xFF00080B.toInt(), 0xFF043636.toInt(), 0xFF86FDA8.toInt(),
        0xFF064746.toInt(), 0xFFFCF8D6.toInt(), 0xFFE7D8A6.toInt(), 0xE5011416.toInt());

    companion object {
        fun from(key: String?) = entries.firstOrNull { it.name == key } ?: Neon
    }
}

@Composable
internal fun currentVipTheme(): VipTheme {
    val key by rememberPreference(VipThemeKey, VipTheme.Neon.name)
    return VipTheme.from(key)
}

// The same moving edge for the in-app strip and the widget's still frame.
internal class VipWave(resources: Resources, private val tint: Int) {
    private val signature = resources.getDrawable(R.drawable.nav_huyho, null).mutate().apply {
        setTint(tint)
        setBounds(0, 0, 220, 140)
    }

    private val edge = Path()
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)

    fun draw(canvas: Canvas, width: Float, height: Float, color: Int, phase: Float) {
        if (width <= 0f || height <= 0f) return
        canvas.save()
        canvas.clipRect(0f, 0f, width, height)
        if (color != 0) drawBackground(canvas, width, height, color, phase)
        val scale = width * 0.64f / 140f
        val step = width * 1.39f
        var y = height * .5f + step * (0f - phase)
        while (y > 0f) y -= step
        while (y < height + step) {
            canvas.save()
            canvas.translate(width * .565f, y)
            canvas.rotate(-90f)
            canvas.scale(scale, scale)
            canvas.translate(-110f, -70f)
            signature.draw(canvas)
            canvas.restore()
            y += step
        }
        canvas.restore()
    }

    private fun drawBackground(canvas: Canvas, width: Float, height: Float, color: Int, phase: Float) {
        edge.rewind()
        edge.moveTo(width, 0f)
        for (i in 0..64) {
            val t = i / 64f
            val x = width * (0.135f + 0.105f * sin(6.283185f * (2.5f * t + phase)))
            edge.lineTo(x, height * t)
        }
        edge.lineTo(width, height)
        paint.style = Paint.Style.FILL
        paint.color = color
        canvas.drawPath(edge, paint)
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = width * 0.022f
        paint.color = (tint and 0xFFFFFF) or 0xA8000000.toInt()
        canvas.drawPath(edge, paint)
    }
}
