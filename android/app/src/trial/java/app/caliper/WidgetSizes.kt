package app.caliper

import android.app.Activity
import android.os.Bundle
import android.widget.FrameLayout
import android.widget.LinearLayout

/** The widget as it is in every size it can be given, for the checks. */
class WidgetSizes : Activity() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val all = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        setContentView(all)
        Core.worker.execute {
            if (Outside.hand == null) Outside.look(applicationContext)
            val day = Outside.hand ?: return@execute
            runOnUiThread {
                val dp = resources.displayMetrics.density
                all.setPadding(0, (48 * dp).toInt(), 0, 0)
                for ((wide, high) in listOf(180 to 60, 260 to 84, 360 to 100, 180 to 152, 260 to 200)) {
                    val frame = FrameLayout(this)
                    all.addView(frame, LinearLayout.LayoutParams((wide * dp).toInt(), (high * dp).toInt()).apply { topMargin = (10 * dp).toInt() })
                    frame.addView(Widget.views(this, day, Widget.fitting(day, high.toFloat())).apply(this, frame))
                }
            }
        }
    }
}
