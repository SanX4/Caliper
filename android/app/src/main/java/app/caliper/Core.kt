package app.caliper

import android.content.Context
import android.os.Build
import android.provider.Settings
import java.util.concurrent.TimeUnit
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.ThreadPoolExecutor
import org.json.JSONObject

/** The part written in Rust, which holds the tasks: crates/mobile. */
object Core {
    init {
        System.loadLibrary("caliper_mobile")
    }

    /** What touches the database runs here, one after another. The thread ends
        when there is nothing to do. */
    val worker =
        ThreadPoolExecutor(1, 1, 10, TimeUnit.SECONDS, LinkedBlockingQueue()).apply { allowCoreThreadTimeOut(true) }

    /** What went wrong as JSON, or null. Opening it again does nothing. */
    fun open(context: Context): String? {
        val persian = context.resources.configuration.locales[0].language == "fa"
        val name = Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME) ?: Build.MODEL
        app = context.applicationContext
        return open(context.filesDir.path, persian, name)
    }

    private lateinit var app: Context

    private external fun open(dir: String, persian: Boolean, name: String): String?

    /** Three texts of JSON: the answer, the error, the change for the screens. */
    external fun call(method: String, params: String): Array<String?>

    /** The page, while there is one: told of what it did not ask for, with the
        name of the event and its JSON. */
    @Volatile
    var listener: ((String, String) -> Unit)? = null

    /** Called by the part in Rust when something came from the computer. */
    @JvmStatic
    fun heard(event: String, json: String) {
        listener?.invoke(event, json)
        if (event == "changed") Outside.soon(app)
    }

    /** Does what a button outside the page asks for, see crates/shell/src/notes.rs. */
    fun act(context: Context, arguments: String, then: () -> Unit = {}) = worker.execute {
        val (_, _, change) = call("act", JSONObject().put("arguments", arguments).toString())
        if (change != null) {
            listener?.invoke("changed", change)
            Sync.soon(context)
        }
        Outside.look(context)
        then()
    }
}
