package dev.hastrok.app

import android.content.Intent
import android.os.Bundle
import android.view.KeyEvent
import android.view.MotionEvent
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat

class MainActivity : TauriActivity() {
  companion object {
    private const val SHORTCUT = "dev.hastrok.app.SHORTCUT"

    /** What a shortcut asked for, until the page takes it. */
    var launch: String? = null
  }

  private var page: WebView? = null
  private val pen by lazy { PenLog(this) }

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

  /** What a long press on the app's icon offers. */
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

  // What the pen's buttons send, recorded until they are given something to do
  override fun dispatchKeyEvent(event: KeyEvent): Boolean {
    pen.key(event)
    return super.dispatchKeyEvent(event)
  }

  override fun dispatchTouchEvent(event: MotionEvent): Boolean {
    pen.motion("touch", event)
    return super.dispatchTouchEvent(event)
  }

  override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
    pen.motion("generic", event)
    return super.dispatchGenericMotionEvent(event)
  }

  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    pen.focus(hasFocus)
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
  }
}
