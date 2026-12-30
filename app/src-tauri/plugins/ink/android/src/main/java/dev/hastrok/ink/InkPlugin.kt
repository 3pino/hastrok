package dev.hastrok.ink

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Process
import android.os.SystemClock
import android.provider.Settings
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.ink.authoring.InProgressStrokeId
import androidx.ink.authoring.InProgressStrokesFinishedListener
import androidx.ink.authoring.InProgressStrokesView
import androidx.ink.brush.Brush
import androidx.ink.brush.StockBrushes
import androidx.ink.strokes.Stroke
import androidx.input.motionprediction.MotionEventPredictor
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

/** What the web side wants from the pen. Lengths are in px of the web view. */
@InvokeArg
class ConfigureArgs {
    var enabled: Boolean = false
    var color: String = "#202124"
    var size: Float = 4f
    var pressure: Boolean = true
    var left: Float = 0f
    var top: Float = 0f
    var right: Float = 0f
    var bottom: Float = 0f
}

@InvokeArg
class RemoveArgs {
    var token: Int = 0
}

/**
 * While enabled, the pen's touches in the writing area do not reach the web view: the line is drawn here
 * (front buffer, with motion prediction) and its points are handed to the web side when the pen lifts.
 * The web side draws the line itself and then asks to remove the one drawn here.
 */
@TauriPlugin
class InkPlugin(private val activity: Activity) : Plugin(activity), InProgressStrokesFinishedListener {
    private var webView: WebView? = null
    private var ink: InProgressStrokesView? = null
    private var predictor: MotionEventPredictor? = null
    private var config = ConfigureArgs()
    private var brush: Brush? = null

    private var pointer = -1
    private var stroke: InProgressStrokeId? = null

    /** The rest of this touch gesture belongs to the pen, the web view does not see it. */
    private var swallow = false
    private var startTime = 0L
    private val points = ArrayList<Float>()

    private var nextToken = 1
    private val tokens = HashMap<Int, InProgressStrokeId>()
    private val finished = HashSet<InProgressStrokeId>()
    private val unwanted = HashSet<InProgressStrokeId>()

    override fun load(webView: WebView) {
        super.load(webView)
        this.webView = webView
        webView.setOnTouchListener { v, event -> touch(v, event) }
    }

    /** How long ago this app's process started. */
    @Command
    fun started(invoke: Invoke) {
        val result = JSObject()
        result.put("sinceStartMs", SystemClock.elapsedRealtime() - Process.getStartElapsedRealtime())
        invoke.resolve(result)
    }

