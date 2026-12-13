package com.hippo.ehviewer.ui.screen

import android.content.Context
import android.view.ViewConfiguration
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.DriveFileMove
import androidx.compose.material.icons.automirrored.filled.LastPage
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.DoneAll
import androidx.compose.material.icons.filled.Download
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material.icons.outlined.FolderSpecial
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.currentRecomposeScope
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.paging.compose.collectAsLazyPagingItems
import com.ehviewer.core.i18n.R
import com.ehviewer.core.model.BaseGalleryInfo
import com.ehviewer.core.ui.component.FAB_ANIMATE_TIME
import com.ehviewer.core.ui.component.FabLayout
import com.ehviewer.core.ui.component.LocalSideSheetState
import com.ehviewer.core.ui.component.ProvideSideSheetContent
import com.ehviewer.core.ui.icons.EhIcons
import com.ehviewer.core.ui.icons.filled.GoTo
import com.ehviewer.core.ui.util.asyncState
import com.ehviewer.core.ui.util.thenIf
import com.ehviewer.core.util.launch
import com.ehviewer.core.util.mapToLongArray
import com.ehviewer.core.util.onEachLatest
import com.ehviewer.core.util.withUIContext
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.gallery.FavoriteBatchPlan
import com.hippo.ehviewer.bridge.gallery.executeFavoriteBatch
import com.hippo.ehviewer.client.EhEngine
import com.hippo.ehviewer.client.data.FavListUrlBuilder
import com.hippo.ehviewer.collectAsState
import com.hippo.ehviewer.ui.DrawerHandle
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.ui.awaitSelectDate
import com.hippo.ehviewer.ui.main.AvatarIcon
import com.hippo.ehviewer.ui.main.GalleryInfoGridItem
import com.hippo.ehviewer.ui.main.GalleryInfoListItem
import com.hippo.ehviewer.ui.main.GalleryList
import com.hippo.ehviewer.ui.startDownload
import com.hippo.ehviewer.ui.tools.awaitConfirmationOrCancel
import com.hippo.ehviewer.ui.tools.awaitSelectItem
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import moe.tarsin.coroutines.runSwallowingWithUI
import moe.tarsin.navigate

