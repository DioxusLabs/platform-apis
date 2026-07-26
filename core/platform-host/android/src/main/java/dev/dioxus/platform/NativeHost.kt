package dev.dioxus.platform

import android.annotation.SuppressLint
import android.app.Activity
import android.app.Application
import android.app.Fragment
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.util.Log

/**
 * Framework-agnostic host runtime for native (Rust) platform plugins.
 *
 * Replaces the pieces of Tauri's `app.tauri.plugin.PluginManager` that the
 * `platform-*` core crates need:
 *
 * - a lifecycle-aware current-Activity holder (auto-wired through
 *   [Application.ActivityLifecycleCallbacks] via [autoWire], or updated
 *   manually via [setCurrentActivity]),
 * - permission-request dispatch: [requestPermissions] attaches a headless
 *   fragment to the current Activity so results are delivered back to Rust
 *   without any forwarding glue in the host's Activity,
 * - forwarding entry points ([onNewIntent], [onActivityResult], [onResume],
 *   [onPause], [onDestroy]) that hosts without lifecycle auto-wiring (e.g.
 *   Tauri's `TauriActivity` or winit/`android-activity` shells) can call from
 *   the corresponding Activity methods (~10 lines of glue).
 *
 * This class is deliberately dependency-free (no androidx) so that it can be
 * loaded from the prebuilt DEX embedded in the `platform-host` Rust crate via
 * `InMemoryDexClassLoader` when the host app does not include this library
 * through Gradle.
 */
object NativeHost {
    private const val TAG = "NativeHost"
    private const val FRAGMENT_TAG = "dev.dioxus.platform.NativeHost.PermissionFragment"

    @Volatile
    private var currentActivity: Activity? = null

    private val listeners = mutableListOf<LifecycleListener>()

    /** Listener interface for hosts interested in lifecycle/intent events. */
    interface LifecycleListener {
        fun onNewIntent(intent: Intent) {}
        fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {}
        fun onResume() {}
        fun onPause() {}
        fun onDestroy() {}
    }

    /** Rust trampoline registered by the `platform-host` crate. */
    @JvmStatic
    private external fun nativeOnPermissionsResult(ptrHigh: Long, ptrLow: Long, payload: String)

    /** The Activity native code should operate against, if any. */
    @JvmStatic
    fun getCurrentActivity(): Activity? = currentActivity

    /** Manually set the current Activity (for hosts without auto-wiring). */
    @JvmStatic
    fun setCurrentActivity(activity: Activity?) {
        currentActivity = activity
    }

