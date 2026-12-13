package __PACKAGE__

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Color
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.print.PrintAttributes
import android.print.PrintManager
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.provider.Settings
import android.view.HapticFeedbackConstants
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.InputStream
import org.json.JSONArray
import org.json.JSONObject

class MainActivity : TauriActivity() {
  private var webView: WebView? = null
  private var multicastLock: WifiManager.MulticastLock? = null
  private val openRequests = mutableListOf<JSONObject>()

  private val folderPicker =
    registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
      val path = uri?.let { treeUriToPath(it) }
      emit("onetype:folder-picked", path)
    }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    val content = findViewById<View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
      )
      val ime = insets.getInsets(WindowInsetsCompat.Type.ime())
      view.setPadding(bars.left, bars.top, bars.right, maxOf(bars.bottom, ime.bottom))
      WindowInsetsCompat.CONSUMED
    }
    applySystemBars(isSystemDark())
    if (savedInstanceState == null) handleOpenIntent(intent)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    setIntent(intent)
    handleOpenIntent(intent)
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    this.webView = webView
    webView.addJavascriptInterface(Bridge(), "OneTypeAndroid")
  }

  override fun onResume() {
    super.onResume()
    emit("onetype:resume", null)
  }

  override fun onDestroy() {
    multicastLock?.takeIf { it.isHeld }?.release()
    multicastLock = null
    webView = null
    super.onDestroy()
  }

  private fun isSystemDark(): Boolean =
    (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) ==
      Configuration.UI_MODE_NIGHT_YES

  private fun applySystemBars(dark: Boolean) {
    window.decorView.setBackgroundColor(if (dark) Color.rgb(9, 9, 11) else Color.WHITE)
    WindowCompat.getInsetsController(window, window.decorView).apply {
      isAppearanceLightStatusBars = !dark
      isAppearanceLightNavigationBars = !dark
    }
  }

  private fun emit(event: String, detail: String?) {
    val payload = if (detail == null) "null" else JSONObject.quote(detail)
    runOnUiThread {
      webView?.evaluateJavascript(
        "window.dispatchEvent(new CustomEvent('$event',{detail:$payload}))",
        null
      )
    }
  }

  private fun documentPath(authority: String?, docId: String): String? = when (authority) {
    EXTERNAL_STORAGE_AUTHORITY -> {
      val parts = docId.split(":", limit = 2)
      val volume = parts[0]
      val relative = parts.getOrElse(1) { "" }.trim('/')
      val base = when {
        volume.equals("primary", ignoreCase = true) ->
          Environment.getExternalStorageDirectory().absolutePath
        volume.equals("home", ignoreCase = true) ->
          Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOCUMENTS).absolutePath
        else -> "/storage/$volume"
      }
      if (relative.isEmpty()) base else "$base/$relative"
    }
    DOWNLOADS_AUTHORITY -> if (docId.startsWith("raw:")) docId.removePrefix("raw:") else null
    else -> null
  }

  private fun treeUriToPath(uri: Uri): String? {
    val docId = runCatching { DocumentsContract.getTreeDocumentId(uri) }.getOrNull() ?: return null
    return documentPath(uri.authority, docId)
      ?: if (uri.authority == DOWNLOADS_AUTHORITY) {
        Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).absolutePath
      } else {
        null
      }
  }

  private fun handleOpenIntent(intent: Intent?) {
    if (intent == null || (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) return
    val uris = mutableListOf<Uri>()
    var text: String? = null
    var subject: String? = null
    when (intent.action) {
      Intent.ACTION_VIEW, Intent.ACTION_EDIT -> intent.data?.let { uris.add(it) }
      Intent.ACTION_SEND -> {
        streamOf(intent)?.let { uris.add(it) }
        if (uris.isEmpty()) {
          text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()
          subject = intent.getStringExtra(Intent.EXTRA_SUBJECT)
        }
      }
      Intent.ACTION_SEND_MULTIPLE -> uris.addAll(streamsOf(intent))
      else -> return
    }
    val sharedText = text
    val sharedSubject = subject
    if (uris.isEmpty() && sharedText.isNullOrEmpty()) return
    val type = intent.type
    Thread {
      val results = uris.take(MAX_OPEN_FILES).map { readOpenUri(it, type) }.toMutableList()
      if (!sharedText.isNullOrEmpty()) {
        results.add(
          JSONObject()
            .put("name", sharedSubject?.trim().orEmpty())
            .put("text", sharedText)
            .put("shared", true)
        )
      }
      synchronized(openRequests) { openRequests.addAll(results) }
      emit("onetype:open-request", null)
    }.start()
  }

  @Suppress("DEPRECATION")
  private fun streamOf(intent: Intent): Uri? =
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
    } else {
      intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
    }

  @Suppress("DEPRECATION")
  private fun streamsOf(intent: Intent): List<Uri> {
    val list = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)
    } else {
      intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM)
    }
    return list?.filterNotNull() ?: emptyList()
  }

  private fun readOpenUri(uri: Uri, fallbackType: String?): JSONObject {
    var name: String? = null
    var size = -1L
    runCatching {
      contentResolver.query(
        uri,
        arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE),
        null,
        null,
        null
      )?.use { cursor ->
        if (cursor.moveToFirst()) {
          val nameIndex = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
          if (nameIndex >= 0 && !cursor.isNull(nameIndex)) name = cursor.getString(nameIndex)
          val sizeIndex = cursor.getColumnIndex(OpenableColumns.SIZE)
          if (sizeIndex >= 0 && !cursor.isNull(sizeIndex)) size = cursor.getLong(sizeIndex)
        }
      }
    }
    val request = JSONObject()
      .put("name", name ?: uri.lastPathSegment?.substringAfterLast('/')?.substringAfterLast(':').orEmpty())
      .put("mime", runCatching { contentResolver.getType(uri) }.getOrNull() ?: fallbackType.orEmpty())
    localPath(uri)?.let { request.put("path", it) }
    if (size > MAX_OPEN_BYTES) return request.put("error", "tooLarge")
    val bytes = runCatching { contentResolver.openInputStream(uri)?.use { readCapped(it) } }.getOrNull()
      ?: return request.put("error", "unreadable")
    if (bytes.size > MAX_OPEN_BYTES) return request.put("error", "tooLarge")
    val decoded = decodeText(bytes) ?: return request.put("error", "binary")
    return request.put("text", decoded)
  }

  private fun readCapped(input: InputStream): ByteArray {
    val output = ByteArrayOutputStream()
    val buffer = ByteArray(64 * 1024)
    while (output.size() <= MAX_OPEN_BYTES) {
      val read = input.read(buffer)
      if (read < 0) break
      output.write(buffer, 0, read)
    }
    return output.toByteArray()
  }

  private fun decodeText(bytes: ByteArray): String? {
    fun starts(vararg prefix: Int) =
      bytes.size >= prefix.size && prefix.indices.all { bytes[it] == prefix[it].toByte() }
    if (starts(0xFF, 0xFE)) return String(bytes, 2, bytes.size - 2, Charsets.UTF_16LE)
    if (starts(0xFE, 0xFF)) return String(bytes, 2, bytes.size - 2, Charsets.UTF_16BE)
    for (index in 0 until minOf(bytes.size, 8192)) {
      if (bytes[index] == 0.toByte()) return null
    }
    val start = if (starts(0xEF, 0xBB, 0xBF)) 3 else 0
    return String(bytes, start, bytes.size - start, Charsets.UTF_8)
  }

  @Suppress("DEPRECATION")
  private fun localPath(uri: Uri): String? {
    val path = runCatching {
      when {
        uri.scheme == "file" -> uri.path
        DocumentsContract.isDocumentUri(this, uri) ->
          documentPath(uri.authority, DocumentsContract.getDocumentId(uri))
        else -> contentResolver.query(uri, arrayOf(MediaStore.MediaColumns.DATA), null, null, null)
          ?.use { cursor ->
            val index = cursor.getColumnIndex(MediaStore.MediaColumns.DATA)
            if (index >= 0 && cursor.moveToFirst() && !cursor.isNull(index)) cursor.getString(index) else null
          }
      }
    }.getOrNull()
    return path?.takeIf { it.startsWith("/") && runCatching { File(it).isFile }.getOrDefault(false) }
  }

  private fun hasAllFilesAccess(): Boolean =
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
      Environment.isExternalStorageManager()
    } else {
      ContextCompat.checkSelfPermission(this, Manifest.permission.WRITE_EXTERNAL_STORAGE) ==
        PackageManager.PERMISSION_GRANTED
    }

  private fun requestAllFilesAccess() {
    runOnUiThread {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
        val appIntent = Intent(
          Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
          Uri.parse("package:$packageName")
        )
        runCatching { startActivity(appIntent) }.onFailure {
          startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
        }
      } else {
        ActivityCompat.requestPermissions(
          this,
          arrayOf(
            Manifest.permission.READ_EXTERNAL_STORAGE,
            Manifest.permission.WRITE_EXTERNAL_STORAGE
          ),
          REQUEST_STORAGE
        )
      }
    }
  }

  private fun setMulticast(enabled: Boolean): Boolean {
    val wifi = applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
      ?: return false
    val lock = multicastLock ?: wifi.createMulticastLock("onetype-transfer").also {
      it.setReferenceCounted(false)
      multicastLock = it
    }
    if (enabled && !lock.isHeld) lock.acquire()
    if (!enabled && lock.isHeld) lock.release()
    return lock.isHeld
  }

  private fun openAppSettings() {
    runOnUiThread {
      val intent = Intent(
        Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
        Uri.fromParts("package", packageName, null)
      )
      runCatching { startActivity(intent) }
    }
  }

  private fun printPage(title: String) {
    runOnUiThread {
      val view = webView ?: return@runOnUiThread
      val manager = getSystemService(Context.PRINT_SERVICE) as? PrintManager ?: return@runOnUiThread
      val name = title.ifBlank { "OneType" }
      runCatching {
        manager.print(name, view.createPrintDocumentAdapter(name), PrintAttributes.Builder().build())
      }
    }
  }

  private fun deviceName(): String {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N_MR1) {
      val name = runCatching {
        Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME)
      }.getOrNull()
      if (!name.isNullOrBlank()) return name
    }
    val manufacturer = Build.MANUFACTURER.replaceFirstChar { it.uppercase() }
    return if (Build.MODEL.startsWith(Build.MANUFACTURER, ignoreCase = true)) {
      Build.MODEL
    } else {
      "$manufacturer ${Build.MODEL}"
    }
  }

  inner class Bridge {
    @JavascriptInterface
    fun hasAllFilesAccess(): Boolean = this@MainActivity.hasAllFilesAccess()

    @JavascriptInterface
    fun requestAllFilesAccess() = this@MainActivity.requestAllFilesAccess()

    @JavascriptInterface
    fun storageRoot(): String = Environment.getExternalStorageDirectory().absolutePath

    @JavascriptInterface
    fun documentsDir(): String =
      Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOCUMENTS).absolutePath

    @JavascriptInterface
    fun pickFolder() {
      runOnUiThread {
        runCatching { folderPicker.launch(null) }.onFailure { emit("onetype:folder-picked", null) }
      }
    }

    @JavascriptInterface
    fun setMulticastLock(enabled: Boolean): Boolean = setMulticast(enabled)

    @JavascriptInterface
    fun deviceName(): String = this@MainActivity.deviceName()

    @JavascriptInterface
    fun openAppSettings() = this@MainActivity.openAppSettings()

    @JavascriptInterface
    fun setDarkTheme(dark: Boolean) {
      runOnUiThread { applySystemBars(dark) }
    }

    @JavascriptInterface
    fun printPage(title: String) = this@MainActivity.printPage(title)

    @JavascriptInterface
    fun takeOpenRequests(): String = synchronized(openRequests) {
      val list = JSONArray()
      openRequests.forEach { list.put(it) }
      openRequests.clear()
      list.toString()
    }

    @JavascriptInterface
    fun haptic() {
      runOnUiThread { webView?.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS) }
    }
  }

  companion object {
    private const val REQUEST_STORAGE = 4201
    private const val MAX_OPEN_BYTES = 10 * 1024 * 1024
    private const val MAX_OPEN_FILES = 20
    private const val EXTERNAL_STORAGE_AUTHORITY = "com.android.externalstorage.documents"
    private const val DOWNLOADS_AUTHORITY = "com.android.providers.downloads.documents"
  }
}
