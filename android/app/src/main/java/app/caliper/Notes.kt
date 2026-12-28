package app.caliper

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.os.Bundle
import org.json.JSONArray
import org.json.JSONObject

/** Notifications: those that ring, and the one that stays while time runs. */
object Notes {
    private const val RINGS = "reminders"
    private const val STAYS = "timer"
    private const val NOTE = 1
    private const val TIMER = 2

    private var channels = ""
    /** What the one that stays shows. Putting it up again would cost for nothing. */
    private var timer = ""

    private fun manager(context: Context) = context.getSystemService(NotificationManager::class.java)

    /** The tags of those that ring and are still there. */
    fun shown(context: Context) = manager(context).activeNotifications.filter { it.id == NOTE }.mapNotNull { it.tag }

    fun remove(context: Context, tag: String) = manager(context).cancel(tag, NOTE)

    /** Whether the user, or the phone, keeps them from being seen. */
    fun quiet(context: Context) =
        !manager(context).areNotificationsEnabled() ||
            manager(context).getNotificationChannel(RINGS)?.importance == NotificationManager.IMPORTANCE_NONE

    fun update(context: Context, seen: JSONObject) {
        name(context, seen.getJSONObject("words"))
        val over = seen.getJSONArray("over")
        for (i in 0 until over.length()) remove(context, over.getString(i))
        val notes = seen.getJSONArray("notes")
        for (i in 0 until notes.length()) show(context, notes.getJSONObject(i))
        stay(context, seen.optJSONObject("timer"))
    }

    private fun name(context: Context, words: JSONObject) {
        val names = "${words.getString("reminders")}/${words.getString("timer")}"
        if (names == channels) return
        channels = names
        val rings = NotificationChannel(RINGS, words.getString("reminders"), NotificationManager.IMPORTANCE_HIGH)
        // Seen on the lock screen like any other, and never heard.
        val stays = NotificationChannel(STAYS, words.getString("timer"), NotificationManager.IMPORTANCE_DEFAULT).apply {
            setSound(null, null)
            enableVibration(false)
            setShowBadge(false)
        }
        manager(context).createNotificationChannels(listOf(rings, stays))
    }

    private fun build(context: Context, channel: String, note: JSONObject, tag: String?) =
        Notification.Builder(context, channel)
            .setSmallIcon(R.drawable.mark)
            .setColor(context.getColor(R.color.brand))
            .setContentTitle(note.getString("title"))
            .setContentText(note.getString("text").ifEmpty { null })
            .setContentIntent(Outside.goLater(context, note.getJSONObject("go").toString()))
            .apply { buttons(context, note.getJSONArray("buttons"), tag) }

    private fun Notification.Builder.buttons(context: Context, buttons: JSONArray, tag: String?) {
        for (i in 0 until buttons.length()) {
            val (text, arguments) = buttons.getJSONArray(i).let { it.getString(0) to it.getString(1) }
            addAction(Notification.Action.Builder(null, text, Answer.later(context, arguments, tag)).build())
        }
    }

    private fun show(context: Context, note: JSONObject) {
        val tag = note.getString("tag")
        val built = build(context, RINGS, note, tag)
            .setCategory(Notification.CATEGORY_REMINDER)
            .setStyle(Notification.BigTextStyle().bigText(note.getString("text")))
            .setAutoCancel(true)
            .build()
        manager(context).notify(tag, NOTE, built)
    }

    private fun stay(context: Context, note: JSONObject?) {
        if (note == null) {
            timer = ""
            return manager(context).cancel(TIMER)
        }
        val there = manager(context).activeNotifications.any { it.id == TIMER }
        if (there && note.toString() == timer) return
        timer = note.toString()
        val counts = !note.isNull("at")
        val built = build(context, STAYS, note, null)
            // Samsung puts the time right behind the title, with nothing between.
            .setContentTitle(note.getString("title") + "\u2002")
            .setCategory("stopwatch")
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setShowWhen(counts)
            .setUsesChronometer(counts)
            .setChronometerCountDown(note.getBoolean("down"))
            .setWhen(note.optLong("at"))
            // Up in the status bar as well, where Android can do that.
            .addExtras(Bundle().apply { putBoolean("android.requestPromotedOngoing", true) })
            .build()
        manager(context).notify(TIMER, built)
    }
}
