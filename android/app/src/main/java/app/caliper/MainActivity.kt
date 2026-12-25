package app.caliper

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Process
import android.util.Log
import android.view.HapticFeedbackConstants
import android.view.ViewTreeObserver
import android.webkit.WebView
import android.widget.FrameLayout
import androidx.activity.BackEventCompat
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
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

    /** On while something in the page is there to go back from. The page shows
        how far the finger is: ui/src/lib/layers.svelte.ts. */
    private val back = object : OnBackPressedCallback(false) {
        override fun handleOnBackProgressed(backEvent: BackEventCompat) = step("move", backEvent.progress)
        override fun handleOnBackCancelled() = step("cancel")
        override fun handleOnBackPressed() = step("done")

        private fun step(name: String, part: Float = 0f) {
            page?.say("back", """{"step":"$name","part":$part}""")
        }
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        onBackPressedDispatcher.addCallback(this, back)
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
        back.isEnabled = false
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
            "layers" -> back.isEnabled = JSONObject(args).optBoolean("any")
            "tremble" -> tremble(JSONObject(args).optString("kind"))
        }
        return "null"
    }

    override val own = setOf("open_path")

    override fun method(name: String, params: JSONObject): String? {
        val link = Uri.parse(params.getString("path"))
        // Text in a task may come from others: only what leads out of the app.
        val fits = link.scheme?.lowercase() in setOf("http", "https", "mailto", "tel")
        return try {
            if (!fits) throw ActivityNotFoundException("Only links can be opened here.")
            startActivity(Intent(if (link.scheme == "tel") Intent.ACTION_DIAL else Intent.ACTION_VIEW, link))
            null
        } catch (e: ActivityNotFoundException) {
            JSONObject().put("code", "not_opened").put("message", e.message).toString()
        }
    }

    private fun tremble(kind: String) {
        val newer = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
        val newest = Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE
        frame.performHapticFeedback(
            when (kind) {
                "lift" -> if (newest) HapticFeedbackConstants.DRAG_START else HapticFeedbackConstants.LONG_PRESS
                "drop" -> if (newer) HapticFeedbackConstants.GESTURE_END else HapticFeedbackConstants.CLOCK_TICK
                "done" -> if (newer) HapticFeedbackConstants.CONFIRM else HapticFeedbackConstants.VIRTUAL_KEY
                else -> if (newest) HapticFeedbackConstants.SEGMENT_TICK else HapticFeedbackConstants.CLOCK_TICK
            },
        )
    }

    private fun tellInsets(insets: WindowInsetsCompat) {
        val sides = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
        val px = resources.displayMetrics.density
        val json = JSONObject()
            .put("top", sides.top / px)
            .put("right", sides.right / px)
            .put("bottom", sides.bottom / px)
            .put("left", sides.left / px)
        page?.say("insets", json.toString(), stands = true)
        page?.say("keyboard", "${insets.getInsets(WindowInsetsCompat.Type.ime()).bottom / px}", stands = true)
    }
}
