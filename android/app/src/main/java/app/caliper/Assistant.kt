package app.caliper

import androidx.annotation.RequiresApi
import androidx.appfunctions.AppFunctionAppUnknownException
import androidx.appfunctions.AppFunctionInvalidArgumentException
import androidx.appfunctions.AppFunctionSerializable
import androidx.appfunctions.AppFunctionService
import androidx.appfunctions.AppFunctionDeclaration
import androidx.appfunctions.AppFunctionServiceEntryPoint
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlin.coroutines.suspendCoroutine
import org.json.JSONArray
import org.json.JSONObject

/** The task that was added. */
@AppFunctionSerializable(isDescribedByKDoc = true)
data class AddedTask(
    /** The id of the task. */
    val id: String,
    /** The title of the task. */
    val title: String,
    /** When it is due, as YYYY-MM-DD or YYYY-MM-DDTHH:MM, or empty. */
    val due: String,
)

/** What the assistant of the phone can do here: add, and nothing else. It cannot
    read the list, and what it adds can be undone as everything an AI does. */
@RequiresApi(36)
@AppFunctionServiceEntryPoint(serviceName = "AssistantService", appFunctionXmlFileName = "assistant")
abstract class Assistant : AppFunctionService() {
    /**
     * Adds a task to Caliper, the user's task manager and day planner.
     *
     * @param title What is to be done, in a few words and in the language of the user, without the date.
     * @param due The day it is planned for as YYYY-MM-DD, or with a time as YYYY-MM-DDTHH:MM, in the user's local time. Leave it out when the user names no day.
     * @param estimateMinutes How long it will take in minutes. Leave it out when the user does not say.
     * @param notes More about the task, when the user says more than fits in a title.
     * @return The task that was added.
     */
    @AppFunctionDeclaration(isDescribedByKDoc = true)
    suspend fun addTask(title: String, due: String? = null, estimateMinutes: Int? = null, notes: String? = null): AddedTask {
        if (title.isBlank()) throw AppFunctionInvalidArgumentException("A task needs a title.")
        val task = JSONObject().put("title", title.trim())
        if (!due.isNullOrBlank()) task.put("due", due.trim())
        // What is left out may arrive as zero.
        if (estimateMinutes != null && estimateMinutes > 0) task.put("estimate_min", estimateMinutes)
        if (!notes.isNullOrBlank()) task.put("notes", notes.trim())
        return add(task)
    }

    private suspend fun add(task: JSONObject): AddedTask = suspendCoroutine { then ->
        Core.worker.execute {
            val (value, error, change) = Core.call("assist", JSONObject().put("tasks", JSONArray().put(task)).toString())
            if (value == null) {
                val wrong = JSONObject(error ?: "{}")
                val message = wrong.optString("message")
                then.resumeWithException(if (wrong.optString("code") == "invalid") AppFunctionInvalidArgumentException(message) else AppFunctionAppUnknownException(message))
                return@execute
            }
            if (change != null) {
                Core.listener?.invoke("changed", change)
                Sync.soon(this)
            }
            Outside.look(applicationContext)
            val added = JSONObject(value).getJSONArray("tasks").getJSONObject(0)
            then.resume(AddedTask(added.getString("id"), added.optString("title"), added.optString("due")))
        }
    }
}
