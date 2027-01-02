// IslandLyricsSwitch.kt

package com.mochyy.mochymusic.playback

import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.os.Build
import android.provider.Settings
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import com.mochyy.mochymusic.R
import com.mochyy.mochymusic.constants.IslandLyricsKey
import com.mochyy.mochymusic.utils.canPostIslandLyrics
import com.mochyy.mochymusic.utils.hasOriginIsland
import com.mochyy.mochymusic.utils.supportsHyperIsland
import com.mochyy.mochymusic.utils.rememberAllowedSwitch
import com.mochyy.mochymusic.utils.rememberPreference
import kotlinx.coroutines.launch

// live updates came with android 16; vivo's origin island reads the session's title instead, so it works on older vivo phones too
fun islandLyricsSupported(context: Context): Boolean = Build.VERSION.SDK_INT >= 36 || hasOriginIsland(context)

// the island lyrics switch; elsewhere it only reads as on once mochy may post live updates, which people can turn off per app
@Composable
fun rememberIslandLyricsSwitch(): Pair<Boolean, (Boolean) -> Unit> {
    // originos keeps live updates from other apps off its island, the line goes through the music card there and needs no permission
    val context = LocalContext.current
    if (hasOriginIsland(context)) {
        val (on, setOn) = rememberPreference(IslandLyricsKey, defaultValue = false)
        return on to setOn
    }
    if (supportsHyperIsland(context)) {
        val (on, setOn) = rememberPreference(IslandLyricsKey, defaultValue = false)
        val scope = rememberCoroutineScope()
        val settings = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
            scope.launch { setOn(canPostIslandLyrics(context)) }
        }
        // Ask only on an explicit tap. Xiaomi manages Focus in app notification settings.
        val change: (Boolean) -> Unit = { enabled ->
            if (!enabled) {
                setOn(false)
            } else {
                scope.launch {
                    if (canPostIslandLyrics(context)) {
                        setOn(true)
                    } else {
                        val intent = Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                            .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
                        runCatching { settings.launch(intent) }
                    }
                }
            }
        }
        return on to change
    }
    return rememberAllowedSwitch(IslandLyricsKey, isAllowed = ::liveUpdatesAllowed, ask = ::askForLiveUpdates)
}

private fun liveUpdatesAllowed(context: Context): Boolean {
    if (Build.VERSION.SDK_INT < 36) return false
    val manager = context.getSystemService(NotificationManager::class.java) ?: return false
    return manager.areNotificationsEnabled() && manager.canPostPromotedNotifications()
}

// false when no screen to ask on could be opened at all
private fun askForLiveUpdates(context: Context): Boolean {
    if (Build.VERSION.SDK_INT < 36) return false
    Toast.makeText(context, R.string.settings_island_lyrics_permission, Toast.LENGTH_LONG).show()
    val notificationsOn = context.getSystemService(NotificationManager::class.java)?.areNotificationsEnabled() == true
    // with notifications off altogether the live update page can't help, the app's notification page turns them on first
    val page = if (notificationsOn) Settings.ACTION_APP_NOTIFICATION_PROMOTION_SETTINGS else Settings.ACTION_APP_NOTIFICATION_SETTINGS
    fun open(action: String) = context.startActivity(
        Intent(action).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
    )
    // some skins leave out the live update page, the notification page usually has the same switch
    return runCatching { open(page) }.recoverCatching { open(Settings.ACTION_APP_NOTIFICATION_SETTINGS) }.isSuccess
}
