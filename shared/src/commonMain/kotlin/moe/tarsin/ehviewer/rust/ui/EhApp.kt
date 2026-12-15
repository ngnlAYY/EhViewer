package moe.tarsin.ehviewer.rust.ui

import androidx.compose.material3.ColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import uniffi.ehviewer.Shell
import uniffi.ehviewer.ShellListener
import uniffi.ehviewer.ShellSnapshot

/**
 * The application: starts the Rust services, renders the shell snapshot and sends the inputs.
 * [locales] are the device's language tags, most preferred first.
 */
@Composable
fun EhApp(locales: List<String>, dynamicScheme: ColorScheme? = null) {
  var snapshot by remember { mutableStateOf<ShellSnapshot?>(null) }
  val shell =
    remember {
      lateinit var started: Shell
      val listener =
        object : ShellListener {
          override fun changed() {
            snapshot = started.snapshot()
          }
        }
      started = Shell.start(locales, listener)
      snapshot = started.snapshot()
      started
    }
  DisposableEffect(locales) {
    shell.setLocales(locales)
    onDispose {}
  }
  EhTheme(dynamicScheme = dynamicScheme) {
    snapshot?.let { ShellScreen(it, onSelect = shell::select) }
  }
}
