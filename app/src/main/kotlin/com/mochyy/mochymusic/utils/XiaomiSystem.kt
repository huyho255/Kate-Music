// XiaomiSystem.kt

package com.mochyy.mochymusic.utils

private fun systemProperty(key: String): String? = try {
    Class.forName("android.os.SystemProperties").getMethod("get", String::class.java).invoke(null, key) as? String
} catch (e: Exception) {
    null
}

// miui, or hyperos after it; both bend a few android basics (lock screen access, how live updates are drawn) their own way
internal val isMiui: Boolean by lazy {
    !systemProperty("ro.miui.ui.version.name").isNullOrEmpty() || !systemProperty("ro.mi.os.version.name").isNullOrEmpty()
}

// cached once per process so settings screens never repeat a content provider ipc on every recomposition
@Volatile
private var cachedHyperIslandProtocol: Int? = null

// hyperos 3+ reports its focus notification (super island) protocol here; 3 is the first that draws the island from miui.focus.param
internal fun hyperIslandProtocol(context: android.content.Context): Int {
    if (!isMiui) return 0
    cachedHyperIslandProtocol?.let { return it }
    val value = runCatching {
        android.provider.Settings.System.getInt(context.contentResolver, "notification_focus_protocol", 0)
    }.getOrDefault(0)
    cachedHyperIslandProtocol = value
    return value
}

// Some ROMs expose the protocol even on devices without an island. A missing
// property on older builds is inconclusive, so keep the protocol fallback.
internal fun supportsHyperIsland(context: android.content.Context): Boolean =
    hyperIslandProtocol(context) >= 3 && islandEnabled

private val islandEnabled by lazy {
    systemProperty("persist.sys.feature.island")?.lowercase() !in setOf("false", "0", "off", "no")
}

// Xiaomi's SystemUI provider is a blocking IPC. Never call it from composition.
// Older ROMs may not publish the provider. In that case let SystemUI enforce
// filterWhenNoPermission instead of assuming that access has been denied.
internal suspend fun canPostIslandLyrics(context: android.content.Context): Boolean =
    kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
        val manager = context.getSystemService(android.app.NotificationManager::class.java)
        if (!manager.areNotificationsEnabled()) return@withContext false
        runCatching {
            val extras = android.os.Bundle().apply { putString("package", context.packageName) }
            context.contentResolver.call(
                android.net.Uri.parse("content://miui.statusbar.notification.public"),
                "canShowFocus", null, extras,
            )?.getBoolean("canShowFocus", true)
        }.getOrNull() != false
    }
