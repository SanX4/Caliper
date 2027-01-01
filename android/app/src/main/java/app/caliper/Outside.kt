package app.caliper

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ShortcutInfo
import android.content.pm.ShortcutManager
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.drawable.Icon
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.service.quicksettings.TileService
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject

/** All that is seen of the app outside its own window. The core says what that
    is (crates/mobile/src/look.rs), after every change and whenever an alarm goes
    off. In between nothing runs: Android keeps the alarm and counts the time. */
object Outside {
    private val main = Handler(Looper.getMainLooper())
    private var late: Runnable? = null
    private var tile = ""

    /** The widget and the tile, as the core last said. */
    @Volatile
    var hand: JSONObject? = null
        private set

    /** Called when there is something that would ring or be shown. */
    @Volatile
    var whenItSpeaks: (() -> Unit)? = null

    /** Soon: changes often come several at a time. */
    fun soon(context: Context) {
        main.post {
            late?.let(main::removeCallbacks)
            late = Runnable { now(context) }.also { main.postDelayed(it, 400) }
        }
    }

    fun now(context: Context) {
        late?.let(main::removeCallbacks)
        late = null
        Core.worker.execute { look(context.applicationContext) }
    }

    /** On [Core.worker]. */
    fun look(context: Context) {
        val (value, error) = Core.call("look", JSONObject().put("shown", JSONArray(Notes.shown(context))).toString())
        if (value == null) {
            Log.w("Caliper", "cannot look: $error")
            return ring(context, 15 * 60_000)
        }
        val seen = JSONObject(value)
        ring(context, seen.getLong("next_ms"))
        Notes.update(context, seen)
        if (seen.getBoolean("speaks")) whenItSpeaks?.invoke()
        if (seen.getBoolean("new_day")) Core.listener?.invoke("changed", """{"by_kind":"system"}""")

        val now = seen.getJSONObject("widget")
        val before = hand
        hand = now
        if (before?.toString() != now.toString()) Widget.draw(context, now)
        val face = "${now.getBoolean("running")} ${now.getString("start")} ${now.getString("title")}"
        if (face != tile) TileService.requestListeningState(context, ComponentName(context, TimerTile::class.java))
        tile = face
        name(context, seen.getJSONObject("words"))
        Sync.plan(context, seen.getBoolean("away"))
        Updates.plan(context, seen.getBoolean("auto_update"))
    }

    /** The one alarm there is: for whatever comes next. */
    private fun ring(context: Context, inMs: Long) {
        val alarms = context.getSystemService(AlarmManager::class.java)
        val wake = PendingIntent.getBroadcast(context, 0, Intent(context, Wake::class.java), PendingIntent.FLAG_IMMUTABLE)
        val at = System.currentTimeMillis() + inMs
        if (exact(context)) alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, wake)
        else alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, wake)
    }

    fun exact(context: Context) =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.S || context.getSystemService(AlarmManager::class.java).canScheduleExactAlarms()

    /** What the icon offers when it is held, in the language of the app. */
    private fun name(context: Context, words: JSONObject) {
        val shortcuts = context.getSystemService(ShortcutManager::class.java)
        val all = listOf(
            Triple("add", R.drawable.plus, """{"add":true}"""),
            Triple("calendar", R.drawable.calendar, """{"view":"calendar"}"""),
            Triple("focus", R.drawable.focus, """{"view":"focus"}"""),
        )
        val there = shortcuts.dynamicShortcuts.map { it.shortLabel.toString() }.toSet()
        if (there == all.map { words.getString(it.first) }.toSet()) return
        shortcuts.dynamicShortcuts = all.mapIndexed { i, (id, icon, target) ->
            ShortcutInfo.Builder(context, id)
                .setShortLabel(words.getString(id))
                .setIcon(picture(context, icon))
                .setIntent(go(context, target))
                .setRank(i)
                .build()
        }
    }

    /** In our colour on white. It has to be a picture: Android takes no icon here
        that is coloured with a tint. */
    private fun picture(context: Context, icon: Int): Icon {
        val dp = context.resources.displayMetrics.density
        // Android cuts its own shape out of this; the middle 66 are always seen.
        val all = (108 * dp).toInt()
        val edge = (32 * dp).toInt()
        val bitmap = Bitmap.createBitmap(all, all, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        canvas.drawColor(context.getColor(R.color.ground_light))
        context.getDrawable(icon)!!.mutate().run {
            setTint(context.getColor(R.color.brand_light))
            setBounds(edge, edge, all - edge, all - edge)
            draw(canvas)
        }
        return Icon.createWithAdaptiveBitmap(bitmap)
    }

    /** Opens the app at a place, given as the UI's own route. */
    fun go(context: Context, target: String): Intent =
        Intent(GO, Uri.fromParts("caliper", target, null), context, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    fun goLater(context: Context, target: String): PendingIntent =
        PendingIntent.getActivity(context, 0, go(context, target), PendingIntent.FLAG_IMMUTABLE)

    const val GO = "app.caliper.GO"
}

/** Android wakes the app: something is due, the phone has started or its clock
    was changed. */
class Wake : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val done = goAsync()
        Core.worker.execute {
            Outside.look(context.applicationContext)
            Core.call("back_up_daily", "{}")
            done.finish()
        }
    }
}

/** A button of a notification or the widget. */
class Answer : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val done = goAsync()
        intent.getStringExtra(TAG)?.let { Notes.remove(context, it) }
        Core.act(context.applicationContext, intent.data?.schemeSpecificPart.orEmpty()) { done.finish() }
    }

    companion object {
        private const val TAG = "tag"

        /** [tag]: the notification that is answered with it. */
        fun later(context: Context, arguments: String, tag: String? = null): PendingIntent {
            val intent = Intent(null, Uri.fromParts("caliper", arguments, null), context, Answer::class.java).putExtra(TAG, tag)
            return PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        }
    }
}
