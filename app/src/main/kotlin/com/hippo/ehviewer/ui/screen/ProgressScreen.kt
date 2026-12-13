package com.hippo.ehviewer.ui.screen

import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.ehviewer.core.i18n.R
import com.ehviewer.core.ui.icons.EhIcons
import com.ehviewer.core.ui.icons.big.SadAndroid
import com.ehviewer.core.util.launch
import com.ehviewer.core.util.withUIContext
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.util.displayString
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import moe.tarsin.navigate

@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.ProgressScreen(
  gid: Long,
  token: String,
  page: Int,
  navigator: DestinationsNavigator,
) =
  Screen(navigator) {
    val wrong = stringResource(id = R.string.error_something_wrong_happened)
    val model = rememberProgressScreenModel(gid, token, page)
    val requestToken = LocalGalleryTokenRequest.current
    val controller =
      remember(model) {
        ProgressController(
          model = model,
          launch = { launch(block = it) },
          requestToken = { requestToken(gid, token, page) },
          describe = { it.displayString() },
          openGallery = {
            withUIContext {
              navigator.popBackStack()
              navigate(gid asDstPageTo page with it)
            }
          },
        )
      }
    LaunchedEffect(model) { controller.launched(wrong) }
    Box(
      modifier = Modifier.fillMaxSize().testTag(PROGRESS_SCREEN_TEST_TAG),
      contentAlignment = Alignment.Center,
    ) {
      val error = model.view.error
      if (error != null) {
        Column(
          modifier = Modifier.clickable { controller.retry(wrong) },
          verticalArrangement = Arrangement.Center,
          horizontalAlignment = Alignment.CenterHorizontally,
        ) {
          Icon(
            imageVector = EhIcons.Big.Default.SadAndroid,
            contentDescription = null,
            modifier = Modifier.padding(16.dp),
            tint = MaterialTheme.colorScheme.primary,
          )
          Text(
            text = error,
            style = MaterialTheme.typography.headlineMedium,
          )
        }
      } else {
        CircularWavyProgressIndicator()
      }
    }
  }

/** Stable semantics tag for Activity-level Gallery Navigation instrumentation. */
internal const val PROGRESS_SCREEN_TEST_TAG = "progressScreen"
