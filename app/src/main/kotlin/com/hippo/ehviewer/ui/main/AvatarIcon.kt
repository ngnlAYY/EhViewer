package com.hippo.ehviewer.ui.main

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.animateFloatAsState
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
import androidx.compose.material.icons.filled.NoAccounts
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.RestartAlt
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.dimensionResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import arrow.core.Either
import coil3.compose.AsyncImage
import coil3.network.HttpException
import com.ehviewer.core.i18n.R
import com.ehviewer.core.ui.component.RollingNumber
import com.ehviewer.core.ui.component.RollingNumberPlaceholder
import com.ehviewer.core.util.launch
import com.ehviewer.core.util.launchIO
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.auth.avatarFailureRefreshesProfile
import com.hippo.ehviewer.bridge.screen.LimitsSummary
import com.hippo.ehviewer.collectAsState
import com.hippo.ehviewer.ui.login.refreshAccountInfo
import com.hippo.ehviewer.ui.tools.DialogState
import com.hippo.ehviewer.ui.tools.awaitConfirmationOrCancel
import com.hippo.ehviewer.util.displayString
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import kotlinx.coroutines.CoroutineScope
import moe.tarsin.snackbar

@Composable
context(_: CoroutineScope, _: DialogState, _: SnackbarHostState, _: DestinationsNavigator)
fun AvatarIcon() {
  val hasSignedIn by Settings.hasSignedIn.collectAsState()
  if (hasSignedIn) {
    val limits = LocalImageLimits.current
    val result by limits.answer.collectAsState()
    val controller =
      remember(limits) {
        AvatarController(
          limits = limits,
          showLimits = { reset ->
            awaitConfirmationOrCancel(
              title = R.string.image_limits,
              showConfirmButton = false,
              showCancelButton = false,
            ) {
              LimitsContent(result, reset)
            }
          },
          confirmSignIn = { confirmSignIn() },
          showFailure = { e -> launch { snackbar(e.displayString()) } },
        )
      }
    IconButton(
      onClick = { launch { controller.tapped() } },
      shapes = IconButtonDefaults.shapes(),
    ) {
      val avatar by Settings.avatar.collectAsState()
      AnimatedContent(targetState = avatar == null) { noAvatar ->
        if (noAvatar) {
          Icon(imageVector = Icons.Default.Person, contentDescription = null)
        } else {
          AsyncImage(
            model = avatar,
            contentDescription = null,
            onError = { (_, r) ->
              val e = r.throwable
              if (avatarFailureRefreshesProfile((e as? HttpException)?.response?.code)) {
                launchIO { refreshAccountInfo() }
              }
            },
            modifier = Modifier.clip(CircleShape),
            contentScale = ContentScale.Crop,
          )
        }
      }
    }
  } else {
    val limits = LocalImageLimits.current
    val controller =
      remember(limits) {
        AvatarController(
          limits = limits,
          showLimits = { error("A guest has no limits") },
          confirmSignIn = { confirmSignIn() },
          showFailure = { e -> launch { snackbar(e.displayString()) } },
        )
      }
    IconButton(
      onClick = { launch { controller.guestTapped() } },
      shapes = IconButtonDefaults.shapes(),
    ) {
      Icon(imageVector = Icons.Default.NoAccounts, contentDescription = null)
    }
  }
}

context(_: DialogState)
private suspend fun confirmSignIn() =
  awaitConfirmationOrCancel(
    confirmText = R.string.sign_in,
    showCancelButton = false,
    text = { Text(text = stringResource(id = R.string.settings_eh_identity_cookies_guest)) },
  )

@Composable
context(_: CoroutineScope)
private fun LimitsContent(result: LimitsAnswer, reset: suspend () -> Unit) {
  val animatedAlpha by animateFloatAsState(if (remember { result } == result) 0.5f else 1f)
  result.onNone {
    Column(
      modifier = Modifier.fillMaxWidth(),
      horizontalAlignment = Alignment.CenterHorizontally,
    ) {
      CircularWavyProgressIndicator()
      Spacer(
        modifier = Modifier.size(dimensionResource(id = com.hippo.ehviewer.R.dimen.keyline_margin))
      )
      Text(text = stringResource(id = R.string.please_wait))
    }
  }
  result.onSome { current ->
    Box(modifier = Modifier.graphicsLayer { alpha = animatedAlpha }) {
      when (current) {
        is Either.Left -> Text(text = current.value)
        is Either.Right ->
          Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val limits = current.value
            if (limits.meter) {
              val value by animateFloatAsState(limits.current.toFloat() / limits.maximum)
              LinearWavyProgressIndicator(
                progress = { value },
                modifier = Modifier.height(12.dp).fillMaxWidth(),
              )
            }
            when (limits.summary) {
              LimitsSummary.RESTRICTED ->
                Text(text = stringResource(id = R.string.image_limits_restricted))
              LimitsSummary.NORMAL -> Text(text = stringResource(id = R.string.image_limits_normal))
              LimitsSummary.COUNT ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                  Text(text = stringResource(id = R.string.image_limits_summary))
                  RollingNumber(number = limits.current)
                  Text(text = " / ")
                  RollingNumberPlaceholder(number = limits.maximum)
                }
            }
            Text(text = stringResource(id = R.string.current_funds))
            Row(
              modifier = Modifier.fillMaxWidth(),
              horizontalArrangement = Arrangement.SpaceAround,
            ) {
              FundsItem(
                type = "GP",
                amount = limits.gp,
              )
              FundsItem(
                type = "C",
                amount = limits.credit,
              )
            }
            limits.resetCost?.let { cost ->
              Button(
                onClick = { launchIO { reset() } },
                shapes = ButtonDefaults.shapes(),
                modifier = Modifier.align(Alignment.CenterHorizontally),
              ) {
                Icon(
                  imageVector = Icons.Default.RestartAlt,
                  contentDescription = stringResource(id = R.string.reset),
                )
                Text(text = stringResource(id = R.string.reset_cost, cost))
              }
            }
          }
      }
    }
  }
}
