package moe.tarsin.ehviewer.rust.ui.screen

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.Card
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.image.PickedImage

/** The test tag of the select image button. */
const val SELECT_IMAGE_TAG = "image-search-select"

/** The test tag of the search button. */
const val IMAGE_SEARCH_TAG = "image-search-search"

/** The test tag of the preview card of the picked image. */
const val IMAGE_PREVIEW_TAG = "image-search-preview"

/** The longest side of the preview of the picked image. */
private val PreviewSize = 240.dp

/**
 * The image search screen: a card that names the search, previews the picked image and has the
 * button that picks one, and the button that searches with it. The screen's top bar is the
 * navigation host's.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun ImageSearchScreen(surface: ImageSearchSurface, modifier: Modifier = Modifier) {
  val snapshot by surface.snapshot.collectAsState(null)
  val state = snapshot ?: return
  val snackbars = remember { SnackbarHostState() }
  val notice = state.notice
  LaunchedEffect(notice) {
    if (notice != null) {
      snackbars.showSnackbar(notice)
      surface.dismissNotice()
    }
  }
  Box(modifier.fillMaxSize()) {
    ElevatedCard(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)) {
      Column(
        modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
      ) {
        Text(
          state.heading,
          modifier = Modifier.height(24.dp),
          fontWeight = FontWeight.Bold,
          style = MaterialTheme.typography.titleMedium,
        )
        AnimatedVisibility(visible = state.image != null) {
          Card(Modifier.padding(vertical = 8.dp).testTag(IMAGE_PREVIEW_TAG)) {
            state.image?.let {
              PickedImage(it, Modifier.sizeIn(maxWidth = PreviewSize, maxHeight = PreviewSize))
            }
          }
        }
        FilledTonalButton(
          onClick = surface::selectImage,
          modifier = Modifier.fillMaxWidth().padding(8.dp).testTag(SELECT_IMAGE_TAG),
        ) {
          Text(state.selectText)
        }
      }
    }
    Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth()) {
      FloatingActionButton(
        onClick = surface::search,
        modifier = Modifier.align(Alignment.End).padding(16.dp).testTag(IMAGE_SEARCH_TAG),
      ) {
        Icon(Icons.Default.Search, contentDescription = null)
      }
      SnackbarHost(snackbars)
    }
  }
}
