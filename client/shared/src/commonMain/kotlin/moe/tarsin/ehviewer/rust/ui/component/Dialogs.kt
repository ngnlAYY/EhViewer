package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AlertDialogDefaults
import androidx.compose.material3.BasicAlertDialog
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties

/** The width of a dialog frame that keeps the platform's default width. */
private val FrameWidth = 280.dp

/**
 * A dialog without buttons: Material 3's alert dialog surface, [FrameWidth] wide, or at least that
 * wide when [respectDefaultWidth] is false.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EhDialogFrame(
  onDismissRequest: () -> Unit,
  respectDefaultWidth: Boolean = true,
  content: @Composable () -> Unit,
) {
  BasicAlertDialog(
    onDismissRequest = onDismissRequest,
    properties = DialogProperties(usePlatformDefaultWidth = respectDefaultWidth),
  ) {
    Surface(
      modifier =
        if (respectDefaultWidth) Modifier.width(FrameWidth)
        else Modifier.defaultMinSize(FrameWidth),
      shape = AlertDialogDefaults.shape,
      color = AlertDialogDefaults.containerColor,
      tonalElevation = AlertDialogDefaults.TonalElevation,
      content = content,
    )
  }
}

/** A dialog with a confirm button and, when [dismissText] is given, a dismiss button. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun EhAlertDialog(
  onDismissRequest: () -> Unit,
  onConfirm: () -> Unit,
  confirmText: String,
  dismissText: String?,
  title: String? = null,
  confirmModifier: Modifier = Modifier,
  content: @Composable () -> Unit,
) {
  AlertDialog(
    onDismissRequest = onDismissRequest,
    confirmButton = {
      TextButton(
        onClick = onConfirm,
        modifier = confirmModifier,
        shapes = ButtonDefaults.shapes(),
      ) {
        Text(confirmText)
      }
    },
    dismissButton =
      dismissText?.let {
        { TextButton(onClick = onDismissRequest, shapes = ButtonDefaults.shapes()) { Text(it) } }
      },
    title = title?.let { { Text(it) } },
    text = content,
  )
}

/**
 * A dialog of [rows] to pick one from, under [title] when there is one, as the original's
 * `awaitSelectItem`; [rowTag] names each row.
 */
@Composable
fun SelectItemDialog(
  rows: List<String>,
  onDismissRequest: () -> Unit,
  onPick: (Int) -> Unit,
  rowTag: (Int) -> String,
  title: String? = null,
) {
  EhDialogFrame(onDismissRequest = onDismissRequest) {
    Column(Modifier.padding(vertical = 8.dp)) {
      if (title != null) {
        Text(
          text = title,
          modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
          style = MaterialTheme.typography.headlineSmall,
        )
      }
      FastScrollLazyColumn {
        itemsIndexed(rows) { index, row ->
          CheckableItem(
            text = row,
            checked = false,
            modifier =
              Modifier.fillMaxWidth()
                .clickable { onPick(index) }
                .padding(horizontal = 8.dp)
                .testTag(rowTag(index)),
          )
        }
      }
    }
  }
}

/** A modal bottom sheet that draws under the system bars. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EhBottomSheet(
  onDismissRequest: () -> Unit,
  modifier: Modifier = Modifier,
  sheetState: SheetState = rememberModalBottomSheetState(),
  content: @Composable ColumnScope.() -> Unit,
) {
  ModalBottomSheet(
    onDismissRequest = onDismissRequest,
    modifier = modifier,
    sheetState = sheetState,
    contentWindowInsets = { WindowInsets() },
    content = content,
  )
}
