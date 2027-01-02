package dev.hastrok.app

import android.app.Activity
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Rect
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.DocumentsContract
import android.webkit.WebView
import androidx.activity.result.ActivityResult
import androidx.core.view.WindowCompat
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.google.android.gms.tasks.Task
import com.google.android.gms.tasks.Tasks
import com.google.mlkit.common.model.DownloadConditions
import com.google.mlkit.common.model.RemoteModelManager
import com.google.mlkit.vision.digitalink.recognition.DigitalInkRecognition
import com.google.mlkit.vision.digitalink.recognition.DigitalInkRecognitionModel
import com.google.mlkit.vision.digitalink.recognition.DigitalInkRecognitionModelIdentifier
import com.google.mlkit.vision.digitalink.recognition.DigitalInkRecognizerOptions
import com.google.mlkit.vision.digitalink.recognition.Ink
import com.google.mlkit.vision.digitalink.recognition.RecognitionContext
import com.google.mlkit.vision.digitalink.recognition.WritingArea
import org.json.JSONArray
import org.json.JSONObject

@InvokeArg
class Bars {
  var dark: Boolean? = null
}

@InvokeArg
class Writing {
  /** JSON: `[{width, height, strokes: [[x, y, ms, ...]]}]`, px from the top left of each line. */
  lateinit var lines: String
  var before: String = ""
}

/** The other side is `android.rs`. */
@TauriPlugin
class DevicePlugin(private val activity: Activity) : Plugin(activity) {
  private var page: WebView? = null
  private var writing = false

  override fun load(webView: WebView) {
    page = webView
    webView.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> keepCorner() }
  }

  // A finger slides from the round button in the top right corner over the popup there, which the system would take
  // for "back". 200dp is the most it leaves to an app on one edge
  private fun keepCorner() {
    val view = page ?: return
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return
    val density = view.resources.displayMetrics.density
    view.systemGestureExclusionRects =
      if (writing) listOf(Rect(view.width - (48 * density).toInt(), 0, view.width, (200 * density).toInt()))
      else emptyList()
  }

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
      // The page gives `dark` only while the writing screen is shown
      writing = asked != null
      keepCorner()
      val mode = activity.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
      val dark = asked ?: (mode == Configuration.UI_MODE_NIGHT_YES)
      val bars = WindowCompat.getInsetsController(activity.window, activity.window.decorView)
      bars.isAppearanceLightStatusBars = !dark
      bars.isAppearanceLightNavigationBars = !dark
      invoke.resolve()
    }
  }

  private val japanese by lazy {
    DigitalInkRecognitionModel.builder(DigitalInkRecognitionModelIdentifier.fromLanguageTag("ja")!!).build()
  }
  private val recognizer by lazy { DigitalInkRecognition.getClient(DigitalInkRecognizerOptions.builder(japanese).build()) }

  /** Whether the model that reads handwriting is on the device. */
  @Command
  fun inkReady(invoke: Invoke) {
    RemoteModelManager.getInstance().isModelDownloaded(japanese)
      .addOnSuccessListener { invoke.resolve(JSObject().put("ready", it)) }
      .addOnFailureListener { invoke.reject(it.toString()) }
  }

  /** Download the model, about 20 MB, when it is not on the device. */
  @Command
  fun inkPrepare(invoke: Invoke) {
    val models = RemoteModelManager.getInstance()
    models.isModelDownloaded(japanese)
      .onSuccessTask { there -> if (there) Tasks.forResult(null) else models.download(japanese, DownloadConditions.Builder().build()) }
      .addOnSuccessListener { invoke.resolve() }
      .addOnFailureListener { invoke.reject(it.toString()) }
  }

  /** One line of writing after another, each with what comes before it. */
  @Command
  fun inkRead(invoke: Invoke) {
    val asked = invoke.parseArgs(Writing::class.java)
    val lines = JSONArray(asked.lines)
    var reading: Task<MutableList<String>> = Tasks.forResult(mutableListOf())
    for (i in 0 until lines.length()) {
      val line = lines.getJSONObject(i)
      reading = reading.onSuccessTask { read ->
        val context = RecognitionContext.builder()
          .setPreContext((asked.before + read.joinToString("")).takeLast(20))
          .setWritingArea(WritingArea(line.getDouble("width").toFloat(), line.getDouble("height").toFloat()))
          .build()
        recognizer.recognize(inkOf(line), context).onSuccessTask { result ->
          read.add(result.candidates.firstOrNull()?.text ?: "")
          Tasks.forResult(read)
        }
      }
    }
    reading
      .addOnSuccessListener { invoke.resolve(JSObject().put("lines", JSONArray(it))) }
      .addOnFailureListener { invoke.reject(it.toString()) }
  }

  private fun inkOf(line: JSONObject): Ink {
    val ink = Ink.builder()
    val strokes = line.getJSONArray("strokes")
    for (i in 0 until strokes.length()) {
      val points = strokes.getJSONArray(i)
      val stroke = Ink.Stroke.builder()
      for (j in 0 until points.length() step 3) {
        stroke.addPoint(Ink.Point.create(points.getDouble(j).toFloat(), points.getDouble(j + 1).toFloat(), points.getLong(j + 2)))
      }
      ink.addStroke(stroke.build())
    }
    return ink.build()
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
