package app.caliper

import android.Manifest
import android.app.ActivityManager
import android.app.usage.UsageStatsManager
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.ConnectivityManager
import android.net.Network
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Process
import android.provider.Settings
import android.util.Log
import android.view.HapticFeedbackConstants
import android.view.ViewTreeObserver
import android.view.inputmethod.InputMethodManager
import android.webkit.WebView
import android.widget.FrameLayout
import androidx.activity.BackEventCompat
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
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

    /** Where the page is to go, until it asks. */
    private var target: String? = null
    private val files = Files(this)
    /** Back in the network at home: the computer may be there again. */
    private val network = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) = meet(true)
    }
    private val askToNotify = registerForActivityResult(ActivityResultContracts.RequestPermission()) {}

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
        // Not again when Android brings back what was there before.
        if (state == null) goTo(intent)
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

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        goTo(intent)
        if (target != null) page?.say("navigate", "{}")
    }

    /** From a notification, the widget, the icon, or a text shared by an app. */
    private fun goTo(intent: Intent) {
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        target = when (intent.action) {
            Outside.GO -> intent.data?.schemeSpecificPart?.takeIf { it != "{}" }
            Intent.ACTION_SEND, "com.google.android.gms.actions.CREATE_NOTE", "android.intent.action.CREATE_NOTE" -> shared(intent)
            Intent.ACTION_VIEW -> code(intent)
            else -> null
        } ?: target
    }

    /** Read from the screen of the computer with the phone's own camera. Any web
        page can hold such a link too, so the page asks before it does anything. */
    private fun code(intent: Intent): String? {
        val link = intent.data?.takeIf { it.isHierarchical } ?: return null
        val code = link.getQueryParameter("c") ?: return null
        return JSONObject().put("view", "connect").put("code", code).put("addresses", link.getQueryParameter("a").orEmpty()).toString()
    }

    /** The computer, while the app is in front. */
    private fun meet(on: Boolean) = Core.worker.execute { Core.call(if (on) "link_open" else "link_close", "{}") }

    /** The first line becomes the title. What does not fit there is kept below. */
    private fun shared(intent: Intent): String? {
        val text = intent.getStringExtra(Intent.EXTRA_TEXT)?.trim().orEmpty()
        val subject = (intent.getStringExtra(Intent.EXTRA_SUBJECT) ?: intent.getStringExtra("com.google.android.gms.actions.extra.NAME"))?.trim().orEmpty()
        val title = subject.ifEmpty { text }.lineSequence().firstOrNull()?.trim()?.take(LONGEST_TITLE).orEmpty()
        if (title.isEmpty()) return null
        return JSONObject().put("add", true).put("text", title).apply { if (text.isNotEmpty() && text != title) put("notes", text) }.toString()
    }

    override fun onStart() {
        super.onStart()
        frame.removeCallbacks(leave)
        show()
        // Calls back at once for the network there is.
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(network)
    }

    private fun show() {
        if (page == null) {
            page = Page(this, this).also { frame.addView(it.view) }
            ViewCompat.requestApplyInsets(frame)
        }
        page?.view?.onResume()
        // Not before there is something to notify of, or nobody would know why.
        Outside.whenItSpeaks = { frame.post(::askOnce) }
        Outside.now(this)
    }

    override fun onStop() {
        super.onStop()
        getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(network)
        meet(false)
        page?.view?.onPause()
        Outside.whenItSpeaks = null
        Outside.now(this)
        Core.worker.execute { Core.call("back_up_daily", "{}") }
        // Whoever looks for a file is still here.
        frame.postDelayed(leave, if (files.asking) 600_000 else 30_000)
    }

    override fun onDestroy() {
        frame.removeCallbacks(leave)
        closePage()
        super.onDestroy()
    }

    override fun lost() {
        closePage()
        if (!isDestroyed && window.decorView.isShown) show()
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
            "type" -> type()
            "tremble" -> tremble(JSONObject(args).optString("kind"))
        }
        return "null"
    }

    override val own = setOf("open_path", "take_target", "choose_backup", "copy_backup", "export_worklog", "phone_state", "phone_settings",
        "update_state", "update_look", "update_install")

    override fun method(name: String, params: JSONObject, answer: Page.Answered) = when (name) {
        "take_target" -> answer.with(target ?: "null", null).also { target = null }
        "choose_backup" -> files.choose(answer)
        "copy_backup" -> files.copyBackup(answer)
        "export_worklog" -> files.exportWorklog(params, answer)
        "phone_state" -> answer.with(state().toString(), null)
        "phone_settings" -> openSettings(params.optString("of")).also { answer.with("null", null) }
        "update_state", "update_look", "update_install" ->
            Updates.method(applicationContext, name) { value, error -> runOnUiThread { answer.with(value, error) } }
        else -> openPath(params.getString("path")).let { answer.with("null", it) }
    }

    /** What may keep a reminder from ringing. */
    private fun state() = JSONObject()
        .put("quiet", Notes.quiet(this))
        .put("inexact", !Outside.exact(this))
        .put("held", held())

    /** The user, or the phone by itself, has stopped the app in the background. */
    private fun held(): Boolean {
        if (getSystemService(ActivityManager::class.java).isBackgroundRestricted) return true
        val newer = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
        return newer && getSystemService(UsageStatsManager::class.java).appStandbyBucket == UsageStatsManager.STANDBY_BUCKET_RESTRICTED
    }

    private fun openSettings(of: String) {
        val app = Uri.fromParts("package", packageName, null)
        val alarms = of == "inexact" && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
        val intent = when {
            of == "quiet" -> Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, packageName)
            alarms -> Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, app)
            else -> Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, app)
        }
        try {
            startActivity(intent)
        } catch (_: ActivityNotFoundException) {
            startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, app))
        }
    }

    /** Whether it may notify. A no is taken for a no; the settings say what is
        missing then. */
    private fun askOnce() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU || !Notes.quiet(this)) return
        val kept = getSharedPreferences("app", MODE_PRIVATE)
        if (kept.getBoolean("asked", false)) return
        kept.edit().putBoolean("asked", true).apply()
        askToNotify.launch(Manifest.permission.POST_NOTIFICATIONS)
    }

    /** Returns what went wrong as JSON, or null. */
    private fun openPath(path: String): String? {
        val link = Uri.parse(path)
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

    /** Brings the keyboard for the field that the page has put the cursor in. The
        window may still be on its way, and a keyboard only comes to one in front. */
    private fun type(tries: Int = 10) {
        val view = page?.view ?: return
        view.requestFocus()
        val keyboard = getSystemService(InputMethodManager::class.java)
        if (view.hasWindowFocus() && keyboard.isActive(view)) keyboard.showSoftInput(view, 0)
        else if (tries > 0) view.postDelayed({ type(tries - 1) }, 50)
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

    private companion object {
        const val LONGEST_TITLE = 200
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
