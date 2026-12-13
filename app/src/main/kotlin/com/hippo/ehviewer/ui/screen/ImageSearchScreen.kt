package com.hippo.ehviewer.ui.screen

import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia.ImageOnly
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.plus
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.dimensionResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.core.net.toUri
import com.ehviewer.core.files.toOkioPath
import com.ehviewer.core.i18n.R
import com.ehviewer.core.ui.util.snackBarPadding
import com.ehviewer.core.util.launch
import com.ehviewer.core.util.launchUI
import com.ehviewer.core.util.withIOContext
import com.hippo.ehviewer.client.data.ListUrlBuilder
import com.hippo.ehviewer.client.data.ListUrlBuilder.Companion.MODE_IMAGE_SEARCH
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.ui.main.ImageSearch
import com.hippo.ehviewer.util.pickVisualMedia
import com.hippo.ehviewer.util.sha1
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import moe.tarsin.navigate
import moe.tarsin.snackbar

@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.ImageSearchScreen(navigator: DestinationsNavigator) =
  Screen(navigator) {
    val selectImageFirst = stringResource(R.string.select_image_first)
    val marginH = dimensionResource(id = com.hippo.ehviewer.R.dimen.gallery_list_margin_h)
    val marginV = dimensionResource(id = com.hippo.ehviewer.R.dimen.gallery_list_margin_v)
    val model = rememberImageSearchScreenModel()
    val controller =
      remember(model) {
        ImageSearchController(
          model = model,
          launch = { launch(block = it) },
          pickImage = { pickVisualMedia(ImageOnly)?.toString() },
          showSelectImageFirst = { launch { snackbar(selectImageFirst) } },
          searchImage = { image ->
            launchUI {
              navigate(
                ListUrlBuilder(
                    mode = MODE_IMAGE_SEARCH,
                    hash = withIOContext { image.toUri().toOkioPath().sha1() },
                  )
                  .asDst()
              )
            }
          },
        )
      }
    val image = model.view.image
    val imageUri = remember(image) { image?.toUri() }

    Scaffold(
      topBar = {
        TopAppBar(title = { Text(text = stringResource(id = R.string.image_search)) })
      },
      floatingActionButton = {
        FloatingActionButton(
          onClick = controller::search,
          modifier = Modifier.snackBarPadding(),
        ) {
          Icon(imageVector = Icons.Default.Search, contentDescription = null)
        }
      },
    ) { contentPadding ->
      ElevatedCard(
        modifier =
          Modifier.padding(paddingValues = contentPadding + PaddingValues(marginH, marginV))
            .padding(
              vertical = dimensionResource(id = com.hippo.ehviewer.R.dimen.search_layout_margin_v)
            )
      ) {
        Column(
          modifier =
            Modifier.padding(
                horizontal =
                  dimensionResource(id = com.hippo.ehviewer.R.dimen.search_category_padding_h),
                vertical =
                  dimensionResource(id = com.hippo.ehviewer.R.dimen.search_category_padding_v),
              )
              .fillMaxWidth(),
          horizontalAlignment = Alignment.CenterHorizontally,
        ) {
          Text(
            text = stringResource(id = R.string.search_image),
            modifier =
              Modifier.height(
                dimensionResource(id = com.hippo.ehviewer.R.dimen.search_category_title_height)
              ),
            fontWeight = FontWeight.Bold,
            style = MaterialTheme.typography.titleMedium,
          )
          ImageSearch(
            image = imageUri,
            onSelectImage = controller::selectImage,
          )
        }
      }
    }
  }
