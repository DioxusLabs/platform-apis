package dev.dioxus.geolocation

import android.app.Activity
import android.location.Location
import android.os.Build
import org.json.JSONObject

/**
 * JNI entry points for the `platform-geolocation` Rust crate.
 *
 * All methods exchange JSON strings; asynchronous results are delivered
 * through [nativeCallback], the generic native trampoline registered by the
 * Rust side. Result payloads are of the shape
 * `{"status":"ok","position":{...}}` or `{"status":"error","message":"..."}`.
 */
object GeolocationBridge {
    /** Rust trampoline registered by the `platform-geolocation` crate. */
    @JvmStatic
    private external fun nativeCallback(ptrHigh: Long, ptrLow: Long, payload: String)

    private val watchers = HashMap<Long, Geolocation>()

    @JvmStatic
    fun isLocationEnabled(activity: Activity): Boolean =
        Geolocation(activity.applicationContext).isLocationServicesEnabled()

    @JvmStatic
    fun getCurrentPosition(activity: Activity, optionsJson: String, ptrHigh: Long, ptrLow: Long) {
        val options = JSONObject(optionsJson)
        val enableHighAccuracy = options.optBoolean("enableHighAccuracy", false)
        val maximumAge = options.optLong("maximumAge", 0)
        val implementation = Geolocation(activity.applicationContext)

        Geolocation.mainHandler.post {
            val cached = implementation.getLastLocation(maximumAge)
            if (cached != null) {
                nativeCallback(ptrHigh, ptrLow, okPayload(cached))
            } else {
                implementation.sendLocation(
                    enableHighAccuracy,
                    { location -> nativeCallback(ptrHigh, ptrLow, okPayload(location)) },
                    { error -> nativeCallback(ptrHigh, ptrLow, errorPayload(error)) }
                )
            }
        }
    }

    @JvmStatic
    fun watchPosition(
        activity: Activity,
        watchId: Long,
        optionsJson: String,
        ptrHigh: Long,
        ptrLow: Long
    ) {
        val options = JSONObject(optionsJson)
        val enableHighAccuracy = options.optBoolean("enableHighAccuracy", false)
        val timeout = options.optLong("timeout", 10000)
        val implementation = Geolocation(activity.applicationContext)

        Geolocation.mainHandler.post {
            synchronized(watchers) { watchers[watchId] = implementation }
            implementation.requestLocationUpdates(
                enableHighAccuracy,
                timeout,
                { location -> nativeCallback(ptrHigh, ptrLow, okPayload(location)) },
                { error -> nativeCallback(ptrHigh, ptrLow, errorPayload(error)) }
            )
        }
    }

    @JvmStatic
    fun clearWatch(watchId: Long) {
        val implementation = synchronized(watchers) { watchers.remove(watchId) }
        if (implementation != null) {
            Geolocation.mainHandler.post { implementation.clearLocationUpdates() }
        }
    }

    private fun okPayload(location: Location): String {
        val coords = JSONObject()
        coords.put("latitude", location.latitude)
        coords.put("longitude", location.longitude)
        coords.put("accuracy", location.accuracy.toDouble())
        coords.put("altitude", location.altitude)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            coords.put("altitudeAccuracy", location.verticalAccuracyMeters.toDouble())
        }
        coords.put("speed", location.speed.toDouble())
        coords.put("heading", location.bearing.toDouble())

        val position = JSONObject()
        position.put("timestamp", location.time)
        position.put("coords", coords)

        val payload = JSONObject()
        payload.put("status", "ok")
        payload.put("position", position)
        return payload.toString()
    }

    private fun errorPayload(message: String): String {
        val payload = JSONObject()
        payload.put("status", "error")
        payload.put("message", message)
        return payload.toString()
    }
}
