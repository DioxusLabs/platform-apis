// Adapted from tauri-plugin-geolocation's Geolocation.kt.
// Copyright 2019-2023 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

package dev.dioxus.geolocation

import android.annotation.SuppressLint
import android.content.Context
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log

/**
 * Location implementation on top of the framework [LocationManager].
 *
 * Unlike the original Tauri plugin implementation this does not depend on
 * Google Play Services (`FusedLocationProviderClient`), so it works on any
 * device and can be shipped as a prebuilt DEX without bundling GMS classes.
 */
class Geolocation(private val context: Context) {
    private var watchListener: LocationListener? = null

    private val locationManager: LocationManager
        get() = context.getSystemService(Context.LOCATION_SERVICE) as LocationManager

    fun isLocationServicesEnabled(): Boolean {
        val lm = locationManager
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            lm.isLocationEnabled
        } else {
            lm.isProviderEnabled(LocationManager.GPS_PROVIDER) ||
                lm.isProviderEnabled(LocationManager.NETWORK_PROVIDER)
        }
    }

    private fun pickProvider(enableHighAccuracy: Boolean): String? {
        val lm = locationManager
        val gpsEnabled = try {
            lm.isProviderEnabled(LocationManager.GPS_PROVIDER)
        } catch (_: Exception) {
            false
        }
        val networkEnabled = try {
            lm.isProviderEnabled(LocationManager.NETWORK_PROVIDER)
        } catch (_: Exception) {
            Log.e(TAG, "isProviderEnabled failed")
            false
        }
        return when {
            enableHighAccuracy && gpsEnabled -> LocationManager.GPS_PROVIDER
            networkEnabled -> LocationManager.NETWORK_PROVIDER
            gpsEnabled -> LocationManager.GPS_PROVIDER
            else -> null
        }
    }

    @SuppressLint("MissingPermission")
    fun sendLocation(
        enableHighAccuracy: Boolean,
        successCallback: (location: Location) -> Unit,
        errorCallback: (error: String) -> Unit
    ) {
        if (!isLocationServicesEnabled()) {
            errorCallback("Location disabled.")
            return
        }
        val provider = pickProvider(enableHighAccuracy)
        if (provider == null) {
            errorCallback("Location unavailable.")
            return
        }
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                locationManager.getCurrentLocation(provider, null, context.mainExecutor) { location ->
                    if (location == null) {
                        errorCallback("Location unavailable.")
                    } else {
                        successCallback(location)
                    }
                }
            } else {
                @Suppress("DEPRECATION")
                locationManager.requestSingleUpdate(
                    provider,
                    { location -> successCallback(location) },
                    Looper.getMainLooper()
                )
            }
        } catch (e: Exception) {
            errorCallback(e.message ?: "Location unavailable.")
        }
    }

    @SuppressLint("MissingPermission")
    fun requestLocationUpdates(
        enableHighAccuracy: Boolean,
        timeout: Long,
        successCallback: (location: Location) -> Unit,
        errorCallback: (error: String) -> Unit
    ) {
        if (!isLocationServicesEnabled()) {
            errorCallback("Location disabled.")
            return
        }
        val provider = pickProvider(enableHighAccuracy)
        if (provider == null) {
            errorCallback("Location unavailable.")
            return
        }
        clearLocationUpdates()
        val listener = LocationListener { location -> successCallback(location) }
        watchListener = listener
        try {
            locationManager.requestLocationUpdates(provider, timeout, 0f, listener, Looper.getMainLooper())
        } catch (e: Exception) {
            watchListener = null
            errorCallback(e.message ?: "Location unavailable.")
        }
    }

    fun clearLocationUpdates() {
        watchListener?.let {
            locationManager.removeUpdates(it)
            watchListener = null
        }
    }

    @SuppressLint("MissingPermission")
    fun getLastLocation(maximumAge: Long): Location? {
        var lastLoc: Location? = null
        val lm = locationManager

        for (provider in lm.allProviders) {
            val tmpLoc = try {
                lm.getLastKnownLocation(provider)
            } catch (_: Exception) {
                null
            }
            if (tmpLoc != null) {
                val locationAge = SystemClock.elapsedRealtimeNanos() - tmpLoc.elapsedRealtimeNanos
                val maxAgeNano = maximumAge * 1000000L
                if (locationAge <= maxAgeNano && (lastLoc == null || lastLoc.elapsedRealtimeNanos > tmpLoc.elapsedRealtimeNanos)) {
                    lastLoc = tmpLoc
                }
            }
        }

        return lastLoc
    }

    companion object {
        private const val TAG = "Geolocation"

        @JvmStatic
        val mainHandler = Handler(Looper.getMainLooper())
    }
}
