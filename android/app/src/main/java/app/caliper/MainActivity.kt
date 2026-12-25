package app.caliper

import android.os.Bundle
import android.os.Process
import android.util.Log
import android.view.ViewTreeObserver
import android.webkit.WebView
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import org.json.JSONObject

class MainActivity : ComponentActivity(), Page.Shell {
    private lateinit var frame: FrameLayout
    private var page: Page? = null
    private var ready = false
    /** Back within moments, it is all as it was. Later it must not cost memory,
        and the web view keeps most of its own until the process ends. What the
        app still has to do then, Android starts it for. */
    private val leave = Runnable { Core.worker.execute { Process.killProcess(Process.myPid()) } }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        enableEdgeToEdge()
        WebView.setWebContentsDebuggingEnabled(BuildConfig.TRIAL)
        frame = FrameLayout(this)
        setContentView(frame)
        ViewCompat.setOnApplyWindowInsetsListener(frame) { _, insets ->
            tellInsets(insets)
            // The page leaves the room itself, so the web view must not.
            WindowInsetsCompat.CONSUMED
        }
        // The first picture is the finished page.
        frame.viewTreeObserver.addOnPreDrawListener(object : ViewTreeObserver.OnPreDrawListener {
            override fun onPreDraw(): Boolean {
                if (ready) frame.viewTreeObserver.removeOnPreDrawListener(this)
                return ready
            }
        })
    }

    override fun onStart() {
        super.onStart()
        frame.removeCallbacks(leave)
        if (page == null) {
            page = Page(this, this).also { frame.addView(it.view) }
            ViewCompat.requestApplyInsets(frame)
        }
        page?.view?.onResume()
    }

    override fun onStop() {
        super.onStop()
        page?.view?.onPause()
        frame.postDelayed(leave, 30_000)
    }

    override fun onDestroy() {
        frame.removeCallbacks(leave)
        closePage()
        super.onDestroy()
    }

    override fun lost() {
        closePage()
        if (!isDestroyed && window.decorView.isShown) onStart()
    }

    private fun closePage() {
        val old = page ?: return
        page = null
        frame.removeView(old.view)
        old.close()
    }

    override fun command(name: String, args: String): String {
        when (name) {
            "ui_ready" -> {
                ready = true
                frame.invalidate()
                reportFullyDrawn()
                if (BuildConfig.TRIAL) Log.i("Caliper", "ready")
            }
            "paint_caption" -> {
                val dark = JSONObject(args).optBoolean("dark")
                val clear = android.graphics.Color.TRANSPARENT
                val style = if (dark) SystemBarStyle.dark(clear) else SystemBarStyle.light(clear, clear)
                enableEdgeToEdge(style, style)
            }
        }
        return "null"
    }

    private fun tellInsets(insets: WindowInsetsCompat) {
        val sides = insets.getInsets(
            WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime(),
        )
        val px = resources.displayMetrics.density
        val json = JSONObject()
            .put("top", sides.top / px)
            .put("right", sides.right / px)
            .put("bottom", sides.bottom / px)
            .put("left", sides.left / px)
        page?.say("insets", json.toString(), stands = true)
    }
}
