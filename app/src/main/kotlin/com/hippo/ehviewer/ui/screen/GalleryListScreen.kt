package com.hippo.ehviewer.ui.screen

import android.content.Context
import android.view.ViewConfiguration
import androidx.activity.compose.ReportDrawnWhen
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.lazy.staggeredgrid.rememberLazyStaggeredGridState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Help
import androidx.compose.material.icons.automirrored.filled.LastPage
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Reorder
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material.icons.outlined.Bookmarks
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.SwipeToDismissBoxDefaults
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.fork.SwipeToDismissBox
import androidx.compose.material3.fork.SwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringArrayResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.createSavedStateHandle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.paging.LoadState
import androidx.paging.compose.collectAsLazyPagingItems
import com.ehviewer.core.database.model.QuickSearch
import com.ehviewer.core.i18n.R
import com.ehviewer.core.ui.component.FAB_ANIMATE_TIME
import com.ehviewer.core.ui.component.FabLayout
import com.ehviewer.core.ui.component.FastScrollLazyColumn
import com.ehviewer.core.ui.component.LocalSideSheetState
import com.ehviewer.core.ui.component.ProvideSideSheetContent
import com.ehviewer.core.ui.icons.EhIcons
import com.ehviewer.core.ui.icons.filled.GoTo
import com.ehviewer.core.ui.util.Await
import com.ehviewer.core.ui.util.HapticFeedbackType
import com.ehviewer.core.ui.util.asyncState
import com.ehviewer.core.ui.util.rememberHapticFeedback
import com.ehviewer.core.ui.util.thenIf
import com.ehviewer.core.util.launch
import com.ehviewer.core.util.launchIO
import com.ehviewer.core.util.onEachLatest
import com.ehviewer.core.util.withUIContext
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.asMutableState
import com.hippo.ehviewer.bridge.gallery.CatalogNumbers
import com.hippo.ehviewer.bridge.gallery.QuickSearchEditPlan
import com.hippo.ehviewer.bridge.gallery.QuickSearchNameError
import com.hippo.ehviewer.bridge.gallery.checkQuickSearchCreation
import com.hippo.ehviewer.bridge.gallery.createQuickSearchName
import com.hippo.ehviewer.bridge.library.ListOrderAction
import com.hippo.ehviewer.bridge.library.finishOrderedList
import com.hippo.ehviewer.bridge.library.moveOrderedList
import com.hippo.ehviewer.bridge.library.planListOrder
import com.hippo.ehviewer.client.EhTagDatabase
import com.hippo.ehviewer.client.EhUtils
import com.hippo.ehviewer.client.data.ListUrlBuilder
import com.hippo.ehviewer.client.data.ListUrlBuilder.Companion.MODE_NORMAL
import com.hippo.ehviewer.client.data.ListUrlBuilder.Companion.MODE_SUBSCRIPTION
import com.hippo.ehviewer.client.data.ListUrlBuilder.Companion.MODE_TOPLIST
import com.hippo.ehviewer.client.data.ListUrlBuilder.Companion.MODE_WHATS_HOT
import com.hippo.ehviewer.client.parser.GalleryDetailUrlParser
import com.hippo.ehviewer.client.parser.GalleryPageUrlParser
import com.hippo.ehviewer.collectAsState
import com.hippo.ehviewer.ui.DrawerHandle
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.ui.awaitSelectDate
import com.hippo.ehviewer.ui.destinations.ProgressScreenDestination
import com.hippo.ehviewer.ui.doGalleryInfoAction
import com.hippo.ehviewer.ui.main.AdvancedSearchOption
import com.hippo.ehviewer.ui.main.AvatarIcon
import com.hippo.ehviewer.ui.main.GalleryInfoGridItem
import com.hippo.ehviewer.ui.main.GalleryInfoListItem
import com.hippo.ehviewer.ui.main.GalleryList
import com.hippo.ehviewer.ui.main.SearchFilter
import com.hippo.ehviewer.ui.tools.DialogState
import com.hippo.ehviewer.ui.tools.awaitConfirmationOrCancel
import com.hippo.ehviewer.ui.tools.awaitInputText
import com.hippo.ehviewer.ui.tools.awaitInputTextWithCheckBox
import com.hippo.ehviewer.ui.tools.rememberMutableStateInDataStore
import com.hippo.ehviewer.util.FavouriteStatusRouter
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import com.ramcosta.composedestinations.spec.Direction
import kotlin.math.roundToInt
import kotlin.random.Random
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import moe.tarsin.navigate
import moe.tarsin.snackbar
import moe.tarsin.string
import sh.calvin.reorderable.ReorderableItem
import sh.calvin.reorderable.rememberReorderableLazyListState

