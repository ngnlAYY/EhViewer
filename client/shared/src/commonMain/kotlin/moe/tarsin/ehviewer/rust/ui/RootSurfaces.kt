package moe.tarsin.ehviewer.rust.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.LabeledCheckbox
import uniffi.ehviewer.RootDialog
import uniffi.ehviewer.SnackbarSnapshot
import uniffi.ehviewer.ToastSnapshot

/** The test tag of the dialog's confirm button. */
const val ROOT_DIALOG_CONFIRM_TAG = "root-dialog-confirm"

/** The test tag of the dialog's cancel button. */
const val ROOT_DIALOG_CANCEL_TAG = "root-dialog-cancel"

/** The test tag of the app-link dialog's box. */
const val ROOT_DIALOG_BOX_TAG = "root-dialog-box"

/**
 * Shows a tip to the user as the application root decides: a snackbar of the root's host, queued
 * behind the one showing and replacing an earlier tip, or a toast.
 */
val LocalTip =
  staticCompositionLocalOf<(String) -> Unit> { error("CompositionLocal LocalTip not present!") }

/** Tells the application root that a side sheet of the screen opened (true) or closed (false). */
val LocalSideSheetSettled =
  staticCompositionLocalOf<(Boolean) -> Unit> {
    error("CompositionLocal LocalSideSheetSettled not present!")
  }

/**
 * Shows a snackbar with the action button [action] and a dismiss button in the root's host, until
 * it is answered, and returns whether the action was pressed. A screen's entry calls it and hands
 * the answer to Rust, which decides what the answer does. The snackbar goes when the caller's
 * coroutine ends or a snackbar of the shell replaces it.
 */
val LocalSnackbarOffer =
  staticCompositionLocalOf<suspend (message: String, action: String) -> Boolean> {
    error("CompositionLocal LocalSnackbarOffer not present!")
  }

/**
 * Shows [message] with [action] in this host until it is answered; true when [action] was pressed.
 */
suspend fun SnackbarHostState.offer(message: String, action: String): Boolean =
  showSnackbar(
    message = message,
    actionLabel = action,
    withDismissAction = true,
    duration = SnackbarDuration.Indefinite,
  ) == SnackbarResult.ActionPerformed

/**
 * The height the snackbar host takes above the bottom of the window, which floating buttons add to
 * their own bottom padding so that they rise above a snackbar.
 */
val LocalSnackbarFabPadding =
  compositionLocalOf<State<Dp>> { error("CompositionLocal LocalSnackbarFabPadding not present!") }

@Stable
private class BottomPadding(private val padding: State<Dp>) : PaddingValues {
  override fun calculateBottomPadding(): Dp = padding.value

  override fun calculateLeftPadding(layoutDirection: LayoutDirection): Dp = 0.dp

  override fun calculateRightPadding(layoutDirection: LayoutDirection): Dp = 0.dp

  override fun calculateTopPadding(): Dp = 0.dp
}

/** Keeps the content above the snackbar host. */
@Composable
fun Modifier.snackbarPadding(): Modifier = padding(BottomPadding(LocalSnackbarFabPadding.current))

/**
 * The root's snackbar host. It reports its height to Rust; [insets] keeps a snackbar clear of the
 * system bars when the content does not.
 */
@Composable
fun RootSnackbarHost(state: SnackbarHostState, session: ShellSession, insets: Boolean) {
  val density = LocalDensity.current
  val reported = remember { floatArrayOf(-1f) }
  SnackbarHost(
    hostState = state,
    modifier =
      Modifier.onGloballyPositioned {
        val height = with(density) { it.size.height.toDp().value }
        if (height != reported[0]) {
          reported[0] = height
          session.snackbarMeasured(height)
        }
      },
  ) { data ->
    Snackbar(
      data,
      modifier =
        if (insets) {
          Modifier.windowInsetsPadding(
            WindowInsets.systemBars.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)
          )
        } else {
          Modifier
        },
    )
  }
}

