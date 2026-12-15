package moe.tarsin.ehviewer.rust

import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.os.Build
import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.ui.platform.LocalContext
import androidx.core.os.LocaleListCompat
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.EhApp
import uniffi.ehviewer.PlatformFacts

/**
 * The application's activity: platform glue between Android and the Compose UI over the Rust core.
 *
 * The intent that starts the activity and every new intent go to Rust, which turns them into
 * entries.
 */
class MainActivity : AppCompatActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // A restored activity does not replay the intent that first started it.
    if (savedInstanceState != null) intent = Intent(Intent.ACTION_MAIN)
    super.onCreate(savedInstanceState)
    val installedQueue = NativeHost.install(this)
    if (!installedQueue && savedInstanceState == null) {
      deliver(intent)
      ShellHolder.receiveIntents()
    }
    enableEdgeToEdge()
    setContent {
      val dark = isSystemInDarkTheme()
      val context = LocalContext.current
      val dynamic =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
          if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        } else {
          null
        }
      EhApp(
        start = { restored -> ShellHolder.obtain(deviceLocales(), platformFacts(), restored) },
        labels = DialogLabels(getString(android.R.string.ok), getString(android.R.string.cancel)),
        dynamicScheme = dynamic,
      )
    }
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    setIntent(intent)
    deliver(intent)
    ShellHolder.receiveIntents()
  }

  override fun onDestroy() {
    NativeHost.release(this)
    super.onDestroy()
  }

  private fun deliver(intent: Intent) {
    received(intent)
  }

  private fun platformFacts(): PlatformFacts {
    val connectivity = getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
    return PlatformFacts(
      hasNetwork = connectivity.activeNetwork != null,
      sdk = Build.VERSION.SDK_INT.toUInt(),
      benchmark = false,
    )
  }

  private fun deviceLocales(): List<String> {
    val locales = LocaleListCompat.getAdjustedDefault()
    return List(locales.size()) { locales[it]!!.toLanguageTag() }
  }

  private external fun received(intent: Intent): Boolean
}
