package app.caliper

import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.content.pm.PackageInstaller.SessionParams
import android.os.Build
import android.os.SystemClock
import android.util.Log
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.io.OutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread
import org.json.JSONObject

/** New versions of the app: looks for one in the releases on GitHub, brings it
    here, and has Android put it in place. Android takes only what is signed with
    the key of the version that is there. */
object Updates {
    /** The words of the screens for it: ui/src/lib/update.svelte.ts. */
    private class Problem(val name: String) : IOException(name)

    private class Offer(val version: String, val path: String, val file: File, val sha256: String)

    private val busy = AtomicBoolean()
    private var step = "none"
    private var version: String? = null
    private var percent = 0
    private var problem: String? = null
    private var recalled = false
    /** When it was last tried, in the clock of the phone since its start. */
    private var tried = 0L

    private const val LOOKED = "update_looked"
    private const val TRIED = "update_tried"
    private const val DAY = 86_400_000L
    private const val HOUR = 3_600_000L
    private const val LIST = "list"

    private fun folder(context: Context) = File(context.cacheDir, "update")
    private fun kept(context: Context) = context.getSharedPreferences("app", Context.MODE_PRIVATE)

    @Synchronized
    private fun state(context: Context) = JSONObject()
        .put("can", true)
        .put("step", step)
        .put("version", version ?: JSONObject.NULL)
        .put("percent", percent)
        .put("problem", problem ?: JSONObject.NULL)
        .put("looked_ms", kept(context).getLong(LOOKED, 0).takeIf { it > 0 } ?: JSONObject.NULL)
        .put("releases", about("").getString("releases"))

    @Synchronized
    private fun set(context: Context, step: String, version: String? = null, percent: Int = 0, problem: String? = null) {
        this.step = step
        this.version = version
        this.percent = percent
        this.problem = problem
        Core.listener?.invoke("update", state(context).toString())
    }

    /** What the page asks for. */
    fun method(context: Context, name: String, answer: (String?, String?) -> Unit) {
        thread(name = "update") {
            when (name) {
                "update_look" -> {
                    // Said at once: the rest comes as news.
                    answer(state(context).toString(), null)
                    look(context)
                }
                "update_install" -> try {
                    install(context, true)
                    answer("true", null)
                } catch (e: Exception) {
                    answer(null, JSONObject().put("code", "file").put("message", e.message ?: "$e").toString())
                }
                else -> {
                    recall(context)
                    answer(state(context).toString(), null)
                }
            }
        }
    }

    private fun about(list: String): JSONObject {
        val (value, error) = Core.call("newer_version", JSONObject().put("list", list).put("now", BuildConfig.VERSION_NAME).toString())
        return JSONObject(value ?: throw IOException(error))
    }

    private fun offer(context: Context, list: String) = about(list).optJSONObject("offer")?.let {
        Offer(it.getString("version"), it.getString("path"), File(folder(context), it.getString("file")), it.getString("sha256"))
    }

    /** What an earlier look has left, if it is whole and still newer. */
    private fun waiting(context: Context): Offer? {
        val list = File(folder(context), LIST).takeIf { it.isFile } ?: return null
        val offer = offer(context, list.readText()) ?: return null
        return offer.takeIf { it.file.isFile && hash(it.file) == it.sha256 }
    }

    private fun recall(context: Context) {
        if (recalled || !busy.compareAndSet(false, true)) return
        recalled = true
        try {
            val offer = waiting(context)
            if (offer != null) set(context, "ready", offer.version, 100) else folder(context).deleteRecursively()
        } finally {
            busy.set(false)
        }
    }

    /** Looks, and brings what is new. What already waits goes on doing so until
        there is a newer one. */
    fun look(context: Context) {
        if (!busy.compareAndSet(false, true)) return
        recalled = true
        tried = SystemClock.elapsedRealtime()
        val waits = version.takeIf { step == "ready" }
        try {
            if (waits == null) set(context, "looking")
            val offer = fetch(context)
            kept(context).edit().putLong(LOOKED, System.currentTimeMillis()).apply()
            if (offer == null) set(context, "none")
            else if (offer.version != waits) set(context, "ready", offer.version, 100)
        } catch (e: Exception) {
            Log.w("Caliper", "no update: $e")
            if (waits == null || waiting(context) == null) set(context, "none", problem = (e as? Problem)?.name ?: "away")
        } finally {
            busy.set(false)
        }
    }

    private fun fetch(context: Context): Offer? {
        val about = about("")
        val list = ByteArrayOutputStream().also { get(about, about.getString("list"), it, 64 shl 10) {} }.toString("UTF-8")
        val offer = offer(context, list)
        if (offer != null && waiting(context)?.sha256 == offer.sha256) return offer
        val folder = folder(context)
        folder.deleteRecursively()
        if (offer == null) return null
        if (!folder.mkdirs()) throw Problem("write")
        set(context, "loading", offer.version)
        try {
            offer.file.outputStream().use { file ->
                get(about, offer.path, file, about.getLong("largest")) { if (it != percent) set(context, "loading", offer.version, it) }
            }
            if (hash(offer.file) != offer.sha256) throw Problem("broken")
            File(folder, LIST).writeText(list)
        } catch (e: Exception) {
            folder.deleteRecursively()
            throw e
        }
        return offer
    }

