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
import org.json.JSONObject

class MainActivity : TauriActivity() {
  private var webView: WebView? = null
  private var multicastLock: WifiManager.MulticastLock? = null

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

  private fun treeUriToPath(uri: Uri): String? {
    val docId = runCatching { DocumentsContract.getTreeDocumentId(uri) }.getOrNull() ?: return null
    return when (uri.authority) {
      "com.android.externalstorage.documents" -> {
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
      "com.android.providers.downloads.documents" -> when {
        docId.startsWith("raw:") -> docId.removePrefix("raw:")
        else -> Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).absolutePath
      }
      else -> null
    }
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
    fun haptic() {
      runOnUiThread { webView?.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS) }
    }
  }

  companion object {
    private const val REQUEST_STORAGE = 4201
  }
}
