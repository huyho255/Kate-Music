package com.mochyy.mochymusic

import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import android.util.Log
import android.view.FrameMetrics
import android.view.Window

/** Profileable only. Observe real frames without scheduling a continuous animation when idle. */
internal class FrameMonitor(private val window: Window) {
    private val worker = HandlerThread("KateFrames").apply { start() }
    private var lastReport = -1_000L
    private var worst = 0L
    private val listener = Window.OnFrameMetricsAvailableListener { _, frame, _ ->
        val total = frame.getMetric(FrameMetrics.TOTAL_DURATION)
        val first = frame.getMetric(FrameMetrics.FIRST_DRAW_FRAME) == 1L
        if (first || total >= 32_000_000L) {
            val now = SystemClock.elapsedRealtime()
            if (first || now - lastReport >= 1_000L || total >= 2 * worst) {
                lastReport = now
                worst = total
                fun ms(metric: Int) = frame.getMetric(metric) / 1_000_000L
                Log.i("KateFrames", "first=$first totalMs=${ms(FrameMetrics.TOTAL_DURATION)} " +
                    "inputMs=${ms(FrameMetrics.INPUT_HANDLING_DURATION)} animMs=${ms(FrameMetrics.ANIMATION_DURATION)} " +
                    "layoutMs=${ms(FrameMetrics.LAYOUT_MEASURE_DURATION)} drawMs=${ms(FrameMetrics.DRAW_DURATION)} " +
                    "syncMs=${ms(FrameMetrics.SYNC_DURATION)} swapMs=${ms(FrameMetrics.SWAP_BUFFERS_DURATION)}")
            }
        }
    }

    init {
        window.addOnFrameMetricsAvailableListener(listener, Handler(worker.looper))
    }

    fun close() {
        window.removeOnFrameMetricsAvailableListener(listener)
        worker.quitSafely()
    }
}
