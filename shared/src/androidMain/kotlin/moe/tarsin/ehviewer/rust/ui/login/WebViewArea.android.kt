package moe.tarsin.ehviewer.rust.ui.login

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import uniffi.ehviewer.PageArea

@Composable
actual fun WebViewArea(onArea: (PageArea) -> Unit, modifier: Modifier) {
  Box(
    modifier.onGloballyPositioned { coordinates ->
      val bounds = coordinates.boundsInWindow()
      onArea(
        PageArea(
          left = bounds.left.toInt(),
          top = bounds.top.toInt(),
          width = bounds.width.toInt(),
          height = bounds.height.toInt(),
        )
      )
    }
  )
}
