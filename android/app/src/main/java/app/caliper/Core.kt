package app.caliper

import android.content.Context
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
        return open(context.filesDir.path, persian)
    }

    private external fun open(dir: String, persian: Boolean): String?

    /** Three texts of JSON: the answer, the error, the change for the screens. */
    external fun call(method: String, params: String): Array<String?>

    /** The page, while there is one: told of every change that it did not ask for. */
    @Volatile
    var listener: ((String) -> Unit)? = null

    /** Does what a button outside the page asks for, see crates/shell/src/notes.rs. */
    fun act(context: Context, arguments: String, then: () -> Unit = {}) = worker.execute {
        val (_, _, change) = call("act", JSONObject().put("arguments", arguments).toString())
        if (change != null) listener?.invoke(change)
        Outside.look(context)
        then()
    }
}
