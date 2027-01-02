package dev.hastrok.app

import android.content.Intent
import android.os.Bundle
import android.os.SystemClock
import android.view.KeyEvent
import android.view.MotionEvent
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  companion object {
    private const val SHORTCUT = "dev.hastrok.app.SHORTCUT"

    /** The Lenovo pen's button held as the pen touches the screen (PEN_PRESS_CLICK of its key layout). */
    private const val PEN_PRESS_CLICK = 604

    /** The same button pressed without a touch: this is once, and the two keys after it are twice and three times. */
    private const val PEN_CLICK = 600

    var launch: String? = null
  }

  private var page: WebView? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    // Not when the app is only brought back after it was ended: its intent is the one it was first started with
    if (savedInstanceState == null) take(intent)
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    publishShortcuts()
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    if (take(intent)) page?.evaluateJavascript("window.dispatchEvent(new Event('hastrok-launch'))", null)
  }

  private fun take(intent: Intent?): Boolean {
    if (intent == null || intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return false
    launch = intent.getStringExtra(SHORTCUT) ?: return false
    intent.removeExtra(SHORTCUT)
    return true
  }

  // The notification shade and the like take the focus without hiding the app, and the page hears nothing of that by itself
  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    if (!hasFocus) page?.evaluateJavascript("window.dispatchEvent(new Event('blur'))", null)
  }

  // Only the UP counts: the system keeps the DOWN of some of these keys. The touching one comes about 0.1 s after
  // the touch, and the page hears how long ago it was. Of the others it hears how many presses they are
  override fun dispatchKeyEvent(event: KeyEvent): Boolean {
    val touching = event.keyCode == PEN_PRESS_CLICK
    if (!touching && event.keyCode !in PEN_CLICK..PEN_CLICK + 2) return super.dispatchKeyEvent(event)
    if (event.action == KeyEvent.ACTION_UP) {
      val name = if (touching) "hastrok-pen-button" else "hastrok-pen-press"
      val detail = if (touching) SystemClock.uptimeMillis() - event.eventTime else event.keyCode - PEN_CLICK + 1L
      page?.evaluateJavascript("window.dispatchEvent(new CustomEvent('$name', { detail: $detail }))", null)
    }
    return true
  }

  // The page sets fingers aside while the pen is near, and must hear that it has gone: the web view drops the end of
  // a pen's hovering (crbug.com/715114). The same end also comes just before each touch of the pen
  override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
    val tool = event.getToolType(0)
    val pen = tool == MotionEvent.TOOL_TYPE_STYLUS || tool == MotionEvent.TOOL_TYPE_ERASER
    if (pen && event.actionMasked == MotionEvent.ACTION_HOVER_EXIT) {
      val age = SystemClock.uptimeMillis() - event.eventTime
      page?.evaluateJavascript("window.dispatchEvent(new CustomEvent('hastrok-pen-away', { detail: $age }))", null)
    }
    return super.dispatchGenericMotionEvent(event)
  }

  private fun publishShortcuts() {
    val shortcuts = listOf("new" to "新しい白紙", "previous" to "前回のメモ").mapIndexed { rank, (action, label) ->
      ShortcutInfoCompat.Builder(this, action)
        .setShortLabel(label)
        .setIcon(IconCompat.createWithResource(this, R.mipmap.ic_launcher))
        .setIntent(Intent(this, MainActivity::class.java).setAction(Intent.ACTION_VIEW).putExtra(SHORTCUT, action))
        .setRank(rank)
        .build()
    }
    ShortcutManagerCompat.setDynamicShortcuts(this, shortcuts)
  }

  // Each sample of the pen as it arrives: otherwise the web view hands the page one point per frame
  override fun onWebViewCreate(webView: WebView) {
    page = webView
    webView.setOnTouchListener { view, event ->
      val down = event.actionMasked == MotionEvent.ACTION_DOWN || event.actionMasked == MotionEvent.ACTION_POINTER_DOWN
      if (down) {
        val tool = event.getToolType(event.actionIndex)
        if (tool == MotionEvent.TOOL_TYPE_STYLUS || tool == MotionEvent.TOOL_TYPE_ERASER) {
          view.requestUnbufferedDispatch(event)
        }
      }
      false
    }
    // The on-screen keyboard lies over the page, and older web views do not make the page aware of it: the page hears
    // how much of it, from its top, is above the keyboard (CSS px)
    ViewCompat.setOnApplyWindowInsetsListener(webView) { view, insets ->
      val keyboard = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom
      val place = IntArray(2)
      view.getLocationInWindow(place)
      val above = minOf(view.height, view.rootView.height - keyboard - place[1])
      val shown = if (keyboard > 0) (above / view.resources.displayMetrics.density).toInt() else 0
      webView.evaluateJavascript("window.dispatchEvent(new CustomEvent('hastrok-keyboard', { detail: $shown }))", null)
      ViewCompat.onApplyWindowInsets(view, insets)
    }
  }
}
