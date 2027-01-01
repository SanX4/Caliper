package app.caliper

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import kotlin.concurrent.thread

/** Meets the computer for a moment while the app is closed: once an hour, and
    after a button of a notification or the widget. Android decides when exactly,
    together with what else the phone has to do. */
class Sync : JobService() {
    override fun onStartJob(job: JobParameters): Boolean {
        // Not on Core.worker: whoever waits for a computer must not keep a
        // reminder waiting.
        thread(name = "sync") {
            // Ready once the worker has opened it.
            Core.worker.submit(Runnable {}).get()
            Core.call("link_once", "{}")
            Core.worker.submit(Runnable { Outside.look(applicationContext) }).get()
            jobFinished(job, false)
        }
        return true
    }

    /** What has not got through goes the next time. */
    override fun onStopJob(job: JobParameters) = false

    companion object {
        private const val HOURLY = 1
        private const val SOON = 2
        private const val HOUR = 3_600_000L

        /** Any network, also one without the internet: the computer is in it. */
        private val network = NetworkRequest.Builder().removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN).build()

        private fun of(context: Context, id: Int) =
            JobInfo.Builder(id, ComponentName(context, Sync::class.java)).setRequiredNetwork(network)

        /** [on]: there is a computer, and the user wants it. */
        fun plan(context: Context, on: Boolean) {
            val jobs = context.getSystemService(JobScheduler::class.java)
            val planned = jobs.getPendingJob(HOURLY) != null
            if (on == planned) return
            if (!on) return listOf(HOURLY, SOON).forEach(jobs::cancel)
            jobs.schedule(of(context, HOURLY).setPeriodic(HOUR).setRequiresBatteryNotLow(true).setPersisted(true).build())
        }

        /** Several in a row become one. */
        fun soon(context: Context) {
            val jobs = context.getSystemService(JobScheduler::class.java)
            if (jobs.getPendingJob(HOURLY) != null) jobs.schedule(of(context, SOON).setMinimumLatency(5_000).build())
        }
    }
}
