package app.caliper

import android.app.Application
import java.io.File

class CaliperApp : Application() {
    override fun onCreate() {
        super.onCreate()
        // Ready by the time the page asks for it.
        Core.worker.execute {
            Core.open(this)
            // Copies on their way in or out, left from an earlier time.
            File(cacheDir, PASSING).deleteRecursively()
        }
    }

    companion object {
        const val PASSING = "passing"
    }
}
