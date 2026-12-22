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
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import moe.tarsin.ehviewer.rust.ui.EntryView
import moe.tarsin.ehviewer.rust.ui.NoticeEffect
import moe.tarsin.ehviewer.rust.ui.component.EhTopAppBar
import moe.tarsin.ehviewer.rust.ui.login.WebViewArea
import moe.tarsin.ehviewer.rust.ui.shown
import uniffi.ehviewer.SitePageScreenInterface
import uniffi.ehviewer.SitePageSnapshot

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
fun SitePageScreen(
  view: EntryView<SitePageScreenInterface, SitePageSnapshot>,
  title: String,
  onBack: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val current = view.shown() ?: return
  val page = view.handle
  NoticeEffect(current.notice, page::dismissNotice)
  Scaffold(
    modifier = modifier,
    topBar = {
      EhTopAppBar(
        title = title,
        onBack = onBack,
        actions = {
          if (current.canApply) {
            IconButton(
              onClick = page::apply,
              modifier = Modifier.testTag(APPLY_TAG),
              shapes = IconButtonDefaults.shapes(),
            ) {
              Icon(Icons.Default.Check, contentDescription = null)
            }
          }
        },
      )
    },
  ) { padding ->
    if (current.available) WebViewArea(page::place, Modifier.padding(padding).fillMaxSize())
  }
}
