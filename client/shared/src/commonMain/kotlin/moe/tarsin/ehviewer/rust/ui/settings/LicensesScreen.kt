package moe.tarsin.ehviewer.rust.ui.settings

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.ShellSession
import uniffi.ehviewer.StackEntry

/** The test tag of the row of the library at [index]. */
fun libraryTag(index: Int): String = "library-$index"

/** The libraries the application is built from, with their versions and licenses. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LicensesScreen(entry: StackEntry, session: ShellSession) {
  val page = remember(entry.id) { session.licensesPage(entry.id) }
  DisposableEffect(page) { onDispose { (page as? AutoCloseable)?.close() } }
  val snapshot = rememberSnapshot(session, entry.id) { page.snapshot() }
  val scroll = TopAppBarDefaults.pinnedScrollBehavior()
  Scaffold(topBar = { PageTopBar(entry.title, entry.root, session, scrollBehavior = scroll) }) {
    padding ->
    LazyColumn(
      modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
      contentPadding = padding,
    ) {
      itemsIndexed(
        snapshot?.libraries.orEmpty(),
        key = { index, library -> "${library.name}:${library.version}:$index" },
        contentType = { _, _ -> "library" },
      ) { index, library ->
        Column(
          modifier =
            Modifier.fillMaxWidth()
              .clickable(enabled = library.hasWebsite) { page.openLibrary(index.toUInt()) }
              .padding(PaddingValues(horizontal = 16.dp, vertical = 8.dp))
              .testTag(libraryTag(index))
        ) {
          Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
              text = library.name,
              modifier = Modifier.weight(1f),
              style = MaterialTheme.typography.titleLarge,
              color = MaterialTheme.colorScheme.onBackground,
            )
            Text(
              text = library.version,
              modifier = Modifier.padding(start = 8.dp),
              style = MaterialTheme.typography.bodyMedium,
              color = MaterialTheme.colorScheme.onBackground,
            )
          }
          Row(
            modifier = Modifier.padding(top = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
          ) {
            library.licenses.forEach { license ->
              Surface(
                color = MaterialTheme.colorScheme.primary,
                contentColor = MaterialTheme.colorScheme.onPrimary,
                shape = MaterialTheme.shapes.small,
              ) {
                Text(
                  text = license,
                  modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                  style = MaterialTheme.typography.labelSmall,
                )
              }
            }
          }
        }
      }
    }
  }
}
