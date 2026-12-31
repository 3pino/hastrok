package dev.hastrok.app

import android.app.Activity
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.os.Environment
import android.provider.DocumentsContract
import androidx.activity.result.ActivityResult
import androidx.core.view.WindowCompat
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class Bars {
  var dark: Boolean? = null
}

/** What the app needs Android's own code for. The other side is `android.rs`. */
@TauriPlugin
class DevicePlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun filesDir(invoke: Invoke) {
    invoke.resolve(JSObject().put("filesDir", activity.filesDir.absolutePath))
  }

  @Command
  fun takeLaunch(invoke: Invoke) {
    val result = JSObject()
    MainActivity.launch?.let { result.put("action", it) }
    MainActivity.launch = null
    invoke.resolve(result)
  }

  /** Light icons on the status and navigation bars over a dark screen; without `dark`, what goes with the system's theme. */
  @Command
  fun setBars(invoke: Invoke) {
    val asked = invoke.parseArgs(Bars::class.java).dark
    activity.runOnUiThread {
      val mode = activity.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
      val dark = asked ?: (mode == Configuration.UI_MODE_NIGHT_YES)
      val bars = WindowCompat.getInsetsController(activity.window, activity.window.decorView)
      bars.isAppearanceLightStatusBars = !dark
      bars.isAppearanceLightNavigationBars = !dark
      invoke.resolve()
    }
  }

  @Command
  fun pickFolder(invoke: Invoke) {
    startActivityForResult(invoke, Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), "folderPicked")
  }

  @ActivityCallback
  fun folderPicked(invoke: Invoke, result: ActivityResult) {
    val uri = result.data?.data
    if (result.resultCode != Activity.RESULT_OK || uri == null) {
      // Left without choosing
      invoke.resolve(JSObject())
      return
    }
    val path = pathOf(uri)
    if (path == null) {
      invoke.reject("unsupported")
      return
    }
    val picked = JSObject()
    picked.put("path", path)
    invoke.resolve(picked)
  }

  /**
   * The path of a folder of the device's own storage or of a card. The picker gives no paths, and the app reads
   * the files by their paths (it has the access to all files). Other places, such as a cloud storage, have none.
   */
  private fun pathOf(uri: Uri): String? {
    val id = DocumentsContract.getTreeDocumentId(uri)
    return when (uri.authority) {
      "com.android.externalstorage.documents" -> {
        val volume = id.substringBefore(':')
        val rest = id.substringAfter(':', "")
        @Suppress("DEPRECATION")
        val base = when (volume) {
          "primary" -> Environment.getExternalStorageDirectory().path
          "home" -> Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOCUMENTS).path
          else -> "/storage/$volume"
        }
        if (rest.isEmpty()) base else "$base/$rest"
      }
      "com.android.providers.downloads.documents" -> {
        @Suppress("DEPRECATION")
        when {
          id.startsWith("raw:") -> id.removePrefix("raw:")
          id == "downloads" -> Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).path
          else -> null
        }
      }
      else -> null
    }
  }
}