/**
 * Shows the snackbar Rust shows in [state] and reports how it ended. A snackbar Rust replaced or
 * dismissed goes without a report.
 */
@Composable
fun SnackbarEffect(snackbar: SnackbarSnapshot?, state: SnackbarHostState, session: ShellSession) {
  LaunchedEffect(snackbar?.serial) {
    if (snackbar != null) {
      state.currentSnackbarData?.dismiss()
      val result =
        state.showSnackbar(
          message = snackbar.text,
          actionLabel = snackbar.action,
          withDismissAction = snackbar.dismissAction,
          duration =
            if (snackbar.indefinite) SnackbarDuration.Indefinite else SnackbarDuration.Short,
        )
      session.snackbarFinished(snackbar.serial, result == SnackbarResult.ActionPerformed)
    }
  }
}

/** Shows [notice] once via [LocalTip] and invokes [onDismiss] afterward. */
@Composable
fun NoticeEffect(notice: String?, onDismiss: () -> Unit) {
  val tip = LocalTip.current
  val dismiss by rememberUpdatedState(onDismiss)
  LaunchedEffect(notice) {
    if (notice != null) {
      tip(notice)
      dismiss()
    }
  }
}

/** Shows the toast Rust shows and reports it. */
@Composable
fun ToastEffect(toast: ToastSnapshot?, platform: RootPlatform, session: ShellSession) {
  LaunchedEffect(toast?.id) {
    if (toast != null) {
      platform.showToast(toast.text)
      session.toastShown(toast.id)
    }
  }
}

/** The dialog of a startup check. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun StartupDialog(dialog: RootDialog, session: ShellSession, labels: DialogLabels) {
  when (dialog) {
    is RootDialog.DownloadLocation ->
      AlertDialog(
        onDismissRequest = session::dismissDialog,
        confirmButton = { ConfirmButton(dialog.confirm, session) },
        title = { Text(dialog.title) },
        text = { Text(dialog.text, style = MaterialTheme.typography.titleMedium) },
      )
    is RootDialog.AppLinks ->
      AlertDialog(
        onDismissRequest = session::dismissDialog,
        confirmButton = { ConfirmButton(dialog.confirm, session) },
        dismissButton = {
          TextButton(
            onClick = session::cancelDialog,
            modifier = Modifier.testTag(ROOT_DIALOG_CANCEL_TAG),
            shapes = ButtonDefaults.shapes(),
          ) {
            Text(labels.dismiss)
          }
        },
        title = { Text(dialog.title) },
        text = {
          Column {
            Text(dialog.text, style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(16.dp))
            LabeledCheckbox(
              checked = dialog.checked,
              onCheckedChange = session::checkAppLinkBox,
              label = dialog.boxLabel,
              modifier = Modifier.fillMaxWidth().testTag(ROOT_DIALOG_BOX_TAG),
              indication = null,
            )
          }
        },
      )
    is RootDialog.NewVersion ->
      AlertDialog(
        onDismissRequest = session::dismissDialog,
        confirmButton = { ConfirmButton(dialog.confirm, session) },
        dismissButton = {
          TextButton(
            onClick = session::dismissDialog,
            modifier = Modifier.testTag(ROOT_DIALOG_CANCEL_TAG),
            shapes = ButtonDefaults.shapes(),
          ) {
            Text(labels.dismiss)
          }
        },
        title = { Text(dialog.title) },
        text = {
          Column(Modifier.verticalScroll(rememberScrollState())) {
            Text(dialog.version, style = MaterialTheme.typography.headlineSmall)
            Spacer(Modifier.height(16.dp))
            Text(dialog.changelog)
          }
        },
      )
  }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun ConfirmButton(text: String, session: ShellSession) {
  TextButton(
    onClick = session::confirmDialog,
    modifier = Modifier.testTag(ROOT_DIALOG_CONFIRM_TAG),
    shapes = ButtonDefaults.shapes(),
  ) {
    Text(text)
  }
}
