package app.caliper

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.util.SizeF
import android.util.TypedValue
import android.view.View
import android.widget.RemoteViews
import org.json.JSONObject

/** The task that time runs for, or the next one. A touch opens the app. */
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
        /** In dp. Lower than [TWO_LINES] there is room for one line of the title;
            higher than [HIGHEST] it stays as high as that. */
        private const val TWO_LINES = 76f
        private const val HIGHEST = 112f

        fun draw(context: Context, hand: JSONObject) {
            val manager = AppWidgetManager.getInstance(context)
            val ids = manager.getAppWidgetIds(ComponentName(context, Widget::class.java))
            if (ids.isEmpty()) return
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                val sizes = listOf(40f, TWO_LINES, HIGHEST + 1).associate { SizeF(100f, it) to views(context, hand, it) }
                manager.updateAppWidget(ids, RemoteViews(sizes))
                return
            }
            for (id in ids) {
                val high = manager.getAppWidgetOptions(id).getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT)
                manager.updateAppWidget(id, views(context, hand, high.toFloat()))
            }
        }

        fun views(context: Context, hand: JSONObject, high: Float): RemoteViews {
            val look = Look(context, hand.getString("theme"))
            val all = RemoteViews(context.packageName, R.layout.widget)
            val running = hand.getBoolean("running")
            look.ground(all, running)
            all.setInt(android.R.id.background, "setLayoutDirection", if (hand.getBoolean("rtl")) View.LAYOUT_DIRECTION_RTL else View.LAYOUT_DIRECTION_LTR)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && high > HIGHEST) {
                all.setViewLayoutHeight(android.R.id.background, HIGHEST, TypedValue.COMPLEX_UNIT_DIP)
            }

            look.icon(all, R.id.mark, if (running) "running" else "brand")
            all.setTextViewText(R.id.title, hand.getString("title"))
            all.setInt(R.id.title, "setMaxLines", if (high < TWO_LINES) 1 else 2)
            look.text(all, R.id.title, "text")
            all.setTextViewText(R.id.label, hand.getString("label"))
            look.text(all, R.id.label, if (running) "text" else "text_2")

            // Android counts by itself.
            val counts = !hand.isNull("at")
            all.setViewVisibility(R.id.count, if (counts) View.VISIBLE else View.GONE)
            look.text(all, R.id.count, "text")
            val base = SystemClock.elapsedRealtime() + hand.optLong("at") - System.currentTimeMillis()
            all.setChronometerCountDown(R.id.count, hand.optBoolean("down"))
            all.setChronometer(R.id.count, base, null, counts)

            all.setOnClickPendingIntent(android.R.id.background, Outside.goLater(context, """{"view":"today"}"""))
            return all
        }
    }

    /** The colors. Those of the system change without the app, so they are left to
        the layout; the others are put over them. */
    private class Look(private val context: Context, private val theme: String) {
        private val own = theme != "system"

        private fun color(name: String) = when (name) {
            "text" -> pick(R.color.text, R.color.text_light, R.color.text_dark)
            "text_2" -> pick(R.color.text_2, R.color.text_2_light, R.color.text_2_dark)
            "running" -> pick(R.color.running, R.color.running_light, R.color.running_dark)
            else -> pick(R.color.brand, R.color.brand_light, R.color.brand_dark)
        }

        private fun pick(system: Int, light: Int, dark: Int) = when (theme) {
            "light" -> light
            "dark" -> dark
            else -> system
        }

        fun ground(all: RemoteViews, running: Boolean) = all.setInt(
            android.R.id.background, "setBackgroundResource",
            if (running) pick(R.drawable.current, R.drawable.current_light, R.drawable.current_dark)
            else pick(R.drawable.widget, R.drawable.widget_light, R.drawable.widget_dark),
        )

        fun text(all: RemoteViews, view: Int, name: String) = paint(all, view, "setTextColor", name)

        fun icon(all: RemoteViews, view: Int, name: String) = paint(all, view, "setColorFilter", name)

        private fun paint(all: RemoteViews, view: Int, with: String, name: String) {
            if (!own && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) all.setColor(view, with, color(name))
            else all.setInt(view, with, context.getColor(color(name)))
        }
    }
}
