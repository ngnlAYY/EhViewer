package moe.tarsin.ehviewer.rust.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DrawerState
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.Phase
import uniffi.ehviewer.ShellSnapshot

/** The test tag of the drawer's entry for [destination]. */
fun drawerEntryTag(destination: DrawerDestination): String = "drawer-entry-" + destination.name

/** The test tag of the top bar's title. */
const val TITLE_TAG = "shell-title"

/** The test tag of the services' failure message. */
const val FAILURE_TAG = "shell-failure"

/**
 * The application shell: the drawer of the destinations with the labels Rust renders in the
 * device's locale, over the selected destination. It holds no state of its own beyond the
 * drawer's position; the snapshot is Rust's.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ShellScreen(
  snapshot: ShellSnapshot,
  onSelect: (DrawerDestination) -> Unit,
  drawerState: DrawerState = rememberDrawerState(DrawerValue.Closed),
) {
  val scope = rememberCoroutineScope()
  val selected = snapshot.drawer.firstOrNull { it.destination == snapshot.selected }
  ModalNavigationDrawer(
    drawerState = drawerState,
    drawerContent = {
      ModalDrawerSheet {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 12.dp)) {
          for (entry in snapshot.drawer) {
            NavigationDrawerItem(
              label = { Text(entry.label) },
              selected = entry.destination == snapshot.selected,
              onClick = {
                onSelect(entry.destination)
                scope.launch { drawerState.close() }
              },
              modifier = Modifier.testTag(drawerEntryTag(entry.destination)),
            )
          }
        }
      }
    },
  ) {
    Scaffold(
      topBar = {
        TopAppBar(
          title = { Text(selected?.label.orEmpty(), Modifier.testTag(TITLE_TAG)) },
          navigationIcon = {
            TextButton(onClick = { scope.launch { drawerState.open() } }) { Text("≡") }
          },
        )
      },
    ) { padding ->
      Box(Modifier.fillMaxSize().padding(padding), contentAlignment = Alignment.TopCenter) {
        when (val phase = snapshot.phase) {
          is Phase.Starting -> LinearProgressIndicator(Modifier.fillMaxSize().padding(16.dp))
          is Phase.Failed -> Text(phase.message, Modifier.padding(16.dp).testTag(FAILURE_TAG))
          is Phase.Ready -> Unit
        }
      }
    }
  }
}
