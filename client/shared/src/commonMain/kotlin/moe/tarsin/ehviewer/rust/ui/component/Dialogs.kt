package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AlertDialogDefaults
import androidx.compose.material3.BasicAlertDialog
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.BlurEffect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties
import moe.tarsin.ehviewer.rust.ui.DialogLabels

private val FrameWidth = 280.dp

/**
 * A dialog without buttons: Material 3's alert dialog surface, [FrameWidth] wide, or at least that
 * wide when [respectDefaultWidth] is false. Back and a tap outside dismiss it while [dismissible].
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EhDialogFrame(
  onDismissRequest: () -> Unit,
  respectDefaultWidth: Boolean = true,
  dismissible: Boolean = true,
  content: @Composable () -> Unit,
) {
  BasicAlertDialog(
    onDismissRequest = onDismissRequest,
    properties =
      DialogProperties(
        dismissOnBackPress = dismissible,
        dismissOnClickOutside = dismissible,
        usePlatformDefaultWidth = respectDefaultWidth,
      ),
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

/** The progress dialog of a step that runs, with Rust's [text]; [tag] names its indicator. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun BusyDialog(text: String, tag: String) {
  EhDialogFrame(onDismissRequest = {}, dismissible = false) {
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(18.dp)) {
      CircularWavyProgressIndicator(Modifier.testTag(tag))
      Spacer(Modifier.size(18.dp))
      Text(text)
    }
  }
}

/**
 * A dialog with a confirm button and, when [dismissText] is given, a dismiss button, which calls
 * [onDismiss]. [expressive] buttons change shape while pressed and have the wider padding that goes
 * with it.
 */
@Composable
fun EhAlertDialog(
  onDismissRequest: () -> Unit,
  onConfirm: () -> Unit,
  confirmText: String,
  dismissText: String?,
  title: String? = null,
  confirmModifier: Modifier = Modifier,
  dismissModifier: Modifier = Modifier,
  onDismiss: () -> Unit = onDismissRequest,
  expressive: Boolean = true,
  properties: DialogProperties = DialogProperties(),
  confirmEnabled: Boolean = true,
  content: (@Composable () -> Unit)?,
) {
  AlertDialog(
    onDismissRequest = onDismissRequest,
    confirmButton = {
      DialogButton(confirmText, onConfirm, confirmModifier, expressive, confirmEnabled)
    },
    dismissButton =
      dismissText?.let { { DialogButton(it, onDismiss, dismissModifier, expressive) } },
    title = title?.let { { Text(it) } },
    text = content,
    properties = properties,
  )
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun DialogButton(
  text: String,
  onClick: () -> Unit,
  modifier: Modifier,
  expressive: Boolean,
  enabled: Boolean = true,
) {
  if (expressive) {
    TextButton(
      onClick = onClick,
      modifier = modifier,
      enabled = enabled,
      shapes = ButtonDefaults.shapes(),
    ) {
      Text(text)
    }
  } else {
    TextButton(onClick = onClick, modifier = modifier, enabled = enabled) { Text(text) }
  }
}

/** A dialog's question or notice, which scrolls where the window has no room for all of it. */
@Composable
private fun Message(
  text: String,
  modifier: Modifier = Modifier,
  style: TextStyle = LocalTextStyle.current,
) {
  Text(text, modifier.verticalScroll(rememberScrollState()), style = style)
}

/** An [EhAlertDialog] that asks [message]; dismissing it in any way calls [onDismiss]. */
@Composable
fun ConfirmDialog(
  message: String,
  confirmText: String,
  dismissText: String,
  onConfirm: () -> Unit,
  onDismiss: () -> Unit,
  title: String? = null,
  confirmModifier: Modifier = Modifier,
  dismissModifier: Modifier = Modifier,
  expressive: Boolean = true,
) {
  EhAlertDialog(
    onDismissRequest = onDismiss,
    onConfirm = onConfirm,
    confirmText = confirmText,
    dismissText = dismissText,
    title = title,
    confirmModifier = confirmModifier,
    dismissModifier = dismissModifier,
    expressive = expressive,
  ) {
    Message(message)
  }
}

@Composable
fun NoticeDialog(
  message: String,
  confirmText: String,
  onDismiss: () -> Unit,
  title: String? = null,
  confirmModifier: Modifier = Modifier,
  expressive: Boolean = true,
) {
  EhAlertDialog(
    onDismissRequest = onDismiss,
    onConfirm = onDismiss,
    confirmText = confirmText,
    dismissText = null,
    title = title,
    confirmModifier = confirmModifier,
    expressive = expressive,
  ) {
    Message(message)
  }
}

/**
 * A dialog of [rows] to pick one from, under [title] when there is one, with [selected] marked
 * checked and an optional [footer] below the list; [rowTag] names each row. [details] holds a line
 * under each row, blank for none.
 */
@Composable
fun SelectItemDialog(
  rows: List<String>,
  onDismissRequest: () -> Unit,
  onPick: (Int) -> Unit,
  rowTag: (Int) -> String,
  title: String? = null,
  selected: Int? = null,
  details: List<String>? = null,
  footer: (@Composable () -> Unit)? = null,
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
      // Measured after the title and the footer, so a long list leaves them their room.
      FastScrollLazyColumn(Modifier.weight(1f, fill = false)) {
        itemsIndexed(rows, contentType = { _, _ -> "choice" }) { index, row ->
          CheckableItem(
            text = row,
            checked = index == selected,
            detail = details?.getOrNull(index)?.ifEmpty { null },
            modifier =
              Modifier.fillMaxWidth()
                .clickable { onPick(index) }
                .padding(horizontal = 8.dp)
                .testTag(rowTag(index)),
          )
        }
      }
      footer?.invoke()
    }
  }
}

