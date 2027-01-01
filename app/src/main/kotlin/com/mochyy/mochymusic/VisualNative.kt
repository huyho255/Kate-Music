package com.mochyy.mochymusic

import androidx.annotation.Keep

/** Loaded on first use by an image worker or the spectrum sink, never by player construction. */
@Keep
internal object VisualNative {
    init { System.loadLibrary("katevisual") }
    external fun spectrum(samples: FloatArray, rate: Int, bands: FloatArray)
    external fun blur(pixels: IntArray, width: Int, height: Int, radius: Int)
}
