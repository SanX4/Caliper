package app.caliper

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.util.SizeF
import android.view.View
import android.widget.RemoteViews
import org.json.JSONObject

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
        /** In dp: the edges, the line of the day, the task at hand, one more. */
        private const val EDGE = 12f
        private const val HEAD = 44f
        private const val HAND = 52f
        private const val ROW = 44f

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
                manager.updateAppWidget(id, views(context, day, (rows downTo 0).firstOrNull { height(it) <= high } ?: -1))
            }
        }

        /** With so many more tasks. -1: only the one at hand. */
        private fun height(rows: Int) = if (rows < 0) EDGE + HAND - 14f else EDGE + HEAD + HAND + rows * ROW

        private fun views(context: Context, day: JSONObject, rows: Int): RemoteViews {
            val look = Look(context, day.getString("theme"))
            val all = RemoteViews(context.packageName, R.layout.widget)
            look.ground(all)
            all.setInt(android.R.id.background, "setLayoutDirection", if (day.getBoolean("rtl")) View.LAYOUT_DIRECTION_RTL else View.LAYOUT_DIRECTION_LTR)

            all.setViewVisibility(R.id.head, if (rows < 0) View.GONE else View.VISIBLE)
            all.setTextViewText(R.id.day, day.getString("today"))
            look.text(all, R.id.day, "text")
            all.setTextViewText(R.id.left, day.getString("left"))
            look.text(all, R.id.left, "text_2")
            look.icon(all, R.id.add, "brand")
            all.setOnClickPendingIntent(R.id.head, Outside.goLater(context, """{"view":"today"}"""))
            all.setOnClickPendingIntent(R.id.add, Outside.goLater(context, """{"add":true}"""))

            hand(context, all, look, day)
            all.removeAllViews(R.id.rows)
            for (i in 0 until rows) all.addView(R.id.rows, row(context, look, day.getJSONArray("rows").getJSONObject(i)))
            return all
        }

        private fun hand(context: Context, all: RemoteViews, look: Look, day: JSONObject) {
            val task = if (day.isNull("task")) null else day.getString("task")
            val running = day.getBoolean("running")
            all.setTextViewText(R.id.title, day.getString("title"))
            look.text(all, R.id.title, "text")
            val button = if (task == null) View.INVISIBLE else View.VISIBLE
            all.setViewVisibility(R.id.check, if (task == null) View.GONE else View.VISIBLE)
            all.setViewVisibility(R.id.play, button)
            all.setViewPadding(R.id.open, if (task == null) dp(context, 12) else 0, 0, if (task == null) dp(context, 12) else 0, 0)
            look.icon(all, R.id.check, "faint")

            all.setImageViewResource(R.id.play, if (running) R.drawable.stop else R.drawable.play)
            look.icon(all, R.id.play, if (running) "running" else "brand", always = true)
            look.current(all, R.id.hand, running)

            // Android counts by itself.
            val counts = !day.isNull("at")
            val note = day.getString("note")
            all.setViewVisibility(R.id.note, if (counts || note.isEmpty()) View.GONE else View.VISIBLE)
            all.setTextViewText(R.id.note, note)
            look.text(all, R.id.note, "text_2")
            all.setViewVisibility(R.id.count, if (counts) View.VISIBLE else View.GONE)
            look.text(all, R.id.count, "text_2")
            val base = SystemClock.elapsedRealtime() + day.optLong("at") - System.currentTimeMillis()
            all.setChronometerCountDown(R.id.count, day.optBoolean("down"))
            all.setChronometer(R.id.count, base, null, counts)

            val open = if (task == null) "{}" else JSONObject().put("task", task).toString()
            all.setOnClickPendingIntent(R.id.open, Outside.goLater(context, open))
            if (task == null) return
            all.setOnClickPendingIntent(R.id.check, Answer.later(context, "done:$task", task))
            all.setOnClickPendingIntent(R.id.play, Answer.later(context, if (running) "pause:" else "start:$task"))
        }

        private fun row(context: Context, look: Look, task: JSONObject): RemoteViews {
            val row = RemoteViews(context.packageName, R.layout.widget_row)
            val id = task.getString("id")
            row.setTextViewText(R.id.title, task.getString("title"))
            look.text(row, R.id.title, if (task.getBoolean("late")) "late" else "text")
            row.setTextViewText(R.id.time, task.getString("time"))
            look.text(row, R.id.time, "text_2")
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
            else -> pick(R.color.brand, R.color.brand_light, R.color.brand_dark)
        }

        private fun pick(system: Int, light: Int, dark: Int) = when (theme) {
            "light" -> light
            "dark" -> dark
            else -> system
        }

        fun ground(all: RemoteViews) =
            all.setInt(android.R.id.background, "setBackgroundResource", pick(R.drawable.widget, R.drawable.widget_light, R.drawable.widget_dark))

        fun current(all: RemoteViews, view: Int, on: Boolean) =
            all.setInt(view, "setBackgroundResource", if (on) pick(R.drawable.current, R.drawable.current_light, R.drawable.current_dark) else 0)

        fun text(all: RemoteViews, view: Int, name: String) {
            when {
                own -> all.setTextColor(view, context.getColor(color(name)))
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> all.setColor(view, "setTextColor", color(name))
                else -> all.setTextColor(view, context.getColor(color(name)))
            }
        }

        fun icon(all: RemoteViews, view: Int, name: String, always: Boolean = false) {
            when {
                own -> all.setInt(view, "setColorFilter", context.getColor(color(name)))
                !always -> {}
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> all.setColor(view, "setColorFilter", color(name))
                else -> all.setInt(view, "setColorFilter", context.getColor(color(name)))
            }
        }
    }
}
