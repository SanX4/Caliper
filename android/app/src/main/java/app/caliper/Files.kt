package app.caliper

import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import java.io.File
import java.io.IOException
import org.json.JSONObject

/** Files that come from the phone or go there, through Android's own chooser. The
    app sees nothing but what is chosen. */
class Files(private val activity: ComponentActivity) {
    /** What waits for the choice. */
    private var waiting: ((Uri?) -> Unit)? = null
    val asking get() = waiting != null

    private val open = activity.registerForActivityResult(ActivityResultContracts.OpenDocument(), ::chosen)
    private val saveTable = activity.registerForActivityResult(ActivityResultContracts.CreateDocument("text/csv"), ::chosen)
    private val saveCopy = activity.registerForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream"), ::chosen)

    private fun chosen(uri: Uri?) {
        val then = waiting
        waiting = null
        then?.invoke(uri)
    }

    /** Answers with the path of a copy, which the core can read. */
    fun choose(answer: Page.Answered) {
        waiting = { uri ->
            if (uri == null) answer.with(NOWHERE, null)
            else work(answer, { bringIn(uri) }) { answer.with(path(it.path), null) }
        }
        open.launch(arrayOf("*/*"))
    }

    private fun bringIn(uri: Uri): File {
        val copy = passing("chosen")
        val from = activity.contentResolver.openInputStream(uri) ?: throw IOException("The file cannot be opened.")
        from.use { copy.outputStream().use { to -> it.copyTo(to) } }
        // By what is in it: the names other apps give say little.
        val start = ByteArray(DATABASE.length).also { copy.inputStream().use { file -> file.read(it) } }
        val named = passing(if (String(start, Charsets.ISO_8859_1) == DATABASE) "chosen.db" else "chosen.json")
        named.delete()
        if (!copy.renameTo(named)) throw IOException("The file cannot be kept.")
        return named
    }

    fun exportWorklog(params: JSONObject, answer: Page.Answered) = work(answer, {
        val made = ask("worklog_csv", params)
        passing(made.getString("name")).apply { writeText(made.getString("text")) }
    }) { save(it, saveTable, answer) }

    /** A copy of the present state, for a place outside the app. */
    fun copyBackup(answer: Page.Answered) = work(answer, {
        val folder = passing("copy").apply { mkdirs() }
        File(folder, ask("save_copy", JSONObject().put("folder", folder.path)).getString("name"))
    }) { save(it, saveCopy, answer) }

    private fun save(file: File, chooser: ActivityResultLauncher<String>, answer: Page.Answered) {
        waiting = { uri ->
            if (uri == null) answer.with(NOWHERE, null).also { file.delete() }
            else work(answer, {
                val to = activity.contentResolver.openOutputStream(uri, "wt") ?: throw IOException("The file cannot be written.")
                to.use { file.inputStream().use { from -> from.copyTo(it) } }
                file.delete()
                nameOf(uri) ?: file.name
            }) { answer.with(path(it), null) }
        }
        chooser.launch(file.name)
    }

    private fun nameOf(uri: Uri) =
        activity.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
            if (it.moveToFirst()) it.getString(0) else null
        }

    private fun passing(name: String) = File(activity.cacheDir, "${CaliperApp.PASSING}/$name").also { it.parentFile?.mkdirs() }

    private fun path(path: String) = JSONObject().put("path", path).toString()

    /** What the core says went wrong. */
    private class Refused(val error: String) : IOException()

    private fun ask(method: String, params: JSONObject): JSONObject {
        val (value, error) = Core.call(method, params.toString())
        return JSONObject(value ?: throw Refused(error.orEmpty()))
    }

    /** Does the slow part away from the screen, and goes on in front of it. */
    private fun <T> work(answer: Page.Answered, slow: () -> T, then: (T) -> Unit) = Core.worker.execute {
        val done = try {
            val made = slow();
            { then(made) }
        } catch (e: Exception) {
            val error = (e as? Refused)?.error ?: JSONObject().put("code", "file").put("message", e.message ?: "$e").toString();
            { answer.with(null, error) }
        }
        activity.runOnUiThread(done)
    }

    private companion object {
        /** They changed their mind. */
        const val NOWHERE = """{"path":null}"""
        /** What every SQLite file begins with. */
        const val DATABASE = "SQLite format 3"
    }
}
