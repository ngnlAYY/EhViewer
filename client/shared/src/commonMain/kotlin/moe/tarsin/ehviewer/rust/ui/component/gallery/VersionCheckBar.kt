package moe.tarsin.ehviewer.rust.ui.component.gallery

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.snackbarPadding
import uniffi.ehviewer.VersionCheckSnapshot

private val Margin = 16.dp

/**
 * The width at the end of the window that the action buttons take: the main one and its margins.
 */
private val FabColumn = 88.dp

private val MaxWidth = 400.dp

/**
 * The running check for newer versions: its text, its progress and the button that stops it. It
 * fills the screen's content and lies at its bottom start, above the navigation bar and a snackbar
 * and beside the action buttons; only the card takes touches. [onRoom] hears how much of the bottom
 * of the content the card and its margin take, which the list below keeps free.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun VersionCheckBar(
  check: VersionCheckSnapshot,
  cancelText: String,
  onRoom: (Dp) -> Unit = {},
  onCancel: () -> Unit,
) {
  val density = LocalDensity.current
  Box(
    Modifier.fillMaxSize()
      .padding(WindowInsets.navigationBars.asPaddingValues())
      .snackbarPadding()
      .padding(start = Margin, top = Margin, end = FabColumn, bottom = Margin),
    contentAlignment = Alignment.BottomStart,
  ) {
    ElevatedCard(
      Modifier.widthIn(max = MaxWidth).fillMaxWidth().onSizeChanged {
        onRoom(with(density) { it.height.toDp() } + Margin)
      }
    ) {
      Column(Modifier.padding(start = Margin, top = 12.dp, end = 4.dp)) {
        Text(check.text, style = MaterialTheme.typography.bodyMedium)
        Row(verticalAlignment = Alignment.CenterVertically) {
          LinearWavyProgressIndicator(
            progress = { check.fraction },
            modifier = Modifier.weight(1f),
          )
          TextButton(onClick = onCancel, shapes = ButtonDefaults.shapes()) { Text(cancelText) }
        }
      }
    }
  }
}