@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.HomePageScreen(navigator: DestinationsNavigator) =
  GalleryListScreen(ListUrlBuilder(), navigator)

@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.SubscriptionScreen(navigator: DestinationsNavigator) =
  GalleryListScreen(ListUrlBuilder(MODE_SUBSCRIPTION), navigator)

@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.WhatshotScreen(navigator: DestinationsNavigator) =
  GalleryListScreen(ListUrlBuilder(MODE_WHATS_HOT), navigator)

@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.ToplistScreen(navigator: DestinationsNavigator) =
  GalleryListScreen(ListUrlBuilder(MODE_TOPLIST, keyword = Settings.recentToplist), navigator)

@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.GalleryListScreen(
  lub: ListUrlBuilder,
  navigator: DestinationsNavigator,
  viewModel: GalleryListViewModel = viewModel {
    GalleryListViewModel(lub, createSavedStateHandle())
  },
) =
  Screen(navigator) {
    val searchFieldState = rememberTextFieldState()
    var urlBuilder by viewModel.urlBuilder
    var searchBarExpanded by rememberSaveable { mutableStateOf(false) }
    var searchBarOffsetY by remember { mutableIntStateOf(0) }
    var fabExpanded by remember { mutableStateOf(false) }
    var fabHidden by remember { mutableStateOf(false) }

    val animateItems by Settings.animateItems.collectAsState()

    var category by rememberMutableStateInDataStore("SearchCategory") { EhUtils.ALL_CATEGORY }
    var advancedSearchOption by
      rememberMutableStateInDataStore("AdvancedSearchOption") { AdvancedSearchOption() }

    DrawerHandle(!searchBarExpanded)

    val density = LocalDensity.current
    val positionalThreshold = SwipeToDismissBoxDefaults.positionalThreshold
    val listState = rememberLazyGridState()
    val gridState = rememberLazyStaggeredGridState()
    val isTopList = remember(urlBuilder) { urlBuilder.mode == MODE_TOPLIST }
    val ehHint = stringResource(R.string.gallery_list_search_bar_hint_e_hentai)
    val exHint = stringResource(R.string.gallery_list_search_bar_hint_exhentai)
    val searchBarHint by rememberUpdatedState(if (EhUtils.isExHentai) exHint else ehHint)
    val suitableTitle = getSuitableTitleForUrlBuilder(urlBuilder)
    val data = viewModel.data.collectAsLazyPagingItems()
    ReportDrawnWhen { data.loadState.refresh !is LoadState.Loading }
    FavouriteStatusRouter.Observe(data)
    val listMode by Settings.listMode.collectAsState()

    val entries = stringArrayResource(id = com.hippo.ehviewer.R.array.toplist_entries)
    val values = stringArrayResource(id = com.hippo.ehviewer.R.array.toplist_values)
    val toplists = remember { entries zip values }
    val quickSearchName = getSuitableTitleForUrlBuilder(urlBuilder, false)
    var saveProgress by Settings.qSSaveProgress.asMutableState()
    var languageFilter by Settings.languageFilter.asMutableState()

    fun getFirstVisibleItemIndex() =
      if (listMode == 0) {
        listState.firstVisibleItemIndex
      } else {
        gridState.firstVisibleItemIndex
      }

    val gotoTitle = stringResource(R.string.go_to)
    val invalidNum = stringResource(R.string.error_invalid_number)
    val outOfRange = stringResource(R.string.error_out_of_range)
    val scope = contextOf<CoroutineScope>()
    val listQuery = remember {
      GalleryListController(
        steps =
          object : ListQuerySteps<ListUrlBuilder> {
            override fun rememberCategory(value: Int) {
              category = value
            }

            override fun showKeyword(keyword: String) =
              searchFieldState.setTextAndPlaceCursorAtEnd(keyword)

            override fun showUploaderKeyword(keyword: String) =
              searchFieldState.setTextAndPlaceCursorAtEnd("uploader:\"$keyword\"")

            override fun showTagKeyword(keyword: String) =
              searchFieldState.setTextAndPlaceCursorAtEnd(wrapTagKeyword(keyword))

            override fun clearSearchField() = searchFieldState.setTextAndPlaceCursorAtEnd("")

            override fun rememberToplist(keyword: String) {
              Settings.recentToplist = keyword
            }

            override fun loadToplist(keyword: String) {
              urlBuilder = ListUrlBuilder(MODE_TOPLIST, keyword = keyword)
            }

            override fun refreshList() = data.refresh()

            override fun showFab() {
              fabHidden = false
            }

            override fun newQuery(text: String, subscription: Boolean): ListUrlBuilder {
              val builder = ListUrlBuilder()
              builder.mode = if (subscription) MODE_SUBSCRIPTION else MODE_NORMAL
              builder.keyword = text
              builder.category = category
              builder.language = languageFilter
              builder.advanceSearch = advancedSearchOption.advanceSearch
              builder.minRating = advancedSearchOption.minRating
              builder.pageFrom = advancedSearchOption.fromPage
              builder.pageTo = advancedSearchOption.toPage
              return builder
            }

            override fun replaceQuery(query: ListUrlBuilder) {
              urlBuilder = query
            }

            override suspend fun awaitSearchBarClosed() = delay(SEARCH_BAR_CLOSE_MILLIS)

            override suspend fun openList(query: ListUrlBuilder) = withUIContext {
              navigate(query.asDst())
            }

            override fun shuffleRange() = urlBuilder.setRange(Random.nextInt(100))

            override fun resetRange() = urlBuilder.setRange(0)

            override suspend fun askToplistPage(check: suspend (input: String) -> PageRejection?) {
              val hint = string(R.string.go_to_hint, urlBuilder.page, TOPLIST_PAGES)
              awaitInputText(title = gotoTitle, hint = hint, isNumber = true) { input ->
                when (check(input)) {
                  PageRejection.INVALID_NUMBER -> raise(invalidNum)
                  PageRejection.OUT_OF_RANGE -> raise(outOfRange)
                  null -> Unit
                }
              }
            }

            override suspend fun pickDate() = awaitSelectDate()

            override fun goToToplistPage(page: Int) {
              urlBuilder.page = page
            }

            override fun seekDate(date: String) = urlBuilder.setSeek(date)

            override fun jumpToLastToplistPage() {
              urlBuilder.page = TOPLIST_PAGES
            }

            override fun jumpToOldest() = urlBuilder.setIndex("1", false)
          },
        scope = scope,
      )
    }

    LaunchedEffect(urlBuilder) {
      listQuery.queryShown(urlBuilder.mode, urlBuilder.keyword, urlBuilder.category)
    }

    if (isTopList) {
      ProvideSideSheetContent { sheetState ->
        TopAppBar(
          title = { Text(text = stringResource(id = R.string.toplist)) },
          windowInsets = WindowInsets(),
          colors = topBarOnDrawerColor(),
        )
        toplists.forEach { (name, keyword) ->
          ListItem(
            modifier =
              Modifier.padding(horizontal = 4.dp).clip(CardDefaults.shape).clickable {
                listQuery.toplistPicked(keyword) { launch { sheetState.close() } }
              },
            headlineContent = {
              Text(text = name)
            },
            colors = listItemOnDrawerColor(urlBuilder.keyword == keyword),
          )
        }
      }
    } else {
      ProvideSideSheetContent { sheetState ->
        val quickSearchList = remember { mutableStateListOf<QuickSearch>() }
        val invalidImageQuickSearch = stringResource(R.string.image_search_not_quick_search)
        val nameEmpty = stringResource(R.string.name_is_empty)
        val dupName = stringResource(R.string.duplicate_name)
        val dialogState by rememberUpdatedState(contextOf<DialogState>())
        val currentQuickSearchName by rememberUpdatedState(quickSearchName)
        // Remembered, so the swipe's dismiss callback stays the same one, as the original's did;
        // a new one would restart its effect and ask again.
        val scope = contextOf<CoroutineScope>()
        val quickSearches = remember {
          QuickSearchesController(
            sheet =
              object : QuickSearchSheet<QuickSearch> {
                /** Where the list resumes, from the duplicate check. */
                var next = 0L
                var named: QuickSearchEditPlan? = null
                var added: QuickSearch? = null

                override suspend fun load() {
                  val list = EhDB.getAllQuickSearch()
                  quickSearchList.addAll(list)
                }

                override suspend fun showReadme() {
                  awaitConfirmationOrCancel(
                    title = R.string.quick_search,
                    showCancelButton = false,
                  ) {
                    Text(text = stringResource(id = R.string.add_quick_search_tip))
                  }
                }

                override suspend fun showImageSearchRefused() {
                  snackbar(invalidImageQuickSearch)
                }

                override fun findDuplicate(): String? {
                  // itemCount == 0 is treated as error, so no need to check here
                  val firstItem = data.itemSnapshotList.items[getFirstVisibleItemIndex()]
                  val saved = quickSearchList.toList()
                  val check =
                    checkQuickSearchCreation(
                      urlBuilder.quickSearchSnapshot(),
                      saved,
                      firstItem.gid,
                    )
                  next = checkNotNull(check.next)
                  return check.duplicate?.let { index -> saved[index].name }
                }

                override suspend fun showDuplicate(name: String) {
                  snackbar(string(R.string.duplicate_quick_search, name))
                }

                override suspend fun askName(
                  check: suspend (input: String, withProgress: Boolean) -> QuickSearchNameError?
                ) {
                  awaitInputTextWithCheckBox(
                    initial = currentQuickSearchName ?: urlBuilder.keyword.orEmpty(),
                    title = R.string.add_quick_search_dialog_title,
                    hint = R.string.quick_search,
                    checked = saveProgress,
                    checkBoxText = R.string.save_progress,
                  ) { input, checked ->
                    when (check(input, checked)) {
                      QuickSearchNameError.EMPTY -> raise(nameEmpty)
                      QuickSearchNameError.DUPLICATE -> raise(dupName)
                      null -> Unit
                    }
                  }
                }

                override fun name(input: String, withProgress: Boolean): QuickSearchNameError? {
                  val plan =
                    createQuickSearchName(
                      input,
                      withProgress,
                      next,
                      quickSearchList.map { it.name },
                    )
                  named = plan
                  return plan.error
                }

                override suspend fun insert() {
                  val plan = checkNotNull(named)
                  val quickSearch = urlBuilder.toQuickSearch(plan.createdName())
                  quickSearch.position = checkNotNull(plan.position)
                  // Insert to DB first to update the id
                  EhDB.insertQuickSearch(quickSearch)
                  added = quickSearch
                }

                override fun append() {
                  quickSearchList.add(checkNotNull(added))
                }

                override fun rememberSaveProgress(withProgress: Boolean) {
                  saveProgress = withProgress
                }

                override suspend fun confirmDelete(item: QuickSearch) =
                  dialogState
                    .runCatching {
                      awaitConfirmationOrCancel(confirmText = R.string.delete) {
                        Text(text = stringResource(R.string.delete_quick_search, item.name))
                      }
                    }
                    .isSuccess

                override suspend fun delete(item: QuickSearch) = EhDB.deleteQuickSearch(item)

                override fun renumber(index: Int) =
                  with(quickSearchList) {
                    val plan =
                      planListOrder(
                        ListOrderAction.DELETE,
                        size,
                        index,
                        positions = map { it.position },
                      )
                    plan.indices.forEachIndexed { offset, slot ->
                      get(slot).position = plan.positions[offset]
                    }
                  }

                override fun remove(index: Int) {
                  quickSearchList.removeAt(index)
                }

                override fun openList(item: QuickSearch) {
                  val builder = ListUrlBuilder(item).apply { language = languageFilter }
                  navigate(builder.asDst())
                }

                override fun replaceList(item: QuickSearch) {
                  urlBuilder = ListUrlBuilder(item).apply { language = languageFilter }
                }

                override fun refreshList() = data.refresh()

                override fun showFab() {
                  fabHidden = false
                }

                override fun closeSheet() {
                  launch { sheetState.close() }
                }

                override fun saveOrder(rows: List<QuickSearch>) {
                  launchIO { EhDB.updateQuickSearch(rows) }
                }
              },
            scope = scope,
          )
        }
        LaunchedEffect(Unit) { quickSearches.sheetShown() }
        TopAppBar(
          title = { Text(text = stringResource(id = R.string.quick_search)) },
          colors = topBarOnDrawerColor(),
          actions = {
            IconButton(
              onClick = { quickSearches.readmeTapped() },
              shapes = IconButtonDefaults.shapes(),
            ) {
              Icon(
                imageVector = Icons.AutoMirrored.Default.Help,
                contentDescription = stringResource(id = R.string.readme),
              )
            }
            IconButton(
              onClick = { quickSearches.addTapped(urlBuilder.mode) },
              shapes = IconButtonDefaults.shapes(),
              enabled = data.loadState.isIdle,
            ) {
              Icon(
                imageVector = Icons.Default.Add,
                contentDescription = stringResource(id = R.string.add),
              )
            }
          },
          windowInsets = WindowInsets(),
        )
        Box(modifier = Modifier.fillMaxSize()) {
          val quickSearchListState = rememberLazyListState()
          val hapticFeedback = rememberHapticFeedback()
          val reorderableLazyListState =
            rememberReorderableLazyListState(quickSearchListState) { from, to ->
              moveOrderedList(quickSearchList, from.index, to.index)
              hapticFeedback.performHapticFeedback(HapticFeedbackType.MOVE)
            }
          var fromIndex by remember { mutableIntStateOf(-1) }
          FastScrollLazyColumn(
            modifier = Modifier.fillMaxSize().padding(horizontal = 4.dp),
            state = quickSearchListState,
            contentPadding =
              WindowInsets.systemBars.only(WindowInsetsSides.Bottom).asPaddingValues(),
          ) {
            itemsIndexed(quickSearchList, key = { _, item -> item.id!! }) { itemIndex, item ->
              val index by rememberUpdatedState(itemIndex)
              ReorderableItem(
                reorderableLazyListState,
                item.id!!,
                animateItemModifier = Modifier.thenIf(animateItems) { animateItem() },
              ) { isDragging ->
                // Not using rememberSwipeToDismissBoxState to prevent LazyColumn from reusing it
                // SQLite may reuse ROWIDs from previously deleted rows so they'll have the same key
                val dismissState = remember {
                  SwipeToDismissBoxState(SwipeToDismissBoxValue.Settled, positionalThreshold)
                }
                SwipeToDismissBox(
                  state = dismissState,
                  backgroundContent = {},
                  enableDismissFromStartToEnd = false,
                  onDismiss = { quickSearches.deleteSwiped(item, { index }, dismissState::reset) },
                ) {
                  val elevation by
                    animateDpAsState(
                      if (isDragging) {
                        8.dp // md.sys.elevation.level4
                      } else {
                        1.dp // md.sys.elevation.level1
                      },
                      label = "elevation",
                    )
                  ListItem(
                    modifier =
                      Modifier.clip(CardDefaults.shape).clickable {
                        quickSearches.quickSearchTapped(item, urlBuilder.mode)
                      },
                    shadowElevation = elevation,
                    headlineContent = {
                      Text(text = item.name)
                    },
                    trailingContent = {
                      IconButton(
                        onClick = {},
                        shapes = IconButtonDefaults.shapes(),
                        modifier =
                          Modifier.draggableHandle(
                            onDragStarted = {
                              hapticFeedback.performHapticFeedback(HapticFeedbackType.START)
                              fromIndex = index
                            },
                            onDragStopped = {
                              hapticFeedback.performHapticFeedback(HapticFeedbackType.END)
                              val toUpdate =
                                finishOrderedList(quickSearchList, fromIndex, index) { row, position
                                  ->
                                  row.position = position
                                }
                              quickSearches.dragStopped(toUpdate)
                              fromIndex = -1
                            },
                          ),
                      ) {
                        Icon(imageVector = Icons.Default.Reorder, contentDescription = null)
                      }
                    },
                    colors = listItemOnDrawerColor(false),
                  )
                }
              }
            }
          }
          Await({ delay(200) }) {
            if (quickSearchList.isEmpty()) {
              Text(
                text = stringResource(id = R.string.quick_search_tip),
                modifier = Modifier.align(Alignment.Center),
              )
            }
          }
        }
      }
    }

    val openGalleryKeyword = stringResource(R.string.gallery_list_search_bar_open_gallery)
    abstract class UrlSuggestion : Suggestion() {
      override val keyword = openGalleryKeyword
      override val canOpenDirectly = true

      override fun onClick() = navigate(destination)

      abstract val destination: Direction
    }

    class GalleryDetailUrlSuggestion(gid: Long, token: String) : UrlSuggestion() {
      override val destination = gid asDstWith token
    }

    class GalleryPageUrlSuggestion(gid: Long, pToken: String, page: Int) : UrlSuggestion() {
      override val destination = ProgressScreenDestination(gid, pToken, page)
    }

    fun onApplySearch(query: String) = launchIO { listQuery.searchApplied(query, urlBuilder.mode) }

    SearchBarScreen(
      onApplySearch = ::onApplySearch,
      expanded = searchBarExpanded,
      onExpandedChange = {
        searchBarExpanded = it
        fabHidden = it
      },
      title = suitableTitle,
      searchFieldHint = searchBarHint,
      searchFieldState = searchFieldState,
      suggestionProvider = {
        GalleryDetailUrlParser.parse(it, false)?.run {
          listOf(GalleryDetailUrlSuggestion(gid, token))
        }
          ?: GalleryPageUrlParser.parse(it, false)
            ?.run {
              listOf(GalleryPageUrlSuggestion(gid, pToken, page))
            }
            .orEmpty()
      },
      localSearch = false,
      searchBarOffsetY = { searchBarOffsetY },
      trailingIcon = {
        val sheetState = LocalSideSheetState.current
        IconButton(
          onClick = { launch { sheetState.open() } },
          shapes = IconButtonDefaults.shapes(),
        ) {
          Icon(
            imageVector = Icons.Outlined.Bookmarks,
            contentDescription = stringResource(id = R.string.quick_search),
          )
        }
        AvatarIcon()
      },
      filter = {
        SearchFilter(
          category = category,
          onCategoryChange = { category = it },
          language = languageFilter,
          onLanguageChange = { languageFilter = it },
          advancedOption = advancedSearchOption,
          onAdvancedOptionChange = { advancedSearchOption = it },
        )
      },
    ) { contentPadding ->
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
        detailListState = listState,
        detailItemContent = { info ->
          GalleryInfoListItem(
            onClick = { navigate(info.asDst()) },
            onLongClick = { launch { doGalleryInfoAction(info) } },
            info = info,
            showPages = showPages,
            showProgress = showProgress,
            modifier = Modifier.height(height),
          )
        },
        thumbListState = gridState,
        thumbItemContent = { info ->
          GalleryInfoGridItem(
            onClick = { navigate(info.asDst()) },
            onLongClick = { launch { doGalleryInfoAction(info) } },
            info = info,
            showPages = showPages,
            showProgress = showProgress,
          )
        },
        searchBarOffsetY = { searchBarOffsetY },
        onRefresh = { listQuery.listPulled() },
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

    val fabs = remember(urlBuilder.mode) { planListFabs(urlBuilder.mode) }
    FabLayout(
      hidden = hideFab,
      expanded = fabExpanded,
      onExpandChanged = { fabExpanded = it },
      autoCancel = true,
    ) {
      fabs.forEach { fab ->
        when (fab) {
          ListFab.SHUFFLE -> onClick(Icons.Default.Shuffle) { listQuery.shuffleTapped() }
          ListFab.REFRESH -> onClick(Icons.Default.Refresh) { listQuery.refreshTapped() }
          ListFab.GO_TO -> onClick(EhIcons.Default.GoTo) { listQuery.goToTapped(urlBuilder.mode) }
          ListFab.LAST_PAGE ->
            onClick(Icons.AutoMirrored.Default.LastPage) {
              listQuery.lastPageTapped(urlBuilder.mode)
            }
        }
      }
    }
  }

val TOPLIST_PAGES
  get() = CatalogNumbers.toplistPages

/** How long the search bar takes to close; a search that opens another list waits for it. */
private const val SEARCH_BAR_CLOSE_MILLIS = 300L

@Composable
@Stable
context(_: Context)
private fun getSuitableTitleForUrlBuilder(
  urlBuilder: ListUrlBuilder,
  appName: Boolean = true,
): String? {
  val keyword = urlBuilder.keyword
  val category = urlBuilder.category
  val mode = urlBuilder.mode
  val title =
    remember(mode, keyword, category, urlBuilder.advanceSearch, appName) {
      planListTitle(mode, keyword, category, urlBuilder.advanceSearch, appName)
    }
  return when (title) {
    ListTitle.WHATS_HOT -> stringResource(R.string.whats_hot)
    ListTitle.ALL_TIME -> stringResource(R.string.toplist_alltime)
    ListTitle.PAST_YEAR -> stringResource(R.string.toplist_pastyear)
    ListTitle.PAST_MONTH -> stringResource(R.string.toplist_pastmonth)
    ListTitle.YESTERDAY -> stringResource(R.string.toplist_yesterday)
    ListTitle.TAG -> {
      val canTranslate =
        Settings.showTagTranslations.value &&
          EhTagDatabase.translatable &&
          EhTagDatabase.initialized
      wrapTagKeyword(checkNotNull(keyword), canTranslate)
    }
    ListTitle.UPLOADER -> "uploader:\"$keyword\""
    ListTitle.KEYWORD -> keyword
    ListTitle.APP_NAME -> stringResource(R.string.app_name)
    ListTitle.HOMEPAGE -> stringResource(R.string.homepage)
    ListTitle.SUBSCRIPTION -> stringResource(R.string.subscription)
    ListTitle.CATEGORY -> EhUtils.getCategory(category)
    ListTitle.NONE -> null
  }
}