    private fun get(about: JSONObject, path: String, to: OutputStream, largest: Number, seen: (Int) -> Unit) {
        val from = BuildConfig.RELEASES.ifEmpty { about.getString("releases") }
        val connection = URL("$from/$path").openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = 15_000
            connection.readTimeout = 30_000
            connection.setRequestProperty("User-Agent", "Caliper/${BuildConfig.VERSION_NAME}")
            if (connection.responseCode != HttpURLConnection.HTTP_OK) throw Problem("away")
            val size = connection.contentLengthLong
            val piece = ByteArray(64 shl 10)
            var all = 0L
            connection.inputStream.use {
                while (true) {
                    val length = it.read(piece)
                    if (length < 0) break
                    all += length
                    if (all > largest.toLong()) throw Problem("broken")
                    try {
                        to.write(piece, 0, length)
                    } catch (_: IOException) {
                        throw Problem("write")
                    }
                    if (size > 0) seen((all * 100 / size).toInt())
                }
            }
        } finally {
            connection.disconnect()
        }
    }

    private fun hash(file: File): String {
        val digest = MessageDigest.getInstance("SHA-256")
        file.inputStream().use {
            val piece = ByteArray(64 shl 10)
            while (true) {
                val length = it.read(piece)
                if (length < 0) break
                digest.update(piece, 0, length)
            }
        }
        return digest.digest().joinToString("") { "%02x".format(it) }
    }

    /** Hands it to Android, which says in [Installed] how it went.
        [byHand]: somebody is there to be asked. */
    fun install(context: Context, byHand: Boolean) {
        val offer = waiting(context) ?: throw IOException("There is no new version here.")
        val installer = context.packageManager.packageInstaller
        // Left from a time before: nobody has answered.
        installer.mySessions.forEach { installer.abandonSession(it.sessionId) }
        val params = SessionParams(SessionParams.MODE_FULL_INSTALL)
        params.setAppPackageName(context.packageName)
        params.setSize(offer.file.length())
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) params.setRequireUserAction(SessionParams.USER_ACTION_NOT_REQUIRED)
        val id = installer.createSession(params)
        installer.openSession(id).use { session ->
            session.openWrite("app", 0, offer.file.length()).use { to ->
                offer.file.inputStream().use { it.copyTo(to) }
                session.fsync(to)
            }
            val intent = Intent(context, Installed::class.java).putExtra(Installed.BY_HAND, byHand)
            // Android puts its answer into it.
            val change = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
            val told = PendingIntent.getBroadcast(context, id, intent, change or PendingIntent.FLAG_UPDATE_CURRENT)
            if (!byHand) kept(context).edit().putString(TRIED, offer.version).apply()
            session.commit(told.intentSender)
        }
    }

    /** It was not put in place. [failed]: not because somebody said no. */
    fun stays(context: Context, failed: Boolean) {
        val offer = waiting(context)
        set(context, if (offer == null) "none" else "ready", offer?.version, if (offer == null) 0 else 100, if (failed) "failed" else null)
    }

    /** Only what has put this version in place may do it again without asking,
        and only from Android 12 on. Once for each version. */
    private fun mayAlone(context: Context) =
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
            context.packageManager.getInstallSourceInfo(context.packageName).installingPackageName == context.packageName &&
            kept(context).getString(TRIED, null) != version

    /** Once a day, whenever it suits the phone. */
    fun plan(context: Context, on: Boolean) {
        val jobs = context.getSystemService(JobScheduler::class.java)
        if (!on) return jobs.cancel(DAILY)
        if (jobs.getPendingJob(DAILY) == null) {
            val job = JobInfo.Builder(DAILY, ComponentName(context, Daily::class.java))
                .setPeriodic(DAY)
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_NOT_ROAMING)
                .setRequiresBatteryNotLow(true)
                .setPersisted(true)
            jobs.schedule(job.build())
        }
        // Some phones put off for days what is to happen while an app is closed.
        val looked = kept(context).getLong(LOOKED, 0)
        val again = tried == 0L || SystemClock.elapsedRealtime() - tried > HOUR
        if (Core.listener != null && again && System.currentTimeMillis() - looked !in 0..2 * DAY) {
            thread(name = "update") { look(context) }
        }
    }

    /** [Sync] has the numbers before. */
    private const val DAILY = 3

    class Daily : JobService() {
        override fun onStartJob(job: JobParameters): Boolean {
            thread(name = "update") {
                // Ready once the worker has opened it.
                Core.worker.submit(Runnable {}).get()
                look(applicationContext)
                try {
                    // Not from under somebody's hands.
                    if (step == "ready" && Core.listener == null && mayAlone(applicationContext)) install(applicationContext, false)
                } catch (e: Exception) {
                    Log.w("Caliper", "not updated: $e")
                }
                jobFinished(job, false)
            }
            return true
        }

        override fun onStopJob(job: JobParameters) = false
    }
}

/** What Android says about an update that it was given. */
class Installed : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val byHand = intent.getBooleanExtra(BY_HAND, false)
        when (val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_SUCCESS -> {}
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                @Suppress("DEPRECATION") // The new one has a fault in Android 13.
                val question = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
                if (byHand && question != null) context.startActivity(question.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                else context.packageManager.packageInstaller.abandonSession(intent.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, 0))
            }
            else -> {
                Log.w("Caliper", "not updated: $status ${intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}")
                val done = goAsync()
                Core.worker.execute {
                    if (byHand) Updates.stays(context.applicationContext, status != PackageInstaller.STATUS_FAILURE_ABORTED)
                    done.finish()
                }
            }
        }
    }

    companion object {
        const val BY_HAND = "by_hand"
    }
}
