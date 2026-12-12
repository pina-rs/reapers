package com.reapers.app

import android.app.Activity
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.window.OnBackInvokedDispatcher
import dev.leptoskit.bridge.NativeActivityResult
import dev.leptoskit.bridge.NativeActivityResultBroker
import dev.leptoskit.bridge.NativeActivityResultHost
import dev.leptoskit.bridge.NativePermissionBroker
import dev.leptoskit.bridge.NativePermissionHost
import dev.leptoskit.mobile.GeneratedPlugins
import dev.leptoskit.mobile.LeptosKitApplicationView

class MainActivity :
    Activity(),
    NativePermissionHost,
    NativeActivityResultHost {
    private var content: LeptosKitApplicationView? = null
    private val requests = NativeRequests(this)

    override suspend fun requestNativePermissions(permissions: Array<String>): IntArray = requests.permissions.request(permissions)

    override suspend fun launchPluginActivity(intent: Intent): NativeActivityResult = requests.activityResults.launch(intent)

    @Deprecated("Android platform callback; delegated to the owned activity-result broker")
    override fun onActivityResult(
        requestCode: Int,
        resultCode: Int,
        data: Intent?,
    ) {
        super.onActivityResult(requestCode, resultCode, data)
        requests.activityResults.onResult(requestCode, resultCode, data)
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        requests.permissions.onResult(requestCode, permissions, grantResults)
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        requests.restoreState(state)
        content = applicationView(this)
        setContentView(content)
        noteAppShortcutLaunch(intent)
        noteDeepLink(intent)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            // Android 13 and later deliver Back only here: the manifest opts in
            // with enableOnBackInvokedCallback, and Android 16 requires it.
            onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT) {
                offerSystemBack()
            }
        }
    }

    @Deprecated("Android 12 and earlier deliver Back here; later versions use the callback registered in onCreate")
    override fun onBackPressed() = offerSystemBack()

    /**
     * Offers Back to the game first, and leaves only when it has nothing to go
     * back to. The game answers from the guest thread, a moment later, so the
     * Back callback stays registered and Android never previews going home; a
     * Back that arrives while the last one is still being answered waits its
     * turn.
     */
    private fun offerSystemBack() {
        val view = content ?: return leave()

        view.offerSystemBack { wentBack -> if (!wentBack) leave() }
    }

    /** Does what Back does when nothing handles it: finishes, or moves a root task to the back. */
    private fun leave() {
        if (isFinishing || isDestroyed) return

        @Suppress("DEPRECATION")
        super.onBackPressed()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        noteAppShortcutLaunch(intent)
        noteDeepLink(intent)
    }

    override fun onSaveInstanceState(state: Bundle) {
        requests.saveState(state)
        super.onSaveInstanceState(state)
    }

    override fun onResume() {
        super.onResume()
        requests.setActive(true)
        requestHighRefreshRate()
    }

    override fun onPause() {
        requests.setActive(false)
        setPreferredRefreshRate(0f)
        super.onPause()
    }

    /**
     * Asks this window for the fastest refresh the display lists at the
     * resolution it is already in, up to 120 Hz. The value is only a hint and
     * applies to this window while it is foreground: the platform still picks
     * the mode, so battery saver and thermal policy can keep a lower rate, and
     * no display mode is forced.
     */
    private fun requestHighRefreshRate() {
        val display = currentDisplay() ?: return setPreferredRefreshRate(0f)
        val current = display.mode
        val rates = mutableListOf(current.refreshRate)

        // Android 12 keeps a resolution's other rates here instead of listing
        // a mode for each one.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            rates += current.alternativeRefreshRates.toList()
        }

        for (mode in display.supportedModes) {
            val sameResolution =
                mode.physicalWidth == current.physicalWidth &&
                    mode.physicalHeight == current.physicalHeight
            // A synthetic mode has no id of its own and is not a rate the display really has.
            if (mode.modeId < 0 || !sameResolution) continue

            rates += mode.refreshRate
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                rates += mode.alternativeRefreshRates.toList()
            }
        }

        setPreferredRefreshRate(highestRefreshRate(rates))
    }

    /**
     * The display the activity runs on. The decor view has no display until its
     * window is attached, which is after the first resume, so ask the activity
     * itself on Android 11 and later. The window manager's display is the only
     * option before that, and either can be null while the activity has none.
     */
    @Suppress("DEPRECATION")
    private fun currentDisplay() =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            display
        } else {
            windowManager.defaultDisplay
        }

    /** 0 means no preference, which is how the window is left when Reapers is not foreground. */
    private fun setPreferredRefreshRate(rate: Float) {
        val attributes = window.attributes
        if (attributes.preferredRefreshRate == rate) return

        attributes.preferredRefreshRate = rate
        window.attributes = attributes
    }

    override fun onDestroy() {
        requests.close()
        content?.close()
        content = null
        super.onDestroy()
    }
}

private class NativeRequests(
    private val activity: Activity,
) {
    val permissions by lazy { NativePermissionBroker(activity) }
    val activityResults by lazy { NativeActivityResultBroker(activity) }

    fun restoreState(state: Bundle?) {
        permissions.restoreState(state)
        activityResults.restoreState(state)
    }

    fun saveState(state: Bundle) {
        permissions.saveState(state)
        activityResults.saveState(state)
    }

    fun setActive(active: Boolean) {
        permissions.setActive(active)
        activityResults.setActive(active)
    }

    fun close() {
        permissions.close()
        activityResults.close()
    }
}

private fun applicationView(activity: Activity): LeptosKitApplicationView {
    val embedded = activity.assets.open("app.lkb").use { it.readBytes() }
    val configuration = activity.assets.open("codepush.json").use { it.readBytes() }

    return LeptosKitApplicationView(activity, embedded, configuration) { bridge, dispatcher ->
        GeneratedPlugins.register(activity, bridge, dispatcher)
    }
}

private fun noteAppShortcutLaunch(intent: Intent?) {
    // Soft-resolve so apps that omit `app-shortcuts` still compile.
    try {
        val plugin =
            Class.forName("dev.leptoskit.plugins.appshortcuts.AppShortcutsPlugin")
        plugin.getMethod("noteLaunchIfPresent", Intent::class.java).invoke(null, intent)
    } catch (_: ClassNotFoundException) {
    } catch (_: ReflectiveOperationException) {
    }
}

/** Pushes an inbound VIEW intent into the deep-link plugin when registered. */
private fun noteDeepLink(intent: Intent?) {
    if (intent == null) {
        return
    }
    try {
        val plugin = Class.forName("dev.leptoskit.plugins.deeplink.DeepLinkPlugin")
        plugin.getMethod("noteIntentIfPresent", Intent::class.java).invoke(null, intent)
    } catch (_: ClassNotFoundException) {
    } catch (_: ReflectiveOperationException) {
    }
}

/**
 * The fastest listed rate within the ceiling, or 0 so the platform chooses.
 * Hardware reports 120 as 119.999 or 120.001, so the ceiling allows a rate's
 * rounding while still refusing a 144 Hz mode.
 */
internal fun highestRefreshRate(rates: Iterable<Float>): Float =
    rates.filter { it > 0f && it <= MAX_REFRESH_HZ + RATE_TOLERANCE }.maxOrNull() ?: 0f

private const val MAX_REFRESH_HZ = 120f
private const val RATE_TOLERANCE = 0.5f
