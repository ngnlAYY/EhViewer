package moe.tarsin.ehviewer.rust.ui.login

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import uniffi.ehviewer.PageArea

/** The iOS build has no WebView host yet: nothing shows and no area is reported. */
@Composable actual fun WebViewArea(onArea: (PageArea) -> Unit, modifier: Modifier) {}