    /** Android's page where the user allows the access to all files, for when Shizuku cannot grant it. */
    @Command
    fun allFilesPage(invoke: Invoke) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            activity.startActivity(
                Intent(
                    Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                    Uri.parse("package:${activity.packageName}"),
                ),
            )
        }
        invoke.resolve()
    }

    @Command
    fun configure(invoke: Invoke) {
        val args = invoke.parseArgs(ConfigureArgs::class.java)
        activity.runOnUiThread {
            config = args
            // Nothing of Jetpack Ink is loaded until the native pen is asked for, so that the launch stays the same
            if (args.enabled) {
                attach()
                val family = if (args.pressure) StockBrushes.pressurePen() else StockBrushes.marker()
                brush = Brush.createWithColorIntArgb(family, Color.parseColor(args.color), args.size, 0.1f)
            }
            invoke.resolve()
        }
    }

    @Command
    fun remove(invoke: Invoke) {
        val args = invoke.parseArgs(RemoveArgs::class.java)
        activity.runOnUiThread {
            tokens.remove(args.token)?.let { unwanted.add(it) }
            drain()
            invoke.resolve()
        }
    }

    override fun onStrokesFinished(strokes: Map<InProgressStrokeId, Stroke>) {
        finished.addAll(strokes.keys)
        drain()
    }

    /** Take away the native lines that are both finished and drawn by the web side. */
    private fun drain() {
        val done = unwanted.filter { it in finished }.toSet()
        if (done.isEmpty()) return
        ink?.removeFinishedStrokes(done)
        unwanted.removeAll(done)
        finished.removeAll(done)
    }

    private fun attach() {
        val web = webView ?: return
        if (ink != null) return
        val parent = web.parent as? ViewGroup ?: return
        val view = InProgressStrokesView(activity)
        parent.addView(
            view,
            ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT),
        )
        view.addFinishedStrokesListener(this)
        view.eagerInit()
        ink = view
        predictor = MotionEventPredictor.newInstance(web)
    }

    private fun wants(e: MotionEvent, index: Int): Boolean {
        // The barrel button and the eraser end stay with the web side, which erases with them
        val buttons = MotionEvent.BUTTON_STYLUS_PRIMARY or MotionEvent.BUTTON_SECONDARY
        return config.enabled &&
            e.getToolType(index) == MotionEvent.TOOL_TYPE_STYLUS &&
            e.buttonState and buttons == 0 &&
            e.getX(index) >= config.left && e.getX(index) <= config.right &&
            e.getY(index) >= config.top && e.getY(index) <= config.bottom
    }

    private fun append(x: Float, y: Float, pressure: Float, time: Long) {
        points.add(x)
        points.add(y)
        points.add(pressure.coerceIn(0f, 1f))
        points.add((time - startTime).toFloat())
    }

    private fun touch(view: View, e: MotionEvent): Boolean {
        val index = e.actionIndex
        val down = e.actionMasked == MotionEvent.ACTION_DOWN || e.actionMasked == MotionEvent.ACTION_POINTER_DOWN
        // Each sample of the pen as it arrives: otherwise the web view hands the page one point per frame
        if (down && e.getToolType(index) == MotionEvent.TOOL_TYPE_STYLUS) view.requestUnbufferedDispatch(e)
        val ink = ink ?: return false
        return when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val brush = brush
                if (stroke != null || swallow || brush == null || !wants(e, index)) return swallow
                if (e.actionMasked == MotionEvent.ACTION_POINTER_DOWN) {
                    // The web view already follows the hand: end that gesture for it
                    val cancel = MotionEvent.obtain(e)
                    cancel.action = MotionEvent.ACTION_CANCEL
                    view.onTouchEvent(cancel)
                    cancel.recycle()
                }
                predictor?.record(e)
                pointer = e.getPointerId(index)
                stroke = ink.startStroke(e, pointer, brush)
                swallow = true
                points.clear()
                startTime = e.eventTime
                append(e.getX(index), e.getY(index), e.getPressure(index), e.eventTime)
                true
            }
            MotionEvent.ACTION_MOVE -> {
                val id = stroke ?: return swallow
                val i = e.findPointerIndex(pointer)
                if (i < 0) return true
                predictor?.record(e)
                val predicted = predictor?.predict()
                ink.addToStroke(e, pointer, id, predicted)
                predicted?.recycle()
                for (h in 0 until e.historySize) {
                    append(e.getHistoricalX(i, h), e.getHistoricalY(i, h), e.getHistoricalPressure(i, h), e.getHistoricalEventTime(h))
                }
                append(e.getX(i), e.getY(i), e.getPressure(i), e.eventTime)
                true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val mine = swallow
                val id = stroke
                if (id != null && e.getPointerId(index) == pointer) {
                    // The lift itself often reports no pressure: keep the last one
                    val lifted = e.getPressure(index)
                    append(e.getX(index), e.getY(index), if (lifted > 0f) lifted else points[points.size - 2], e.eventTime)
                    ink.finishStroke(e, pointer, id)
                    val token = nextToken++
                    tokens[token] = id
                    stroke = null
                    webView?.evaluateJavascript(
                        "window.__hastrokInk && window.__hastrokInk({token:$token,points:[${points.joinToString(",")}]})",
                        null,
                    )
                }
                if (e.actionMasked == MotionEvent.ACTION_UP) swallow = false
                mine
            }
            MotionEvent.ACTION_CANCEL -> {
                val mine = swallow
                stroke?.let { ink.cancelStroke(it, e) }
                stroke = null
                swallow = false
                mine
            }
            else -> swallow
        }
    }
}
