package moe.tarsin.ehviewer.rust

import android.app.UiModeManager
import android.app.assist.AssistContent
import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.os.Build
import android.os.Bundle
import android.widget.Toast
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import androidx.appcompat.app.AppCompatDelegate
import androidx.core.net.toUri
import androidx.core.os.LocaleListCompat
import androidx.lifecycle.Lifecycle
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.EhApp
import moe.tarsin.ehviewer.rust.ui.RootPlatform
import uniffi.ehviewer.DarkMode
import uniffi.ehviewer.PlatformFacts

/** Every intent that starts or reaches the activity goes to Rust, which turns it into entries. */
class MainActivity : AppCompatActivity(), RootPlatform {
  @Volatile private var assistUrl: String? = null

  override val resumed: Flow<Boolean> =
    lifecycle.currentStateFlow.map { it.isAtLeast(Lifecycle.State.RESUMED) }

  override fun showToast(text: String) {
    Toast.makeText(this, text, Toast.LENGTH_SHORT).show()
  }

  override fun provideAssistUrl(url: String?) {
    assistUrl = url
  }

  /** AppCompat styles the activity; from Android 12 the system also keeps the mode for launches. */
  override fun applyDarkMode(mode: DarkMode) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
      getSystemService(UiModeManager::class.java)
        .setApplicationNightMode(
          when (mode) {
            DarkMode.LIGHT -> UiModeManager.MODE_NIGHT_NO
            DarkMode.DARK -> UiModeManager.MODE_NIGHT_YES
            DarkMode.FOLLOW_SYSTEM -> UiModeManager.MODE_NIGHT_AUTO
          }
        )
    }
    AppCompatDelegate.setDefaultNightMode(
      when (mode) {
        DarkMode.LIGHT -> AppCompatDelegate.MODE_NIGHT_NO
        DarkMode.DARK -> AppCompatDelegate.MODE_NIGHT_YES
        DarkMode.FOLLOW_SYSTEM -> AppCompatDelegate.MODE_NIGHT_FOLLOW_SYSTEM
      }
    )
  }

  /**
   * Below Android 12 AppCompat changes the mode of the resources alone, so the views learn of it
   * here: the Compose tree and the styles of the system bars.
   */
  override fun onNightModeChanged(mode: Int) {
    super.onNightModeChanged(mode)
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) {
      window.peekDecorView()?.dispatchConfigurationChanged(resources.configuration)
    }
  }

  override fun onProvideAssistContent(outContent: AssistContent?) {
    super.onProvideAssistContent(outContent)
    assistUrl?.let { outContent?.webUri = it.toUri() }
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    // A restored activity does not replay the intent that first started it.
    if (savedInstanceState != null) intent = Intent(Intent.ACTION_MAIN)
    super.onCreate(savedInstanceState)
    val installedQueue = NativeHost.install(this)
    ShortcutsActivity.replay()
    enableEdgeToEdge()
    // After the window's own setup, which the session's state goes on top of. Before the intent is
    // received: attaching drops the intents queued behind an open URL prompt or stopped handling.
    ShellHolder.attached()
    if (!installedQueue && savedInstanceState == null) {
      deliver(intent)
      ShellHolder.receiveIntents()
    }
    setContent {
      EhApp(
        start = { restored -> ShellHolder.obtain(deviceLocales(), platformFacts(), restored) },
        labels = DialogLabels(getString(android.R.string.ok), getString(android.R.string.cancel)),
        platform = this,
      )
    }
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    setIntent(intent)
    deliver(intent)
    ShellHolder.receiveIntents()
  }

  override fun onTrimMemory(level: Int) {
    super.onTrimMemory(level)
    ShellHolder.trimMemory(level)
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
