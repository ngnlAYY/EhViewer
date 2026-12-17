package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import uniffi.ehviewer.ListBody
import uniffi.ehviewer.ListFooter

/** The test tag of the footer's retry button area. */
const val LIST_FOOTER_TAG = "list-footer"

/** The screen of an empty list: a large [icon] over [text]. */
@Composable
fun EmptyState(
  text: String,
  modifier: Modifier = Modifier,
  icon: ImageVector = EhIcons.History,
  horizontalPadding: Dp = 16.dp,
) {
  Column(
    modifier = modifier.fillMaxSize().padding(horizontal = horizontalPadding),
    verticalArrangement = Arrangement.Center,
    horizontalAlignment = Alignment.CenterHorizontally,
  ) {
    Icon(
      imageVector = icon,
      contentDescription = null,
      modifier = Modifier.padding(16.dp).size(120.dp),
      tint = MaterialTheme.colorScheme.primary,
    )
    Text(text = text, style = MaterialTheme.typography.headlineMedium, textAlign = TextAlign.Center)
  }
}

/**
 * The screen of a failed list: a large sad icon over [text]. [modifier] shapes the column of the
 * icon and the text, which the screen centers.
 */
@Composable
fun ErrorTip(text: String, modifier: Modifier = Modifier) {
  Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
    Column(modifier = modifier, horizontalAlignment = Alignment.CenterHorizontally) {
      Icon(
        imageVector = EhIcons.SadAndroid,
        contentDescription = null,
        modifier = Modifier.padding(16.dp).size(120.dp),
        tint = MaterialTheme.colorScheme.tertiary,
      )
      Text(text = text, style = MaterialTheme.typography.bodyLarge, textAlign = TextAlign.Center)
    }
  }
}

/** The indicator of a list that is loading. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LoadingIndicator(modifier: Modifier = Modifier) {
  LinearWavyProgressIndicator(modifier = modifier.fillMaxWidth())
}

/** The indicator of a list whose load failed: the message and a retry button. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LoadFailure(
  message: String,
  retryText: String,
  onRetry: () -> Unit,
  modifier: Modifier = Modifier,
) {
  Column(modifier = modifier, horizontalAlignment = Alignment.CenterHorizontally) {
    Text(text = message)
    Button(onClick = onRetry, shapes = ButtonDefaults.shapes()) { Text(text = retryText) }
  }
}

/** What follows the last gallery: the progress or the failure of the next page. */
@Composable
fun Footer(footer: ListFooter, onRetry: () -> Unit) {
  Box(Modifier.fillMaxWidth().testTag(LIST_FOOTER_TAG), contentAlignment = Alignment.Center) {
    when (footer) {
      ListFooter.Nothing -> Unit
      ListFooter.Loading -> LoadingIndicator()
      is ListFooter.Failed -> LoadFailure(footer.message, footer.retryText, onRetry)
    }
  }
}

/**
 * Pull-to-refresh container over [rows] with spinner, retryable failure, and empty overlays driven
 * by [body].
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun RefreshableListBody(
  body: ListBody,
  refreshing: Boolean,
  pullOffered: Boolean,
  onRefresh: () -> Unit,
  onRetry: () -> Unit,
  padding: PaddingValues,
  failureWidth: Dp,
  spinnerTag: String,
  failureTag: String,
  wrapEmptyInSurface: Boolean = false,
  rows: @Composable () -> Unit,
) {
  val refreshState = rememberPullToRefreshState()
  PullToRefreshBox(
    isRefreshing = refreshing,
    onRefresh = onRefresh,
    modifier = Modifier.fillMaxSize(),
    state = refreshState,
    enabled = pullOffered,
    indicator = {
      PullToRefreshDefaults.LoadingIndicator(
        state = refreshState,
        isRefreshing = refreshing,
        modifier = Modifier.align(Alignment.TopCenter).padding(top = padding.calculateTopPadding()),
      )
    },
  ) {
    rows()
    when (body) {
      ListBody.Spinner ->
        Surface(Modifier.fillMaxSize()) {
          Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            CircularWavyProgressIndicator(Modifier.testTag(spinnerTag))
          }
        }
      is ListBody.Failed ->
        Surface(Modifier.fillMaxSize()) {
          ErrorTip(
            body.message,
            Modifier.widthIn(max = failureWidth)
              .clip(MaterialTheme.shapes.small)
              .clickable(onClick = onRetry)
              .testTag(failureTag),
          )
        }
      is ListBody.Empty -> {
        val tip: @Composable () -> Unit = {
          ErrorTip(body.message, Modifier.widthIn(max = failureWidth))
        }
        if (wrapEmptyInSurface) Surface(Modifier.fillMaxSize()) { tip() } else tip()
      }
      ListBody.Rows -> Unit
    }
  }
}
