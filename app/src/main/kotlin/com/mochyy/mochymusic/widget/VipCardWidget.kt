package com.mochyy.mochymusic.widget

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.SweepGradient
import android.graphics.Typeface
import android.text.TextPaint
import android.text.TextUtils
import android.widget.RemoteViews
import androidx.datastore.preferences.core.Preferences
import coil3.imageLoader
import coil3.request.ImageRequest
import coil3.request.allowHardware
import coil3.request.SuccessResult
import coil3.toBitmap
import com.mochyy.mochymusic.MainActivity
import com.mochyy.mochymusic.R
import com.mochyy.mochymusic.constants.AccountNameKey
import com.mochyy.mochymusic.constants.ProfileCardNumberKey
import com.mochyy.mochymusic.constants.ProfileJoinedEpochDayKey
import com.mochyy.mochymusic.constants.ProfilePicUriKey
import com.mochyy.mochymusic.constants.UsernameKey
import com.mochyy.mochymusic.ui.screens.setup.onboarding.VipThemeKey
import com.mochyy.mochymusic.ui.screens.setup.onboarding.VipWave
import com.mochyy.mochymusic.ui.screens.setup.onboarding.VipTheme
import com.mochyy.mochymusic.utils.dataStore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withTimeoutOrNull
import timber.log.Timber
import java.time.LocalDate
import java.time.format.DateTimeFormatter

private data class CardData(val name: String, val photo: String, val number: String, val joined: Long, val theme: VipTheme)

private fun cardData(prefs: Preferences) = CardData(
    prefs[UsernameKey].orEmpty().ifBlank { prefs[AccountNameKey].orEmpty() },
    prefs[ProfilePicUriKey].orEmpty(),
    prefs[ProfileCardNumberKey].orEmpty(),
    prefs[ProfileJoinedEpochDayKey] ?: -1L,
    VipTheme.from(prefs[VipThemeKey]),
)

class VipCardWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        val pending = goAsync()
        CoroutineScope(Dispatchers.IO).launch {
            try {
                refresh(context.applicationContext)
            } finally {
                pending.finish()
            }
        }
    }

    companion object {
        private val lock = Mutex()

        fun observe(context: Context, scope: CoroutineScope) {
            scope.launch(Dispatchers.IO) {
                context.dataStore.data.map(::cardData).distinctUntilChanged().drop(1).collect {
                    refresh(context)
                }
            }
        }

        private suspend fun refresh(context: Context) {
            try {
                lock.withLock {
                    val manager = AppWidgetManager.getInstance(context)
                    val ids = manager.getAppWidgetIds(ComponentName(context, VipCardWidget::class.java))
                    if (ids.isEmpty()) return
                    val card = cardData(context.dataStore.data.first())
                    val launch = Intent(context, MainActivity::class.java).apply {
                        flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
                    }
                    val open = PendingIntent.getActivity(context, R.id.vip_card, launch,
                        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
                    val views = RemoteViews(context.packageName, R.layout.widget_vip_card)
                    views.setOnClickPendingIntent(R.id.vip_card, open)
                    views.setImageViewBitmap(R.id.vip_card, renderCard(context, card))
                    manager.updateAppWidget(ids, views)
                }
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Exception) {
                Timber.w(e, "Could not refresh VIP widget")
            }
        }
    }
}

// One bounded bitmap for every instance. The launcher scales it without cropping the signature.
private suspend fun renderCard(context: Context, card: CardData): Bitmap {
    val theme = card.theme
    val avatar = if (card.photo.isBlank()) null else withTimeoutOrNull(2000L) {
        val uri = if ("://" in card.photo) card.photo else "file://${card.photo}"
        val request = ImageRequest.Builder(context).data(uri).size(224, 224).allowHardware(false).build()
        (context.imageLoader.execute(request) as? SuccessResult)?.image?.toBitmap()
    }
    val width = context.resources.displayMetrics.widthPixels.coerceIn(332, 800)
    val image = Bitmap.createBitmap(width, (width / 1.89f).toInt(), Bitmap.Config.ARGB_8888)
    val canvas = Canvas(image)
    canvas.scale(width / 332f, width / 332f)
    val paint = TextPaint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    val bounds = RectF(0f, 0f, 332f, 175.66f)
    canvas.clipPath(Path().apply { addRoundRect(bounds, 24f, 24f, Path.Direction.CW) })
    val opts = BitmapFactory.Options().apply { inSampleSize = 2 }
    val art = BitmapFactory.decodeResource(context.resources, theme.art, opts)
    canvas.drawBitmap(art, null, bounds, paint)
    val logo = BitmapFactory.decodeResource(context.resources, R.drawable.ic_mochy_mark)
    canvas.drawBitmap(logo, null, RectF(20f, 15f, 36f, 31f), paint)
    paint.color = theme.accent
    canvas.drawRoundRect(44f, 15f, 78f, 31f, 8f, 8f, paint)
    paint.color = theme.base
    paint.typeface = Typeface.DEFAULT_BOLD
    paint.textSize = 10f
    canvas.drawText("VIP", 53f, 26.5f, paint)
    paint.shader = SweepGradient(62f, 90f, intArrayOf(theme.accent, theme.title, theme.secondary, theme.accent), null)
    canvas.drawCircle(62f, 90f, 42f, paint)
    paint.shader = null
    paint.color = theme.surface
    canvas.drawCircle(62f, 90f, 39.5f, paint)
    val name = card.name.ifBlank { context.getString(R.string.app_name) }
    paint.color = theme.title
    paint.textSize = 26f
    if (avatar != null) {
        canvas.save()
        canvas.clipPath(Path().apply { addCircle(62f, 90f, 38.5f, Path.Direction.CW) })
        val scale = 77f / minOf(avatar.width, avatar.height)
        val w = avatar.width * scale / 2
        val h = avatar.height * scale / 2
        canvas.drawBitmap(avatar, null, RectF(62f - w, 90f - h, 62f + w, 90f + h), paint)
        canvas.restore()
    } else {
        paint.textAlign = Paint.Align.CENTER
        canvas.drawText(name.take(1).uppercase(), 62f, 99f, paint)
        paint.textAlign = Paint.Align.LEFT
    }
    if (name.length > 5) paint.textSize = 18f
    canvas.drawText(TextUtils.ellipsize(name, paint, 86f, TextUtils.TruncateAt.END).toString(), 120f, 91f, paint)
    paint.typeface = Typeface.DEFAULT
    paint.textSize = 11f
    paint.color = theme.muted
    if (card.joined >= 0) {
        val date = LocalDate.ofEpochDay(card.joined).format(DateTimeFormatter.ofPattern("MM/dd/yy"))
        canvas.drawText(date, 120f, 108f, paint)
    }
    paint.typeface = Typeface.MONOSPACE
    paint.textSize = 10.5f
    if (card.number.isNotBlank()) canvas.drawText(context.getString(R.string.profile_card_usr, card.number), 20f, 157f, paint)
    canvas.save()
    canvas.translate(290f, 0f)
    VipWave(context.resources, theme.accent).draw(canvas, 42f, 175.66f, theme.strip, 0f)
    canvas.restore()
    return image
}
