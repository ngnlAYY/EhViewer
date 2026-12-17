package moe.tarsin.ehviewer.rust.ui.login

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier

/**
 * The sign-in through the site's own page. The platform's WebView belongs to Rust, whose page rules
 * read its events and cookies and decide when the sign-in is complete; this screen gives it the
 * window area it fills, as soon as the area is known and whenever it changes. Nothing else shows.
 */
@Composable
fun WebViewSignInScreen(session: WebViewSignInSession, modifier: Modifier = Modifier) {
  val snapshot by session.snapshots.collectAsState(remember(session) { session.read() })
  if (snapshot?.available != true) return
  WebViewArea(session::place, modifier.fillMaxSize())
}
