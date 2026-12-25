package app.caliper

import android.app.Application

class CaliperApp : Application() {
    override fun onCreate() {
        super.onCreate()
        // Ready by the time the page asks for it.
        Core.worker.execute { Core.open(this) }
    }
}
