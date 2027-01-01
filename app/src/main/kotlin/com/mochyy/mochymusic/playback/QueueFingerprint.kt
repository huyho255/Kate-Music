package com.mochyy.mochymusic.playback

import java.lang.ref.WeakReference

/** Player thread only. Media3 replaces the immutable timeline when the playlist changes. */
internal class QueueFingerprint {
    private var previous: WeakReference<Any>? = null
    private var previousSeed = 0
    private var fingerprint = 0

    fun get(timeline: Any, seed: Int, scan: () -> Int): Int {
        if (previous?.get() === timeline && previousSeed == seed) return fingerprint
        fingerprint = scan()
        previous = WeakReference(timeline)
        previousSeed = seed
        return fingerprint
    }
}
