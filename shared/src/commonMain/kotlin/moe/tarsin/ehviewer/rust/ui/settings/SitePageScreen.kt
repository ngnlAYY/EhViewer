package moe.tarsin.ehviewer.rust.ui.settings

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import moe.tarsin.ehviewer.rust.ui.component.EhTopAppBar
import moe.tarsin.ehviewer.rust.ui.login.WebViewArea

/** The test tag of the top bar's apply action. */
const val APPLY_TAG = "site-page-apply"

/**
 * One of the site's own pages, my tags or the user configuration: the top bar with the back arrow,
 * the entry's [title] and, on the configuration page, the apply action, over the window area the
 * platform's WebView fills. The WebView belongs to Rust, which gives the page its events and the
 * cookies; this screen reports the area as soon as it is known and whenever it changes. The
 * configuration page's tip shows once as a snackbar.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SitePageScreen(session: SitePageSession, title: String, modifier: Modifier = Modifier) {
  val snapshot by session.snapshots.collectAsState(remember(session) { session.read() })
  val current = snapshot ?: return
  val snackbars = remember { SnackbarHostState() }
  var tip by remember { mutableStateOf<String?>(null) }
  val notice = current.notice
  LaunchedEffect(notice) {
    if (notice != null) {
      tip = notice
      session.dismissNotice()
    }
  }
  LaunchedEffect(tip) { tip?.let { snackbars.showSnackbar(it) } }
  Scaffold(
    modifier = modifier,
    topBar = {
      EhTopAppBar(
        title = title,
        onBack = session::back,
        actions = {
          if (current.canApply) {
            IconButton(
              onClick = session::apply,
              modifier = Modifier.testTag(APPLY_TAG),
              shapes = IconButtonDefaults.shapes(),
            ) {
              Icon(Icons.Default.Check, contentDescription = null)
            }
          }
        },
      )
    },
    snackbarHost = { SnackbarHost(snackbars) },
  ) { padding ->
    if (current.available) WebViewArea(session::place, Modifier.padding(padding).fillMaxSize())
  }
}
