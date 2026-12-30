package dev.hastrok.app

import android.os.Bundle
import android.view.MotionEvent
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  // Each sample of the pen as it arrives: otherwise the web view hands the page one point per frame
  override fun onWebViewCreate(webView: WebView) {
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
