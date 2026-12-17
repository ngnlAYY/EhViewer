package moe.tarsin.ehviewer.rust.ui.screen.list

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Person
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Badge
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.RollingNumber
import moe.tarsin.ehviewer.rust.ui.image.rememberPicture
import uniffi.ehviewer.AccountDialog
import uniffi.ehviewer.AccountSnapshot
import uniffi.ehviewer.LimitsBody
import uniffi.ehviewer.LimitsSummary

/** The test tag of the account button. */
const val ACCOUNT_BUTTON_TAG = "account-button"

/** The test tag of the account avatar. */
const val AVATAR_TAG = "account-avatar"

/** The test tag of the limits dialog's reset button. */
const val RESET_BUTTON_TAG = "limits-reset"

/** The test tag of the limits dialog's spinner. */
const val LIMITS_SPINNER_TAG = "limits-spinner"

/** The test tag of the sign-in question's button. */
const val SIGN_IN_BUTTON_TAG = "account-sign-in"

private val Keyline = 16.dp

/** How opaque the limits are while they load again. */
private const val RELOADING_ALPHA = 0.5f

/**
 * The account button of the search bar: the avatar of a signed-in account, a person without one,
 * and the crossed-out person of a guest.
 */
@Composable
fun AccountButton(account: AccountSnapshot, onClick: () -> Unit, modifier: Modifier = Modifier) {
  IconButton(
    onClick = onClick,
    modifier = modifier.testTag(ACCOUNT_BUTTON_TAG),
    shapes = IconButtonDefaults.shapes(),
  ) {
    if (!account.signedIn) {
      Icon(EhIcons.NoAccounts, contentDescription = null)
    } else {
      val picture = account.avatar?.let { rememberPicture(it).value }
      AnimatedContent(targetState = picture) { loaded ->
        if (loaded == null) {
          Icon(Icons.Default.Person, contentDescription = null)
        } else {
          Image(
            bitmap = loaded,
            contentDescription = null,
            modifier = Modifier.clip(CircleShape).testTag(AVATAR_TAG),
            contentScale = ContentScale.Crop,
          )
        }
      }
    }
  }
}

/** The inputs of the account button's dialogs. */
internal class AccountActions(
  val dismissDialog: () -> Unit,
  val resetLimits: () -> Unit,
  val signInConfirmed: () -> Unit,
  val dismissNotice: () -> Unit,
)

/** The dialog the account button opened and the message of its last failure. */
@Composable
internal fun AccountDialogs(
  account: AccountSnapshot,
  actions: AccountActions,
  labels: DialogLabels,
  tip: (String) -> Unit,
) {
  when (val dialog = account.dialog) {
    null -> Unit
    is AccountDialog.Limits ->
      AlertDialog(
        onDismissRequest = actions.dismissDialog,
        confirmButton = {},
        title = { Text(dialog.title) },
        text = { LimitsContent(dialog.body, actions.resetLimits) },
      )
    is AccountDialog.SignIn ->
      AlertDialog(
        onDismissRequest = actions.dismissDialog,
        confirmButton = {
          TextButton(
            onClick = actions.signInConfirmed,
            modifier = Modifier.testTag(SIGN_IN_BUTTON_TAG),
          ) {
            Text(dialog.confirm)
          }
        },
        text = { Text(dialog.message) },
      )
  }
  val notice = account.notice
  LaunchedEffect(notice) {
    if (notice != null) {
      tip(notice)
      actions.dismissNotice()
    }
  }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun LimitsContent(body: LimitsBody, onReset: () -> Unit) {
  when (body) {
    is LimitsBody.Loading ->
      Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        CircularWavyProgressIndicator(Modifier.testTag(LIMITS_SPINNER_TAG))
        Spacer(Modifier.size(Keyline))
        Text(body.text)
      }
    is LimitsBody.Failed -> Text(body.message)
    is LimitsBody.Loaded -> {
      val alpha by animateFloatAsState(if (body.refreshing) RELOADING_ALPHA else 1f)
      Column(
        modifier = Modifier.graphicsLayer { this.alpha = alpha },
        verticalArrangement = Arrangement.spacedBy(8.dp),
      ) {
        body.meter?.let { meter ->
          val progress by animateFloatAsState(meter)
          LinearWavyProgressIndicator(
            progress = { progress },
            modifier = Modifier.height(12.dp).fillMaxWidth(),
          )
        }
        when (val summary = body.summary) {
          is LimitsSummary.Restricted -> Text(summary.text)
          is LimitsSummary.Normal -> Text(summary.text)
          is LimitsSummary.Count ->
            Row(verticalAlignment = Alignment.CenterVertically) {
              Text(summary.text)
              RollingNumber(summary.current)
              Text(" / ${summary.maximum}")
            }
        }
        Text(body.fundsText)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceAround) {
          FundsItem("GP", body.gp, suffix = "k")
          FundsItem("C", body.credit)
        }
        body.reset?.let { reset ->
          Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
            Button(
              onClick = onReset,
              shapes = ButtonDefaults.shapes(),
              modifier = Modifier.testTag(RESET_BUTTON_TAG),
            ) {
              Icon(EhIcons.RestartAlt, contentDescription = reset.description)
              Text(reset.text)
            }
          }
        }
      }
    }
  }
}

@Composable
private fun FundsItem(type: String, amount: Int, suffix: String = "") {
  Row(
    horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally),
    verticalAlignment = Alignment.CenterVertically,
  ) {
    Badge(containerColor = MaterialTheme.colorScheme.primaryContainer) { Text(type) }
    RollingNumber(amount, style = LocalTextStyle.current, separator = true)
    if (suffix.isNotEmpty()) Text(suffix)
  }
}