    /**
     * Auto-wire lifecycle tracking through
     * [Application.ActivityLifecycleCallbacks]. Call once, e.g. from
     * `Application.onCreate` or the host Activity's `onCreate`.
     */
    @JvmStatic
    fun autoWire(application: Application) {
        application.registerActivityLifecycleCallbacks(object :
            Application.ActivityLifecycleCallbacks {
            override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) {
                currentActivity = activity
            }

            override fun onActivityStarted(activity: Activity) {
                currentActivity = activity
            }

            override fun onActivityResumed(activity: Activity) {
                currentActivity = activity
                notifyListeners { it.onResume() }
            }

            override fun onActivityPaused(activity: Activity) {
                notifyListeners { it.onPause() }
            }

            override fun onActivityStopped(activity: Activity) {}

            override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) {}

            override fun onActivityDestroyed(activity: Activity) {
                if (currentActivity === activity) {
                    currentActivity = null
                }
                notifyListeners { it.onDestroy() }
            }
        })
    }

    /** Register a lifecycle listener. */
    @JvmStatic
    fun addListener(listener: LifecycleListener) {
        synchronized(listeners) { listeners.add(listener) }
    }

    /** Unregister a lifecycle listener. */
    @JvmStatic
    fun removeListener(listener: LifecycleListener) {
        synchronized(listeners) { listeners.remove(listener) }
    }

    // Forwarding entry points for hosts without lifecycle auto-wiring.

    @JvmStatic
    fun onNewIntent(intent: Intent) = notifyListeners { it.onNewIntent(intent) }

    @JvmStatic
    fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) =
        notifyListeners { it.onActivityResult(requestCode, resultCode, data) }

    @JvmStatic
    fun onResume() = notifyListeners { it.onResume() }

    @JvmStatic
    fun onPause() = notifyListeners { it.onPause() }

    @JvmStatic
    fun onDestroy() {
        currentActivity = null
        notifyListeners { it.onDestroy() }
    }

    private inline fun notifyListeners(action: (LifecycleListener) -> Unit) {
        val snapshot = synchronized(listeners) { listeners.toList() }
        for (listener in snapshot) {
            try {
                action(listener)
            } catch (e: Exception) {
                Log.e(TAG, "Lifecycle listener threw", e)
            }
        }
    }

    /**
     * Request the given raw Android permissions and deliver the result to the
     * Rust closure identified by ([ptrHigh], [ptrLow]).
     *
     * The result payload is one line per permission:
     * `<permission>=<granted|denied|prompt|prompt-with-rationale>`.
     */
    @JvmStatic
    fun requestPermissions(
        activity: Activity,
        permissions: Array<String>,
        ptrHigh: Long,
        ptrLow: Long
    ) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.M) {
            // Pre-M permissions are granted at install time.
            val payload = permissions.joinToString("\n") { "$it=granted" }
            nativeOnPermissionsResult(ptrHigh, ptrLow, payload)
            return
        }

        activity.runOnUiThread {
            try {
                val fragment = PermissionFragment()
                fragment.permissions = permissions
                fragment.ptrHigh = ptrHigh
                fragment.ptrLow = ptrLow
                activity.fragmentManager
                    .beginTransaction()
                    .add(fragment, FRAGMENT_TAG + "@" + System.nanoTime())
                    .commitAllowingStateLoss()
                activity.fragmentManager.executePendingTransactions()
            } catch (e: Exception) {
                Log.e(TAG, "Failed to dispatch permission request", e)
                val payload = permissions.joinToString("\n") { "$it=prompt" }
                nativeOnPermissionsResult(ptrHigh, ptrLow, payload)
            }
        }
    }

    internal fun deliverPermissionsResult(
        activity: Activity?,
        permissions: Array<String>,
        grantResults: IntArray,
        ptrHigh: Long,
        ptrLow: Long
    ) {
        val payload = permissions.indices.joinToString("\n") { i ->
            val permission = permissions[i]
            val state = if (grantResults.getOrNull(i) == PackageManager.PERMISSION_GRANTED) {
                "granted"
            } else if (activity != null &&
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.M &&
                activity.shouldShowRequestPermissionRationale(permission)
            ) {
                "prompt-with-rationale"
            } else {
                "denied"
            }
            "$permission=$state"
        }
        nativeOnPermissionsResult(ptrHigh, ptrLow, payload)
    }

    /**
     * Headless fragment that performs the permission request so that results
     * come back to us without requiring the host Activity to forward
     * `onRequestPermissionsResult`.
     */
    @SuppressLint("ValidFragment")
    class PermissionFragment : Fragment() {
        var permissions: Array<String> = emptyArray()
        var ptrHigh: Long = 0
        var ptrLow: Long = 0

        override fun onCreate(savedInstanceState: Bundle?) {
            super.onCreate(savedInstanceState)
            retainInstance = true
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
                requestPermissions(permissions, REQUEST_CODE)
            }
        }

        override fun onRequestPermissionsResult(
            requestCode: Int,
            permissions: Array<String>,
            grantResults: IntArray
        ) {
            if (requestCode != REQUEST_CODE) return
            deliverPermissionsResult(activity, permissions, grantResults, ptrHigh, ptrLow)
            try {
                fragmentManager?.beginTransaction()?.remove(this)?.commitAllowingStateLoss()
            } catch (e: Exception) {
                Log.e(TAG, "Failed to detach permission fragment", e)
            }
        }

        companion object {
            private const val REQUEST_CODE = 0x4e48 // "NH"
        }
    }
}
