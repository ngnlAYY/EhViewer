package moe.tarsin.ehviewer.rust.ui

import androidx.compose.material3.ColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.LocalSaveableStateRegistry
import uniffi.ehviewer.SavedStack

/** The key the back stack has in the platform's saved state. */
private const val STACK_KEY = "moe.tarsin.ehviewer.rust.stack"

/** The texts the platform supplies for the buttons of the application's dialogs. */
data class DialogLabels(val confirm: String, val dismiss: String)

/**
 * The application: starts the session over the stack the platform's saved state kept, renders the
 * snapshot Rust shows and sends the inputs. [start] gets the restored stack, or null on a fresh
 * start, and returns the session; the saved state takes the stack back from the session when the
 * platform asks for it.
 */
@Composable
fun EhApp(
  start: (restored: SavedStack?) -> ShellSession,
  labels: DialogLabels,
  dynamicScheme: ColorScheme? = null,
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
  EhTheme(dynamicScheme = dynamicScheme) { EhNavHost(snapshot, session, labels) }
}
