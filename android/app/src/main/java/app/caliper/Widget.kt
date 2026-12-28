package app.caliper

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.icu.text.DateFormat
import android.icu.util.ULocale
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.util.SizeF
import android.view.Gravity
import android.view.View
import android.widget.RemoteViews
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** The task at hand on the home screen and, where there is room, the rest of the
    day. */
class Widget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = again(context)

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) {
        // Newer ones choose by themselves among the sizes they were given.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) again(context)
    }

    private fun again(context: Context) {
        val done = goAsync()
        Core.worker.execute {
            if (Outside.hand == null) Outside.look(context.applicationContext)
            Outside.hand?.let { draw(context, it) }
            done.finish()
        }
    }

    companion object {
        /** In dp: the edges, the day with its scale, the task at hand, one more. */
        private const val EDGE = 16f
        private const val HEAD = 76f
        private const val HAND = 60f
        private const val ROW = 44f

        /** The spaces on the scale of the day. */
        private const val STEPS = 60

        fun draw(context: Context, day: JSONObject) {
            val manager = AppWidgetManager.getInstance(context)
            val ids = manager.getAppWidgetIds(ComponentName(context, Widget::class.java))
            if (ids.isEmpty()) return
            val rows = day.getJSONArray("rows").length()
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                val sizes = (-1..rows).associate { SizeF(180f, height(it)) to views(context, day, it) }
                manager.updateAppWidget(ids, RemoteViews(sizes))
                return
            }
            for (id in ids) {
                val high = manager.getAppWidgetOptions(id).getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT)
                manager.updateAppWidget(id, views(context, day, fitting(day, high.toFloat())))
            }
        }

        /** With so many more tasks. -1: only the one at hand. */
        private fun height(rows: Int) = when {
            rows < 0 -> HAND
            rows == 0 -> EDGE + HEAD + HAND
            else -> EDGE + HEAD + HAND + 4f + rows * ROW
        }

        /** How many more tasks there is room for. */
        fun fitting(day: JSONObject, high: Float) =
            (day.getJSONArray("rows").length() downTo 0).firstOrNull { height(it) <= high } ?: -1

        fun views(context: Context, day: JSONObject, rows: Int): RemoteViews {
            val look = Look(context, day.getString("theme"))
            val all = RemoteViews(context.packageName, R.layout.widget)
            look.ground(all)
            all.setInt(android.R.id.background, "setLayoutDirection", if (day.getBoolean("rtl")) View.LAYOUT_DIRECTION_RTL else View.LAYOUT_DIRECTION_LTR)

            for (part in listOf(R.id.head, R.id.measure)) all.setViewVisibility(part, if (rows < 0) View.GONE else View.VISIBLE)
            val today = day.getString("day")
            all.setTextViewText(R.id.day, written(day, today, "EEEE"))
            look.text(all, R.id.day, "text")
            all.setTextViewText(R.id.date, written(day, today, "dMMMM"))
            look.text(all, R.id.date, "text_2")
            look.icon(all, R.id.add_disc, "hand")
            look.icon(all, R.id.add_icon, "brand")
            measure(all, look, day)
            all.setOnClickPendingIntent(R.id.head, Outside.goLater(context, """{"view":"today"}"""))
            all.setOnClickPendingIntent(R.id.add, Outside.goLater(context, """{"add":true}"""))

            // Alone it stands in the middle of whatever height there is.
            val edge = dp(context, 8)
            all.setViewPadding(android.R.id.background, edge, if (rows < 0) 0 else edge, edge, if (rows < 0) 0 else edge)
            all.setInt(android.R.id.background, "setGravity", if (rows < 0) Gravity.CENTER_VERTICAL else Gravity.TOP)
            all.setViewVisibility(R.id.rows, if (rows > 0) View.VISIBLE else View.GONE)
            hand(context, all, look, day, alone = rows < 0)
            all.removeAllViews(R.id.rows)
            for (i in 0 until rows) all.addView(R.id.rows, row(context, look, day.getJSONArray("rows").getJSONObject(i), day))
            if (rows == day.getJSONArray("rows").length()) all.addView(R.id.rows, RemoteViews(context.packageName, R.layout.widget_rest))
            return all
        }

        /** How much of the day is done, on the scale and as a number. */
        private fun measure(all: RemoteViews, look: Look, day: JSONObject) {
            val done = day.getInt("done")
            val steps = when (val of = day.getInt("of")) {
                0, done -> STEPS
                // What was begun shows, and only the end is the end.
                else -> (STEPS * done / of).coerceIn(if (done > 0) 1 else 0, STEPS - 1)
            }
            // Each line stands before its space: with the space it is whole.
            all.setInt(R.id.scale_done, "setImageLevel", 10_000 * steps / STEPS)
            look.icon(all, R.id.scale, "faint")
            look.icon(all, R.id.scale_done, "brand")
            all.setTextViewText(R.id.part, day.getString("part"))
            look.text(all, R.id.part, "text_2")
        }

        /** A day as the screens write it (ui/src/lib/i18n.svelte.ts). */
        private fun written(day: JSONObject, date: String, parts: String): String {
            val calendar = if (day.getString("calendar") == "jalali") "persian" else "gregorian"
            val locale = ULocale((if (day.getBoolean("rtl")) "fa_IR" else "en_GB") + "@calendar=$calendar")
            val noon = SimpleDateFormat("yyyy-MM-dd HH", Locale.ROOT).parse("$date 12") ?: Date()
            return DateFormat.getInstanceForSkeleton(parts, locale).format(noon)
        }

        private fun hand(context: Context, all: RemoteViews, look: Look, day: JSONObject, alone: Boolean) {
            val task = if (day.isNull("task")) null else day.getString("task")
            val running = day.getBoolean("running")
            all.setTextViewText(R.id.title, day.getString("title"))
            look.text(all, R.id.title, "text")
            val button = if (task == null) View.INVISIBLE else View.VISIBLE
            all.setViewVisibility(R.id.check, if (task == null) View.GONE else View.VISIBLE)
            all.setViewVisibility(R.id.play, button)
            val side = if (task == null) dp(context, 12) else 0
            all.setViewPadding(R.id.open, side, 0, side, 0)
            look.icon(all, R.id.check, "text_2")
            all.setContentDescription(R.id.check, day.getString("complete"))

            all.setImageViewResource(R.id.play_icon, if (running) R.drawable.stop else R.drawable.play)
            all.setContentDescription(R.id.play, day.getString(if (running) "stop" else "start"))
            look.icon(all, R.id.play_disc, if (running) "running" else "brand")
            look.card(all, R.id.hand, running, bare = alone)

            // Android counts by itself.
            val counts = !day.isNull("at")
            val note = day.getString("note")
            all.setViewVisibility(R.id.note, if (counts || note.isEmpty()) View.GONE else View.VISIBLE)
            all.setTextViewText(R.id.note, note)
            look.text(all, R.id.note, "text_2")
            all.setViewVisibility(R.id.count, if (counts) View.VISIBLE else View.GONE)
            look.text(all, R.id.count, "text")
            val base = SystemClock.elapsedRealtime() + day.optLong("at") - System.currentTimeMillis()
            all.setChronometerCountDown(R.id.count, day.optBoolean("down"))
            all.setChronometer(R.id.count, base, null, counts)

            val open = if (task == null) "{}" else JSONObject().put("task", task).toString()
            all.setOnClickPendingIntent(R.id.open, Outside.goLater(context, open))
            if (task == null) return
            all.setOnClickPendingIntent(R.id.check, Answer.later(context, "done:$task", task))
            all.setOnClickPendingIntent(R.id.play, Answer.later(context, if (running) "pause:" else "start:$task"))
        }

        private fun row(context: Context, look: Look, task: JSONObject, day: JSONObject): RemoteViews {
            val row = RemoteViews(context.packageName, R.layout.widget_row)
            val id = task.getString("id")
            row.setTextViewText(R.id.title, task.getString("title"))
            look.text(row, R.id.title, "text")
            val late = if (task.isNull("late")) null else task.getString("late")
            row.setTextViewText(R.id.time, if (late == null) task.getString("time") else late.ifEmpty { written(day, task.getString("day"), "dMMM") })
            look.text(row, R.id.time, if (late == null) "text_2" else "late")
            row.setContentDescription(R.id.check, day.getString("complete"))
            look.icon(row, R.id.check, "faint")
            row.setOnClickPendingIntent(R.id.check, Answer.later(context, "done:$id", id))
            row.setOnClickPendingIntent(R.id.title, Outside.goLater(context, JSONObject().put("task", id).toString()))
            return row
        }

        private fun dp(context: Context, n: Int) = (n * context.resources.displayMetrics.density).toInt()
    }

    /** The colors. Those of the system change without the app, so they are left to
        the layout; the others are put over them. */
    private class Look(private val context: Context, private val theme: String) {
        private val own = theme != "system"

        private fun color(name: String) = when (name) {
            "text" -> pick(R.color.text, R.color.text_light, R.color.text_dark)
            "text_2" -> pick(R.color.text_2, R.color.text_2_light, R.color.text_2_dark)
            "faint" -> pick(R.color.faint, R.color.faint_light, R.color.faint_dark)
            "running" -> pick(R.color.running, R.color.running_light, R.color.running_dark)
            "late" -> pick(R.color.late, R.color.late_light, R.color.late_dark)
            "hand" -> pick(R.color.hand, R.color.hand_light, R.color.hand_dark)
            else -> pick(R.color.brand, R.color.brand_light, R.color.brand_dark)
        }

        private fun pick(system: Int, light: Int, dark: Int) = when (theme) {
            "light" -> light
            "dark" -> dark
            else -> system
        }

        fun ground(all: RemoteViews) =
            all.setInt(android.R.id.background, "setBackgroundResource", pick(R.drawable.widget, R.drawable.widget_light, R.drawable.widget_dark))

        /** Behind the task at hand. [bare]: only while its time runs. */
        fun card(all: RemoteViews, view: Int, running: Boolean, bare: Boolean) = all.setInt(view, "setBackgroundResource", when {
            running -> pick(R.drawable.current, R.drawable.current_light, R.drawable.current_dark)
            bare -> 0
            else -> pick(R.drawable.hand, R.drawable.hand_light, R.drawable.hand_dark)
        })

        fun text(all: RemoteViews, view: Int, name: String) {
            when {
                own -> all.setTextColor(view, context.getColor(color(name)))
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> all.setColor(view, "setTextColor", color(name))
                else -> all.setTextColor(view, context.getColor(color(name)))
            }
        }

        fun icon(all: RemoteViews, view: Int, name: String) {
            when {
                own -> all.setInt(view, "setColorFilter", context.getColor(color(name)))
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> all.setColor(view, "setColorFilter", color(name))
                else -> all.setInt(view, "setColorFilter", context.getColor(color(name)))
            }
        }
    }
}
