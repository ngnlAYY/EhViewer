package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.DrawerDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MediumFlexibleTopAppBar
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarColors
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag

const val BACK_TAG = "back-button"

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun BackButton(onClick: () -> Unit) {
  IconButton(
    onClick = onClick,
    modifier = Modifier.testTag(BACK_TAG),
    shapes = IconButtonDefaults.shapes(),
  ) {
    Icon(Icons.AutoMirrored.Default.ArrowBack, contentDescription = null)
  }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EhTopAppBar(
  title: String,
  modifier: Modifier = Modifier,
  onBack: (() -> Unit)? = null,
  actions: @Composable RowScope.() -> Unit = {},
  scrollBehavior: TopAppBarScrollBehavior? = null,
) {
  TopAppBar(
    title = { Text(text = title) },
    modifier = modifier,
    navigationIcon = { onBack?.let { BackButton(it) } },
    actions = actions,
    scrollBehavior = scrollBehavior,
  )
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun EhCollapsingTopAppBar(
  title: String,
  scrollBehavior: TopAppBarScrollBehavior,
  modifier: Modifier = Modifier,
  onBack: (() -> Unit)? = null,
  actions: @Composable RowScope.() -> Unit = {},
) {
  MediumFlexibleTopAppBar(
    title = { Text(text = title) },
    modifier = modifier,
    navigationIcon = { onBack?.let { BackButton(it) } },
    actions = actions,
    scrollBehavior = scrollBehavior,
  )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun drawerTopAppBarColors(): TopAppBarColors =
  TopAppBarDefaults.topAppBarColors(
    containerColor = DrawerDefaults.modalContainerColor,
    scrolledContainerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
  )

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EhDrawerTopAppBar(title: String, modifier: Modifier = Modifier) {
  TopAppBar(
    title = { Text(text = title) },
    modifier = modifier,
    windowInsets = WindowInsets(),
    colors = drawerTopAppBarColors(),
  )
}
