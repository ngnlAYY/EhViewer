package moe.tarsin.ehviewer.rust.ui.login

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import moe.tarsin.ehviewer.rust.ui.EntryView
import moe.tarsin.ehviewer.rust.ui.shown
import uniffi.ehviewer.WebViewSignInScreenInterface
import uniffi.ehviewer.WebViewSignInSnapshot

/**
 * The sign-in through the site's own page. The platform's WebView belongs to Rust, whose page rules
 * read its events and cookies and decide when the sign-in is complete; this screen gives it the
 * window area it fills, as soon as the area is known and whenever it changes. Nothing else shows.
 */
@Composable
fun WebViewSignInScreen(
  view: EntryView<WebViewSignInScreenInterface, WebViewSignInSnapshot>,
  modifier: Modifier = Modifier,
) {
  if (view.shown()?.available != true) return
  WebViewArea(view.handle::place, modifier.fillMaxSize())
}
