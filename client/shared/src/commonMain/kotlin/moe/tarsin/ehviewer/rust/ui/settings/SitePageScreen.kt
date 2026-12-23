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

const val APPLY_TAG = "site-page-apply"

/**
 * One of the site's own pages, my tags or the user configuration. Rust owns the WebView, gives it
 * the page events and the cookies, and is told the area [WebViewArea] fills.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SitePageScreen(
  view: EntryView<SitePageScreenInterface, SitePageSnapshot>,
  title: String,
  onBack: () -> Unit,
) {
  val current = view.shown() ?: return
  val page = view.handle
  NoticeEffect(current.notice, page::dismissNotice)
  Scaffold(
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
    }
  ) { padding ->
    if (current.available) WebViewArea(page::place, Modifier.padding(padding).fillMaxSize())
  }
}
