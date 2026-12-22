package moe.tarsin.ehviewer.rust.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.LocalSaveableStateRegistry
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import uniffi.ehviewer.Phase
import uniffi.ehviewer.SavedStack

/** The key the back stack has in the platform's saved state. */
private const val STACK_KEY = "moe.tarsin.ehviewer.rust.stack"

/** The texts the platform supplies for the buttons of the application's dialogs. */
data class DialogLabels(val confirm: String, val dismiss: String)

/**
 * The application: starts the session over the stack the platform's saved state kept, renders the
 * snapshot Rust shows in the theme of the settings Rust reads, and sends the inputs. [platform]
 * gives it the platform's toast, assistant and lifecycle. [start] gets the restored stack, or null
 * on a fresh start, and returns the session; the saved state takes the stack back from the session
 * when the platform asks for it.
 */
@Composable
fun EhApp(
  start: (restored: SavedStack?) -> ShellSession,
  labels: DialogLabels,
  platform: RootPlatform,
) {
  val registry = LocalSaveableStateRegistry.current
  val session =
    remember(registry) { start(registry?.consumeRestored(STACK_KEY)?.let(StackSaver::decode)) }
  DisposableEffect(registry, session) {
    val provider =
      registry?.registerProvider(STACK_KEY) { session.saveStack()?.let(StackSaver::encode) }
    onDispose { provider?.unregister() }
  }
  val snapshot by session.snapshot.collectAsState()
  val theme by session.theme.collectAsState()
  // The settings file is readable once the services run.
  LaunchedEffect(session, platform, snapshot.phase) {
    session.reloadTheme()
    // The theme before that is the default, which would replace the mode the platform has kept.
    if (snapshot.phase is Phase.Ready) {
      session.theme.map { it.darkMode }.distinctUntilChanged().collect(platform::applyDarkMode)
    }
  }
  EhTheme(settings = theme) { EhNavHost(snapshot, session, labels, platform) }
}
