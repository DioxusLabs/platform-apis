package dev.dioxus.notification

import android.app.Activity
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.graphics.BitmapFactory
import android.graphics.Color
import android.media.AudioAttributes
import android.net.Uri
import android.os.Build
import org.json.JSONArray
import org.json.JSONObject

/**
 * JNI entry points for the `platform-notification` Rust crate.
 *
 * Adapted from tauri-plugin-notification's Kotlin implementation, rewritten
 * on top of the framework `android.app.Notification.Builder` (no androidx /
 * Tauri dependency) so it can be shipped as a prebuilt DEX.
 *
 * All methods exchange JSON strings and return result payloads of the shape
 * `{"status":"ok", ...}` or `{"status":"error","message":"..."}`.
 */
object NotificationBridge {
    private const val DEFAULT_CHANNEL_ID = "default"

    private fun manager(activity: Activity): NotificationManager =
        activity.applicationContext.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

    @JvmStatic
    fun areNotificationsEnabled(activity: Activity): Boolean =
        manager(activity).areNotificationsEnabled()

    @JvmStatic
    fun show(activity: Activity, optionsJson: String): String {
        return try {
            val options = JSONObject(optionsJson)
            if (options.has("schedule") && !options.isNull("schedule")) {
                return error("Scheduled notifications are not supported by the platform-notification bridge yet.")
            }
            val context = activity.applicationContext
            val id = options.optInt("id", 0)

            var channelId = options.optString("channelId", DEFAULT_CHANNEL_ID)
            if (channelId.isEmpty()) channelId = DEFAULT_CHANNEL_ID
            ensureChannel(activity, channelId)

            val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                android.app.Notification.Builder(context, channelId)
            } else {
                @Suppress("DEPRECATION")
                android.app.Notification.Builder(context)
            }

            if (options.has("title") && !options.isNull("title")) {
                builder.setContentTitle(options.getString("title"))
            }
            if (options.has("body") && !options.isNull("body")) {
                builder.setContentText(options.getString("body"))
            }

            val smallIcon = resolveDrawable(context, options.optString("icon", ""))
            builder.setSmallIcon(if (smallIcon != 0) smallIcon else context.applicationInfo.icon)

            val largeIcon = resolveDrawable(context, options.optString("largeIcon", ""))
            if (largeIcon != 0) {
                builder.setLargeIcon(BitmapFactory.decodeResource(context.resources, largeIcon))
            }
            if (options.has("iconColor") && !options.isNull("iconColor")) {
                try {
                    builder.setColor(Color.parseColor(options.getString("iconColor")))
                } catch (_: IllegalArgumentException) {
                }
            }

            val largeBody = options.optString("largeBody", "")
            val summary = options.optString("summary", "")
            val inboxLines = options.optJSONArray("inboxLines")
            if (largeBody.isNotEmpty()) {
                val style = android.app.Notification.BigTextStyle().bigText(largeBody)
                if (summary.isNotEmpty()) style.setSummaryText(summary)
                builder.setStyle(style)
            } else if (inboxLines != null && inboxLines.length() > 0) {
                val style = android.app.Notification.InboxStyle()
                for (i in 0 until inboxLines.length()) {
                    style.addLine(inboxLines.getString(i))
                }
                if (summary.isNotEmpty()) style.setSummaryText(summary)
                builder.setStyle(style)
            }

            if (options.has("group") && !options.isNull("group")) {
                builder.setGroup(options.getString("group"))
                if (options.optBoolean("groupSummary", false)) {
                    builder.setGroupSummary(true)
                }
            }

            builder.setOngoing(options.optBoolean("ongoing", false))
            builder.setAutoCancel(options.optBoolean("autoCancel", false))

            // Tapping the notification opens the app's launch activity.
            val launchIntent = context.packageManager.getLaunchIntentForPackage(context.packageName)
            if (launchIntent != null) {
                launchIntent.putExtra("notificationId", id)
                val flags = PendingIntent.FLAG_UPDATE_CURRENT or
                    (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) PendingIntent.FLAG_IMMUTABLE else 0)
                builder.setContentIntent(PendingIntent.getActivity(context, id, launchIntent, flags))
            }

            manager(activity).notify(id, builder.build())

