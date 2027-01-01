package com.mochyy.mochymusic.playback

import org.junit.Assert.assertEquals
import org.junit.Test

class QueueFingerprintTest {
    @Test
    fun reuseOnlyForSameTimelineAndSeed() {
        val cache = QueueFingerprint()
        val timeline = listOf("track")
        assertEquals(123, cache.get(timeline, 1) { 123 })
        repeat(100) { assertEquals(123, cache.get(timeline, 1) { error("rescanned") }) }
        assertEquals(456, cache.get(timeline, 2) { 456 })
        assertEquals(789, cache.get(listOf("track"), 2) { 789 })
    }
}