/**
 * Confirmation dialog for removing a download, with a check box asking whether to also delete the
 * downloaded files; [onConfirm] receives the final check-box state.
 */
@Composable
fun ConfirmRemoveDialog(
  key: Any,
  title: String,
  message: String,
  filesText: String,
  initialFiles: Boolean,
  labels: DialogLabels,
  onConfirm: (Boolean) -> Unit,
  onDismiss: () -> Unit,
  confirmModifier: Modifier = Modifier,
  filesTag: String,
) {
  var files by remember(key) { mutableStateOf(initialFiles) }
  EhAlertDialog(
    onDismissRequest = onDismiss,
    onConfirm = { onConfirm(files) },
    confirmText = labels.confirm,
    dismissText = labels.dismiss,
    title = title,
    confirmModifier = confirmModifier,
  ) {
    Column {
      // The message gives way, so the check box stays in view below it.
      Message(
        message,
        Modifier.weight(1f, fill = false),
        style = MaterialTheme.typography.titleMedium,
      )
      Spacer(Modifier.height(16.dp))
      LabeledCheckbox(
        checked = files,
        onCheckedChange = { files = it },
        label = filesText,
        modifier = Modifier.fillMaxWidth().testTag(filesTag),
        indication = null,
      )
    }
  }
}

private val TransparentBrush = SolidColor(Color.Transparent)

@Composable
fun transparentCardBorder(): BorderStroke =
  CardDefaults.outlinedCardBorder().copy(brush = TransparentBrush)

private val SheetBlur = 10.dp

/** Applies an animated blur while [blurred] is true without recomposing on each frame. */
@Composable
fun Modifier.animatedBlur(blurred: Boolean): Modifier {
  val blur = animateDpAsState(if (blurred) SheetBlur else 0.dp)
  return graphicsLayer {
    val px = blur.value.toPx()
    if (px > 0f) {
      renderEffect = BlurEffect(px, px, TileMode.Clamp)
      clip = true
    } else {
      renderEffect = null
      clip = false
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