            val payload = JSONObject()
            payload.put("status", "ok")
            payload.put("id", id)
            payload.toString()
        } catch (e: Exception) {
            error(e.message ?: "Failed to show notification.")
        }
    }

    private fun ensureChannel(activity: Activity, channelId: String) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val manager = manager(activity)
        if (manager.getNotificationChannel(channelId) == null) {
            val channel = NotificationChannel(
                channelId,
                "Notifications",
                NotificationManager.IMPORTANCE_DEFAULT
            )
            manager.createNotificationChannel(channel)
        }
    }

    private fun resolveDrawable(context: Context, name: String): Int {
        if (name.isEmpty()) return 0
        @Suppress("DEPRECATION")
        return context.resources.getIdentifier(name, "drawable", context.packageName)
    }

    @JvmStatic
    fun cancel(activity: Activity, idsJson: String): String {
        return try {
            val ids = JSONArray(idsJson)
            val manager = manager(activity)
            for (i in 0 until ids.length()) {
                manager.cancel(ids.getInt(i))
            }
            ok()
        } catch (e: Exception) {
            error(e.message ?: "Failed to cancel notifications.")
        }
    }

    @JvmStatic
    fun getActive(activity: Activity): String {
        return try {
            val notifications = JSONArray()
            for (status in manager(activity).activeNotifications) {
                val notification = JSONObject()
                notification.put("id", status.id)
                notification.put("tag", status.tag)
                val extras = status.notification.extras
                notification.put("title", extras.getCharSequence(android.app.Notification.EXTRA_TITLE)?.toString())
                notification.put("body", extras.getCharSequence(android.app.Notification.EXTRA_TEXT)?.toString())
                notification.put("group", status.notification.group)
                notification.put(
                    "groupSummary",
                    status.notification.flags and android.app.Notification.FLAG_GROUP_SUMMARY != 0
                )
                notifications.put(notification)
            }
            val payload = JSONObject()
            payload.put("status", "ok")
            payload.put("notifications", notifications)
            payload.toString()
        } catch (e: Exception) {
            error(e.message ?: "Failed to list active notifications.")
        }
    }

    @JvmStatic
    fun removeActive(activity: Activity, notificationsJson: String): String {
        return try {
            val notifications = JSONArray(notificationsJson)
            val manager = manager(activity)
            for (i in 0 until notifications.length()) {
                val notification = notifications.getJSONObject(i)
                val tag = notification.optString("tag", "")
                val id = notification.getInt("id")
                if (tag.isEmpty()) {
                    manager.cancel(id)
                } else {
                    manager.cancel(tag, id)
                }
            }
            ok()
        } catch (e: Exception) {
            error(e.message ?: "Failed to remove active notifications.")
        }
    }

    @JvmStatic
    fun removeAllActive(activity: Activity): String {
        return try {
            manager(activity).cancelAll()
            ok()
        } catch (e: Exception) {
            error(e.message ?: "Failed to remove active notifications.")
        }
    }

    @JvmStatic
    fun createChannel(activity: Activity, channelJson: String): String {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return error("Notification channels require Android 8+.")
        }
        return try {
            val options = JSONObject(channelJson)
            val channel = NotificationChannel(
                options.getString("id"),
                options.getString("name"),
                options.optInt("importance", NotificationManager.IMPORTANCE_DEFAULT)
            )
            if (options.has("description") && !options.isNull("description")) {
                channel.description = options.getString("description")
            }
            if (options.has("visibility") && !options.isNull("visibility")) {
                channel.lockscreenVisibility = options.getInt("visibility")
            }
            channel.enableLights(options.optBoolean("lights", false))
            if (options.has("lightColor") && !options.isNull("lightColor")) {
                try {
                    channel.lightColor = Color.parseColor(options.getString("lightColor"))
                } catch (_: IllegalArgumentException) {
                }
            }
            channel.enableVibration(options.optBoolean("vibration", false))
            val sound = options.optString("sound", "")
            if (sound.isNotEmpty()) {
                val soundId = activity.applicationContext.resources.getIdentifier(
                    sound.substringBeforeLast("."),
                    "raw",
                    activity.packageName
                )
                if (soundId != 0) {
                    val uri = Uri.parse(
                        "android.resource://" + activity.packageName + "/" + soundId
                    )
                    val audioAttributes = AudioAttributes.Builder()
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                        .setUsage(AudioAttributes.USAGE_NOTIFICATION)
                        .build()
                    channel.setSound(uri, audioAttributes)
                }
            }
            manager(activity).createNotificationChannel(channel)
            ok()
        } catch (e: Exception) {
            error(e.message ?: "Failed to create channel.")
        }
    }

    @JvmStatic
    fun deleteChannel(activity: Activity, id: String): String {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return error("Notification channels require Android 8+.")
        }
        return try {
            manager(activity).deleteNotificationChannel(id)
            ok()
        } catch (e: Exception) {
            error(e.message ?: "Failed to delete channel.")
        }
    }

    @JvmStatic
    fun listChannels(activity: Activity): String {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return error("Notification channels require Android 8+.")
        }
        return try {
            val channels = JSONArray()
            for (channel in manager(activity).notificationChannels) {
                val entry = JSONObject()
                entry.put("id", channel.id)
                entry.put("name", channel.name.toString())
                entry.put("description", channel.description)
                entry.put("importance", channel.importance)
                entry.put("visibility", channel.lockscreenVisibility)
                entry.put("lights", channel.shouldShowLights())
                if (channel.lightColor != 0) {
                    entry.put(
                        "lightColor",
                        String.format("#%06X", 0xFFFFFF and channel.lightColor)
                    )
                }
                entry.put("vibration", channel.shouldVibrate())
                entry.put("sound", channel.sound?.toString())
                channels.put(entry)
            }
            val payload = JSONObject()
            payload.put("status", "ok")
            payload.put("channels", channels)
            payload.toString()
        } catch (e: Exception) {
            error(e.message ?: "Failed to list channels.")
        }
    }

    private fun ok(): String {
        val payload = JSONObject()
        payload.put("status", "ok")
        return payload.toString()
    }

    private fun error(message: String): String {
        val payload = JSONObject()
        payload.put("status", "error")
        payload.put("message", message)
        return payload.toString()
    }
}
