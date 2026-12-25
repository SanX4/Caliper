package app.caliper

import android.annotation.SuppressLint
import android.app.Activity
import android.net.Uri
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebViewCompat
import java.io.IOException
import org.json.JSONObject

/** The screens in a web view, and the talk with them: ui/src/lib/host.ts. */
@SuppressLint("SetJavaScriptEnabled")
class Page(private val activity: Activity, private val shell: Shell) {
    /** What the page asks the app itself for. Called on the main thread. */
    interface Shell {
        fun command(name: String, args: String): String
        /** What the core cannot do, because it needs Android. */
        val own: Set<String>
        /** Does one of them, and answers on the main thread once it is done. */
        fun method(name: String, params: JSONObject, answer: Answered)
        /** The page has gone, for want of memory: make another. */
        fun lost()
    }

    /** The answer as JSON, or else what went wrong, as the core says it. */
    fun interface Answered {
        fun with(value: String?, error: String?)
    }

    val view = WebView(activity)
    private var port: JavaScriptReplyProxy? = null
    /** What holds until it is said anew, for a page that begins to listen. */
    private val standing = LinkedHashMap<String, String>()
    private val hears = { event: String, json: String -> view.post { say(event, json) }; Unit }

    init {
        view.settings.javaScriptEnabled = true
        view.settings.domStorageEnabled = true
        view.settings.allowFileAccess = false
        view.settings.allowContentAccess = false
        view.setBackgroundColor(activity.getColor(R.color.background))
        view.isVerticalScrollBarEnabled = false
        view.isHorizontalScrollBarEnabled = false
        view.overScrollMode = WebView.OVER_SCROLL_NEVER
        view.webViewClient = Client()
        WebViewCompat.addWebMessageListener(view, "caliperHost", setOf(ORIGIN)) { _, message, _, _, reply ->
            heard(message.data ?: return@addWebMessageListener, reply)
        }
        view.loadUrl("$ORIGIN/index.html")
        Core.listener = hears
    }

    fun say(event: String, json: String, stands: Boolean = false) {
        if (stands) standing[event] = json
        port?.postMessage("!$event\n$json")
    }

    fun close() {
        port = null
        if (Core.listener === hears) Core.listener = null
        view.destroy()
    }

    private fun heard(message: String, reply: JavaScriptReplyProxy) {
        if (port !== reply) {
            port = reply
            standing.forEach { (event, json) -> say(event, json) }
        }
        val end = message.indexOf('\n')
        val head = message.substring(0, end).split(' ')
        val args = message.substring(end + 1)
        if (head[1] != "rpc") {
            reply.postMessage("+${head[0]}\n${shell.command(head[1], args)}")
            return
        }
        if (head[2] in shell.own) {
            shell.method(head[2], JSONObject(args)) { value, error -> answer(reply, head[0], value, error) }
            return
        }
        Core.worker.execute {
            val (value, error, change) = Core.call(head[2], args)
            view.post {
                answer(reply, head[0], value, error)
                if (change == null) return@post
                if (port === reply) say("changed", change)
                Outside.soon(activity.applicationContext)
            }
        }
    }

    private fun answer(reply: JavaScriptReplyProxy, id: String, value: String?, error: String?) {
        if (port === reply) reply.postMessage(if (error != null) "-$id\n$error" else "+$id\n$value")
    }

    private inner class Client : WebViewClient() {
        override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
            val path = request.url.path?.trimStart('/').orEmpty()
            // Nothing in the app comes from the network.
            return try {
                WebResourceResponse(typeOf(path), "utf-8", activity.assets.open("ui/$path"))
            } catch (_: IOException) {
                WebResourceResponse("text/plain", "utf-8", 404, "Not found", null, null)
            }
        }

        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) =
            request.url.host != Uri.parse(ORIGIN).host

        override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
            shell.lost()
            return true
        }
    }

    private companion object {
        /** Kept free by Google for pages that are inside an app. */
        const val ORIGIN = "https://appassets.androidplatform.net"

        fun typeOf(path: String) = when (path.substringAfterLast('.')) {
            "html" -> "text/html"
            "js" -> "text/javascript"
            "css" -> "text/css"
            "svg" -> "image/svg+xml"
            "woff2" -> "font/woff2"
            "png" -> "image/png"
            "webp" -> "image/webp"
            else -> "application/octet-stream"
        }
    }
}
