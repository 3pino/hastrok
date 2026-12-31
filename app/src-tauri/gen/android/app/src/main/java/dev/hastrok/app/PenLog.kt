package dev.hastrok.app

import android.content.Context
import android.util.Log
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import java.io.File
import java.time.LocalDateTime

/**
 * Records what the buttons of a pen send to this app, to find out what can be done with them:
 * `adb logcat -s HastrokPen`, and `pen.log` in the app's folder on the shared storage.
 * Only pens and keys beyond those of a keyboard are recorded, so that nothing typed gets there.
 */
class PenLog(context: Context) {
  private val file = context.getExternalFilesDir(null)?.let { File(it, "pen.log") }

  /** The buttons as last seen: pens report them with every sample, so only changes are recorded. */
  private var buttons = 0

  fun key(event: KeyEvent) {
    val device = event.device?.name.orEmpty()
    // 280 and up: the stylus keys of Android and the ones a maker adds
    if (event.keyCode < 280 && !isPen(device, event.source)) return
    write(
      "key ${KeyEvent.keyCodeToString(event.keyCode)} scan ${event.scanCode} action ${event.action}" +
        " repeat ${event.repeatCount} from \"$device\" source 0x${event.source.toString(16)}",
    )
  }

  /** [how] is the way the event came: `touch` or `generic` (hovering and mice). */
  fun motion(how: String, event: MotionEvent) {
    val device = event.device?.name.orEmpty()
    val tool = event.getToolType(event.actionIndex)
    if (tool != MotionEvent.TOOL_TYPE_STYLUS && tool != MotionEvent.TOOL_TYPE_ERASER && !isPen(device, event.source)) return
    val action = event.actionMasked
    val pressed = action == MotionEvent.ACTION_BUTTON_PRESS || action == MotionEvent.ACTION_BUTTON_RELEASE
    if (event.buttonState == buttons && !pressed) return
    buttons = event.buttonState
    write(
      "$how ${MotionEvent.actionToString(action)} buttons 0x${buttons.toString(16)} tool $tool" +
        " from \"$device\" source 0x${event.source.toString(16)}",
    )
  }

  /** The app lost or got the screen: what the system shows for a button takes it. */
  fun focus(focused: Boolean) = write(if (focused) "in front" else "not in front")

  private fun isPen(device: String, source: Int) =
    device.contains("pen", ignoreCase = true) || source and InputDevice.SOURCE_STYLUS == InputDevice.SOURCE_STYLUS

  private fun write(line: String) {
    Log.i("HastrokPen", line)
    runCatching {
      val log = file ?: return
      // A record of a few presses: it starts over before it can grow large
      if (log.length() > 200_000) log.delete()
      log.appendText("${LocalDateTime.now()} $line\n")
    }
  }
}