@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.FavouritesScreen(
  navigator: DestinationsNavigator,
  viewModel: FavoritesViewModel = viewModel(),
) =
  Screen(navigator) {
    // Immutables
    val localFavName = stringResource(R.string.local_favorites)
    val cloudFavName = stringResource(R.string.cloud_favorites)
    val animateItems by Settings.animateItems.collectAsState()
    val hasSignedIn by Settings.hasSignedIn.collectAsState()

    // Meta State
    var urlBuilder by viewModel.urlBuilder
    var searchBarExpanded by rememberSaveable { mutableStateOf(false) }
    var searchBarOffsetY by remember { mutableIntStateOf(0) }
    var fabExpanded by remember { mutableStateOf(false) }
    var fabHidden by remember { mutableStateOf(false) }

    // Derived State
    val keyword = urlBuilder.keyword
    val heading = remember(urlBuilder) { planFavoritesHeading(urlBuilder.favCat, keyword) }
    val favCatName =
      remember(urlBuilder) {
        when (heading.name) {
          FavoritesName.CATEGORY -> Settings.favCat[urlBuilder.favCat]
          FavoritesName.LOCAL -> localFavName
          FavoritesName.CLOUD -> cloudFavName
        }.also { if (heading.showSearchBar) searchBarOffsetY = 0 }
      }
    val title =
      if (heading.withKeyword) {
        stringResource(R.string.favorites_title_2, favCatName, keyword.orEmpty())
      } else {
        stringResource(R.string.favorites_title, favCatName)
      }
    val density = LocalDensity.current
    val searchBarHint = stringResource(R.string.search_bar_hint, favCatName)
    val data = viewModel.data.collectAsLazyPagingItems()

    val selection = remember { ListSelection(key = BaseGalleryInfo::gid) }
    val look = remember(selection.selecting) { planSelectionLook(selection.selecting) }

    val scope = contextOf<CoroutineScope>()
    val favorites = remember {
      FavoritesController(
        steps =
          object : FavoritesSteps {
            override fun loadCategory(category: Int) {
              urlBuilder = FavListUrlBuilder(category)
            }

            override fun refreshList() = data.refresh()

            override fun rememberCategory(category: Int) {
              Settings.recentFavCat = category
            }

            override fun showFab() {
              fabHidden = false
            }

            override fun hideFab() {
              fabHidden = true
            }

            override fun clearSelection() = selection.clear()

            override fun searchCategory(keyword: String) {
              urlBuilder = FavListUrlBuilder(urlBuilder.favCat, keyword)
            }

            override suspend fun openRandomLocal() {
              EhDB.randomLocalFav()?.let { info -> withUIContext { navigate(info.asDst()) } }
            }

            override suspend fun pickDate() = awaitSelectDate()

            override fun seekDate(date: String) {
              urlBuilder = urlBuilder.seek(date)
            }

            override fun resetPosition() {
              urlBuilder = urlBuilder.copy(jumpTo = null, prev = null, next = null)
            }

            override fun jumpToOldest() {
              urlBuilder = urlBuilder.lastPage()
            }

            override fun takeSelection() = selection.take()

            override suspend fun download(galleries: List<BaseGalleryInfo>) {
              runSwallowingWithUI { startDownload(false, *galleries.toTypedArray()) }
            }

            override suspend fun confirmDelete(count: Int) {
              awaitConfirmationOrCancel(title = R.string.delete_favorites_dialog_title) {
                Text(text = stringResource(R.string.delete_favorites_dialog_message, count))
              }
            }

            override fun shownCategory() = urlBuilder.favCat

            override suspend fun pickDestination(categories: List<Int>) =
              awaitSelectItem(
                categories.map { category ->
                  if (category == FavListUrlBuilder.FAV_CAT_LOCAL) {
                    localFavName
                  } else {
                    Settings.favCat[category]
                  }
                },
                R.string.move_favorites_dialog_title,
              )

            override suspend fun runBatch(
              plan: FavoriteBatchPlan,
              galleries: List<BaseGalleryInfo>,
              source: Int,
              destination: Int?,
            ) {
              val gids = galleries.mapToLongArray(BaseGalleryInfo::gid)
              runSwallowingWithUI {
                executeFavoriteBatch(
                  plan,
                  removeLocal = { EhDB.removeLocalFavorites(galleries) },
                  removeCloud = {
                    check(destination == null) { "Unexpected cloud deletion intent" }
                    EhEngine.modifyFavorites(gids, source, -1)
                  },
                  upload = {
                    val to = checkNotNull(destination) { "Unexpected upload intent" }
                    EhEngine.addFavorites(galleries.map { it.gid to it.token }, to)
                  },
                  saveLocal = {
                    checkNotNull(destination) { "Unexpected save intent" }
                    EhDB.putLocalFavorites(galleries)
                  },
                  moveCloud = {
                    val to = checkNotNull(destination) { "Unexpected move intent" }
                    EhEngine.modifyFavorites(gids, source, to)
                  },
                )
              }
            }
          },
        scope = scope,
      )
    }

    ProvideSideSheetContent { sheetState ->
      val localFavCount by viewModel.localFavCount.collectAsState(0)
      TopAppBar(
        title = { Text(text = stringResource(id = R.string.collections)) },
        windowInsets = WindowInsets(),
        colors = topBarOnDrawerColor(),
      )
      val scope = currentRecomposeScope
      LaunchedEffect(Unit) {
        Settings.favChangesFlow.collect {
          scope.invalidate()
        }
      }
      val rows = remember(hasSignedIn) { planFavoritesSheet(hasSignedIn) }
      val names = Settings.favCat
      val counts = Settings.favCount
      val faves = rows.map { category ->
        category to
          when (category) {
            FavListUrlBuilder.FAV_CAT_LOCAL -> localFavName to localFavCount
            FavListUrlBuilder.FAV_CAT_ALL -> cloudFavName to Settings.favCloudCount
            else -> names[category] to counts[category]
          }
      }
      Column(
        modifier =
          Modifier.verticalScroll(rememberScrollState())
            .padding(horizontal = 4.dp)
            .windowInsetsPadding(WindowInsets.systemBars.only(WindowInsetsSides.Bottom))
      ) {
        faves.forEach { (category, row) ->
          val (name, count) = row
          ListItem(
            headlineContent = { Text(text = name) },
            trailingContent = {
              Text(text = count.toString(), style = MaterialTheme.typography.bodyLarge)
            },
            modifier =
              Modifier.clip(CardDefaults.shape).clickable {
                favorites.categoryPicked(category) { launch { sheetState.close() } }
              },
            colors = listItemOnDrawerColor(urlBuilder.favCat == category),
          )
        }
      }
    }

    DrawerHandle(!look.lockDrawer && !searchBarExpanded)

    SearchBarScreen(
      onApplySearch = { favorites.searchApplied(it) },
      expanded = searchBarExpanded,
      onExpandedChange = {
        searchBarExpanded = it
        favorites.searchBarToggled(it)
      },
      title = title,
      searchFieldHint = searchBarHint,
      localSearch = heading.searchLocally,
      searchBarOffsetY = { searchBarOffsetY },
      trailingIcon = {
        val sheetState = LocalSideSheetState.current
        IconButton(
          onClick = { launch { sheetState.open() } },
          shapes = IconButtonDefaults.shapes(),
        ) {
          Icon(imageVector = Icons.Outlined.FolderSpecial, contentDescription = null)
        }
        AvatarIcon()
      },
    ) { contentPadding ->
      val listMode by Settings.listMode.collectAsState()
      val height by collectListThumbSizeAsState()
      val showPages by Settings.showGalleryPages.collectAsState()
      val showProgress by Settings.showReadingProgress.collectAsState()
      val searchBarConnection = remember {
        val slop = ViewConfiguration.get(contextOf<Context>()).scaledTouchSlop
        val topPaddingPx = with(density) { contentPadding.calculateTopPadding().roundToPx() }
        object : NestedScrollConnection {
          override fun onPostScroll(
            consumed: Offset,
            available: Offset,
            source: NestedScrollSource,
          ): Offset {
            val dy = -consumed.y
            if (dy >= slop) {
              fabHidden = true
            } else if (dy <= -slop / 2) {
              fabHidden = false
            }
            searchBarOffsetY = (searchBarOffsetY - dy).roundToInt().coerceIn(-topPaddingPx, 0)
            return Offset.Zero // We never consume it
          }
        }
      }
      GalleryList(
        data = data,
        contentModifier = Modifier.nestedScroll(searchBarConnection),
        contentPadding = contentPadding,
        listMode = listMode,
        detailItemContent = { info ->
          val checked = info in selection
          CheckableItem(
            checked = checked,
            modifier = Modifier.thenIf(animateItems) { animateItem() },
          ) { interactionSource ->
            GalleryInfoListItem(
              onClick = { selection.tapped(info) { navigate(info.asDst()) } },
              onLongClick = { selection.longPressed(info) },
              info = info,
              showPages = showPages,
              showProgress = showProgress,
              modifier = Modifier.height(height),
              isInFavScene = true,
              interactionSource = interactionSource,
            )
          }
        },
        thumbItemContent = { info ->
          val checked = info in selection
          CheckableItem(
            checked = checked,
            modifier = Modifier.thenIf(animateItems) { animateItem() },
          ) { interactionSource ->
            GalleryInfoGridItem(
              onClick = { selection.tapped(info) { navigate(info.asDst()) } },
              onLongClick = { selection.longPressed(info) },
              info = info,
              showPages = showPages,
              showProgress = showProgress,
              showFavoriteStatus = false,
              interactionSource = interactionSource,
            )
          }
        },
        searchBarOffsetY = { searchBarOffsetY },
        scrollToTopOnRefresh = !heading.keepPlaceOnRefresh,
        onRefresh = { favorites.listPulled() },
        onLoading = { searchBarOffsetY = 0 },
      )
    }

    val hideFab by
      asyncState(
        produce = { fabHidden },
        transform = {
          onEachLatest { hide ->
            if (!hide) delay(FAB_ANIMATE_TIME.toLong())
          }
        },
      )

    val fabs = remember(urlBuilder.favCat) { planFavoritesFabs(urlBuilder.favCat) }
    val selectionFabs = remember { planFavoritesSelectionFabs() }
    FabLayout(
      hidden = hideFab && !look.pinMenu,
      expanded = fabExpanded || look.pinMenu,
      onExpandChanged = { expanded -> selection.menuToggled(expanded) { fabExpanded = it } },
      autoCancel = !look.pinMenu,
    ) {
      (if (look.selectionActions) selectionFabs else fabs).forEach { fab ->
        when (fab) {
          FavoritesFab.SHUFFLE -> onClick(Icons.Default.Shuffle) { favorites.shuffleTapped() }
          FavoritesFab.GO_TO -> onClick(EhIcons.Default.GoTo) { favorites.goToTapped() }
          FavoritesFab.REFRESH -> onClick(Icons.Default.Refresh) { favorites.refreshTapped() }
          FavoritesFab.LAST_PAGE ->
            onClick(Icons.AutoMirrored.Default.LastPage) { favorites.lastPageTapped() }
          FavoritesFab.SELECT_ALL ->
            onClick(Icons.Default.DoneAll, autoClose = false) {
              selection.selectAllTapped(data.itemSnapshotList.items)
            }
          FavoritesFab.DOWNLOAD -> onClick(Icons.Default.Download) { favorites.downloadTapped() }
          FavoritesFab.DELETE -> onClick(Icons.Default.Delete) { favorites.deleteTapped() }
          FavoritesFab.MOVE ->
            onClick(Icons.AutoMirrored.Default.DriveFileMove) { favorites.moveTapped(hasSignedIn) }
        }
      }
    }
  }
