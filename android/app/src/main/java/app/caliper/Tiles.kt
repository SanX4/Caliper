package app.caliper

import android.annotation.SuppressLint
import android.graphics.drawable.Icon
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService

/** Goes to the app from the panel of quick settings, which closes. */
@SuppressLint("StartActivityAndCollapseDeprecated")
private fun TileService.open(target: String) = unlockAndRun {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) startActivityAndCollapse(Outside.goLater(this, target))
    else @Suppress("DEPRECATION") startActivityAndCollapse(Outside.go(this, target))
}

/** Writes a new task from anywhere. */
class AddTile : TileService() {
    override fun onStartListening() {
        qsTile?.apply { state = Tile.STATE_INACTIVE }?.updateTile()
    }

    override fun onClick() = open("""{"add":true}""")
}

/** Starts the timer for the task at hand, and stops it. */
class TimerTile : TileService() {
    override fun onStartListening() = show()

    override fun onClick() {
        val hand = Outside.hand
        when {
            // The app was away: first see what there is.
            hand == null -> Core.worker.execute {
                Outside.look(applicationContext)
                mainExecutor.execute { if (Outside.hand != null) onClick() }
            }
            hand.getBoolean("running") -> act("pause:")
            hand.isNull("task") -> open("""{"view":"today"}""")
            else -> act("start:${hand.getString("task")}")
        }
    }

    private fun act(arguments: String) = Core.act(applicationContext, arguments) { mainExecutor.execute(::show) }

    private fun show() {
        val hand = Outside.hand
        if (hand == null) {
            Core.worker.execute {
                Outside.look(applicationContext)
                mainExecutor.execute { if (Outside.hand != null) show() }
            }
            return
        }
        // None while nobody looks at it.
        val tile = qsTile ?: return
        val running = hand.getBoolean("running")
        tile.state = if (running) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
        tile.icon = Icon.createWithResource(this, if (running) R.drawable.stop else R.drawable.timer)
        tile.label = hand.getString(if (running) "stop" else "start")
        tile.subtitle = hand.getString("title")
        tile.updateTile()
    }
}
