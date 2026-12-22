package moe.tarsin.ehviewer.rust.ui

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material3.DrawerState
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.ScaffoldDefaults
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.BlurEffect
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.dropWhile
import kotlinx.coroutines.launch
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.login.LocalApplicationLocked
import moe.tarsin.ehviewer.rust.ui.login.SignInScreen
import moe.tarsin.ehviewer.rust.ui.login.WebViewSignInScreen
import moe.tarsin.ehviewer.rust.ui.reader.ReaderScreen
import moe.tarsin.ehviewer.rust.ui.resources.Res
import moe.tarsin.ehviewer.rust.ui.resources.sadpanda_low_poly
import moe.tarsin.ehviewer.rust.ui.screen.comments.GalleryCommentsScreen
import moe.tarsin.ehviewer.rust.ui.screen.detail.GalleryDetailScreen
import moe.tarsin.ehviewer.rust.ui.screen.downloads.DownloadsScreen
import moe.tarsin.ehviewer.rust.ui.screen.favorites.FavoritesScreen
import moe.tarsin.ehviewer.rust.ui.screen.history.HistoryScreen
import moe.tarsin.ehviewer.rust.ui.screen.list.GalleryListScreen
import moe.tarsin.ehviewer.rust.ui.screen.progress.ProgressScreen
import moe.tarsin.ehviewer.rust.ui.screen.search.ImageSearchScreen
import moe.tarsin.ehviewer.rust.ui.settings.FilterScreen
import moe.tarsin.ehviewer.rust.ui.settings.LicensesScreen
import moe.tarsin.ehviewer.rust.ui.settings.SettingsScreen
import moe.tarsin.ehviewer.rust.ui.settings.SitePageScreen
import org.jetbrains.compose.resources.painterResource
import uniffi.ehviewer.Destination
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.Phase
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.ShellSnapshot
import uniffi.ehviewer.StackEntry
import uniffi.ehviewer.UrlPrompt

/** The test tag of the drawer's entry for [destination]. */
fun drawerEntryTag(destination: DrawerDestination): String = "drawer-entry-" + destination.name

/** The test tag of the drawer's header image. */
const val DRAWER_HEADER_TAG = "drawer-header"

/** The test tag of the top bar's title. */
const val TITLE_TAG = "shell-title"

/** The test tag of the services' failure message. */
const val FAILURE_TAG = "shell-failure"

/** The test tag of the top bar's menu button. */
const val MENU_TAG = "shell-menu"

/** The test tag of the top bar's back button. */
const val UP_TAG = "shell-up"

/** The test tag of the surface the application lock draws over the window. */
const val LOCK_TAG = "shell-lock"

/** The test tag of the URL prompt's text field. */
const val PROMPT_FIELD_TAG = "shell-prompt-field"

/** The test tag of the URL prompt's confirm button. */
const val PROMPT_CONFIRM_TAG = "shell-prompt-confirm"

/** How far the content scales while a back gesture is under way. */
private const val BACK_SCALE = 0.1f

/** The strongest blur of the content behind the open drawer, in dp. */
private const val MAX_BLUR = 10

/**
 * The navigation host: the modal drawer and the top entry of the back stack over the snapshot Rust
 * shows. The snapshot is Rust's; the host keeps only the drawer's animation and the back gesture's
 * progress, and animates the drawer to where the snapshot shows it unless the drawer rests there
 * already. Each destination shows its own screen; the host draws the top bar of the screens that
 * draw none.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EhNavHost(
  snapshot: ShellSnapshot,
  session: ShellSession,
  labels: DialogLabels,
  platform: RootPlatform,
) {
  val application = snapshot.application
  val ready = snapshot.phase is Phase.Ready
  val snackbars = remember { SnackbarHostState() }
  SnackbarEffect(application.snackbar, snackbars, session)
  ToastEffect(application.toast, platform, session)
  // Collected rather than composed: the frames stop with the activity, the pause must still arrive.
  LaunchedEffect(ready, platform, session) {
    if (ready) {
      platform.resumed
        .distinctUntilChanged()
        .dropWhile { !it }
        .collect { if (it) session.resumed() else session.paused() }
    }
  }
  val entries = rememberEntryStates(snapshot.stack)
  val fabPadding = animateDpAsState(application.snackbarPadding.dp, label = "SnackbarFabPadding")
  val drawer = application.drawer
  val drawerState = rememberDrawerState(if (drawer.open) DrawerValue.Open else DrawerValue.Closed)
  val scope = rememberCoroutineScope()
  val open by rememberUpdatedState(drawer.open)
  var sheetWidth by remember { mutableFloatStateOf(0f) }
  LaunchedEffect(drawer.open) {
    if (drawerState.restsAt(drawer.open, sheetWidth)) return@LaunchedEffect
    if (drawer.open) drawerState.open() else drawerState.close()
  }
  LaunchedEffect(drawerState) {
    snapshotFlow { drawerState.currentValue == DrawerValue.Open }
      .collect { settled -> if (settled != open) session.drawerSettled(settled) }
  }
  val backProgress = backProgress(application.backEnabled) { session.back() }
  val density = LocalDensity.current
  val windowWidth = with(density) { LocalWindowInfo.current.containerSize.width.toDp() }
  val tip = remember(session) { { message: String -> session.tip(message) } }
  val snackbarOffer =
    remember(snackbars) {
      suspend { message: String, action: String -> snackbars.offer(message, action) }
    }
  val sideSheetSettled = remember(session) { session::sideSheetSettled }
  val openDrawer =
    remember(scope, drawerState) {
      {
        scope.launch { drawerState.open() }
        Unit
      }
    }
  CompositionLocalProvider(
    LocalRootPlatform provides platform,
    LocalTip provides tip,
    LocalSnackbarOffer provides snackbarOffer,
    LocalSnackbarFabPadding provides fabPadding,
    LocalSideSheetSettled provides sideSheetSettled,
    LocalApplicationLocked provides application.locked,
  ) {
    Box(Modifier.fillMaxSize()) {
      ModalNavigationDrawer(
        drawerContent = {
          ModalDrawerSheet(
            drawerState = drawerState,
            modifier =
              Modifier.widthIn(max = (windowWidth - 56.dp).coerceAtLeast(0.dp)).onSizeChanged {
                sheetWidth = it.width.toFloat()
              },
            windowInsets = WindowInsets.systemBars.only(WindowInsetsSides.Start),
          ) {
            Column(
              Modifier.verticalScroll(rememberScrollState())
                .windowInsetsPadding(WindowInsets.systemBars.only(WindowInsetsSides.Bottom))
            ) {
              Image(
                painter = painterResource(Res.drawable.sadpanda_low_poly),
                contentDescription = null,
                modifier =
                  Modifier.fillMaxWidth().padding(bottom = 8.dp).testTag(DRAWER_HEADER_TAG),
                contentScale = ContentScale.FillWidth,
              )
              for (entry in drawer.entries) {
                NavigationDrawerItem(
                  label = { Text(entry.label) },
                  selected = entry.selected,
                  onClick = { session.select(entry.destination) },
                  modifier =
                    Modifier.padding(horizontal = 12.dp).testTag(drawerEntryTag(entry.destination)),
                  icon = { Icon(entry.destination.icon(), contentDescription = null) },
                )
              }
            }
          }
        },
        drawerState = drawerState,
        gesturesEnabled = drawer.gestures || drawer.open,
      ) {
        val content = Modifier.graphicsLayer {
          val back = backProgress.value
          scaleX = 1f - BACK_SCALE * back
          scaleY = 1f - BACK_SCALE * back
          val blurRadius =
            if (sheetWidth == 0f) 0f
            else (MAX_BLUR * drawerFraction(drawerState.offset(), sheetWidth)).toInt().dp.toPx()
          if (blurRadius > 0f) {
            renderEffect = BlurEffect(blurRadius, blurRadius, TileMode.Clamp)
            clip = true
          } else {
            renderEffect = null
            clip = false
          }
        }
        val top = snapshot.stack.lastOrNull()
        val ownsBar = snapshot.phase is Phase.Ready && top?.destination.ownsTopBar()
        val listScreen = top?.destination?.showsSearchBar() == true
        Scaffold(
          modifier = content,
          contentWindowInsets =
            if (ownsBar) WindowInsets() else ScaffoldDefaults.contentWindowInsets,
          snackbarHost = { RootSnackbarHost(snackbars, session, insets = ownsBar) },
          topBar = {
            if (!ownsBar && !listScreen)
              TopAppBar(
                title = {
                  Text(
                    top?.title.orEmpty(),
                    Modifier.testTag(TITLE_TAG),
                  )
                },
                navigationIcon = {
                  if (drawer.gestures) {
                    IconButton(
                      onClick = { scope.launch { drawerState.open() } },
                      modifier = Modifier.testTag(MENU_TAG),
                    ) {
                      Icon(Icons.Default.Menu, contentDescription = null)
                    }
                  } else if (snapshot.stack.size > 1) {
                    IconButton(onClick = { session.back() }, modifier = Modifier.testTag(UP_TAG)) {
                      Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null)
                    }
                  }
                },
              )
          },
        ) { padding ->
          Box(
            Modifier.fillMaxSize().then(if (listScreen) Modifier else Modifier.padding(padding)),
            contentAlignment = Alignment.TopCenter,
          ) {
            when (val phase = snapshot.phase) {
              is Phase.Starting -> LinearProgressIndicator(Modifier.fillMaxWidth().padding(16.dp))
              is Phase.Failed -> Text(phase.message, Modifier.padding(16.dp).testTag(FAILURE_TAG))
              is Phase.Ready ->
                top?.let { entry ->
                  CompositionLocalProvider(LocalThumbnailLoader provides session.thumbnails) {
                    entries.SaveableStateProvider(entryStateKey(entry)) {
                      EntryScreen(entry, session, labels, openDrawer)
                    }
                  }
                }
            }
          }
        }
      }
      if (application.locked) LockSurface(session)
    }
    application.urlPrompt?.let { UrlPromptDialog(it, labels, session) }
    application.dialog?.let { StartupDialog(it, session, labels) }
  }
}

/**
 * The opaque surface the application lock draws over the drawer and the screens while it covers the
 * application; it takes their touches, and each time the window gains focus it asks Rust for the
 * authentication.
 */
@Composable
private fun LockSurface(session: ShellSession) {
  val window = LocalWindowInfo.current
  LaunchedEffect(window) {
    snapshotFlow { window.isWindowFocused }
      .collect { focused -> if (focused) session.lockFocused() }
  }
  Surface(Modifier.fillMaxSize().zIndex(1f).testTag(LOCK_TAG)) {}
}

/**
 * Whether the screen of [this] draws its own top bar or fills the window with none: the screens
 * that sign in, the site's pages, the settings pages, the gallery detail, its comments, the
 * progress screen and the reader; the host draws the bar of the others.
 */
private fun Destination?.ownsTopBar(): Boolean =
  when (this) {
    Destination.SignIn,
    Destination.WebViewSignIn,
    Destination.MyTags,
    Destination.UserConfig,
    Destination.Settings,
    Destination.EhSettings,
    Destination.PrivacySettings,
    Destination.AdvancedSettings,
    Destination.DownloadSettings,
    Destination.AboutSettings,
    Destination.Filter,
    Destination.Licenses,
    is Destination.Progress,
    is Destination.GalleryDetail,
    is Destination.GalleryComments,
    is Destination.Reader,
    is Destination.ReaderArchive -> true
    else -> false
  }

/** The screen of the top entry. */
@Composable
private fun EntryScreen(
  entry: StackEntry,
  session: ShellSession,
  labels: DialogLabels,
  onMenu: () -> Unit,
) {
  key(entry.id) {
    val id = entry.id
    when (entry.destination) {
      Destination.SignIn -> SignInScreen(remember(session) { session.signIn(id) })
      Destination.WebViewSignIn ->
        WebViewSignInScreen(remember(session) { session.webViewSignIn(id) })
      Destination.Downloads ->
        DownloadsScreen(
          remember(session) { session.downloads(id) },
          remember(session) { session.entrySearch(id) },
          labels,
          onMenu,
        )
      Destination.ImageSearch -> ImageSearchScreen(remember(session) { session.imageSearch(id) })
      Destination.MyTags,
      Destination.UserConfig ->
        SitePageScreen(
          remember(session) { session.sitePage(id) },
          entry.title,
          onBack = { session.back() },
        )
      Destination.Settings -> SettingsScreen(entry, SettingsKind.HUB, session, labels)
      Destination.EhSettings -> SettingsScreen(entry, SettingsKind.EH, session, labels)
      Destination.PrivacySettings -> SettingsScreen(entry, SettingsKind.PRIVACY, session, labels)
      Destination.AdvancedSettings -> SettingsScreen(entry, SettingsKind.ADVANCED, session, labels)
      Destination.DownloadSettings -> SettingsScreen(entry, SettingsKind.DOWNLOAD, session, labels)
      Destination.AboutSettings -> SettingsScreen(entry, SettingsKind.ABOUT, session, labels)
      Destination.Filter -> FilterScreen(entry, session, labels)
      Destination.Licenses -> LicensesScreen(entry, session)
      Destination.History ->
        HistoryScreen(
          remember(session) { session.history(id) },
          remember(session) { session.entrySearch(id) },
          remember(session) { session.entryActions(id) },
          labels,
          onMenu,
        )
      Destination.Favourites ->
        FavoritesScreen(
          remember(session) { session.favorites(id) },
          remember(session) { session.entrySearch(id) },
          remember(session) { session.entryAccount(id) },
          remember(session) { session.entryActions(id) },
          labels,
          onMenu = onMenu,
        )
      is Destination.Progress -> ProgressScreen(remember(session) { session.progress(id) })
      is Destination.GalleryDetail ->
        GalleryDetailScreen(
          remember(session) { session.galleryDetail(id) },
          remember(session) { session.entryActions(id) },
          labels,
          onBack = { session.back() },
        )
      is Destination.GalleryComments ->
        GalleryCommentsScreen(
          remember(session) { session.comments(id) },
          title = entry.title,
          labels = labels,
          onBack = { session.back() },
        )
      is Destination.Reader,
      is Destination.ReaderArchive ->
        ReaderScreen(remember(session) { session.reader(id) }, labels, onBack = { session.back() })
      Destination.HomePage,
      Destination.Subscription,
      Destination.Whatshot,
      Destination.Toplist,
      is Destination.GalleryList ->
        GalleryListScreen(
          remember(session) { session.galleryList(id) },
          remember(session) { session.listSearch(id) },
          remember(session) { session.entrySearch(id) },
          remember(session) { session.entryAccount(id) },
          remember(session) { session.entryActions(id) },
          labels,
          onMenu = onMenu,
        )
    }
  }
}

/** Whether the screen of this destination draws its own search bar in place of a top bar. */
private fun Destination.showsSearchBar(): Boolean =
  showsGalleryList() ||
    this == Destination.Downloads ||
    this == Destination.Favourites ||
    this == Destination.History

/** Whether the screen of this destination is the gallery list. */
private fun Destination.showsGalleryList(): Boolean =
  when (this) {
    Destination.HomePage,
    Destination.Subscription,
    Destination.Whatshot,
    Destination.Toplist,
    is Destination.GalleryList -> true
    else -> false
  }

/**
 * Whether the drawer, [width] pixels wide, rests where [open] says, as it does once a swipe settled
 * it there. An animation to that end would start with the speed the swipe ended with and carry the
 * drawer past it.
 */
private fun DrawerState.restsAt(open: Boolean, width: Float): Boolean =
  !isAnimationRunning && offset() == if (open) 0f else -width

/** How much of the drawer shows, from 0 closed to 1 open. */
private fun drawerFraction(offset: Float?, width: Float): Float =
  if (offset == null) 0f else ((width + offset) / width).coerceIn(0f, 1f)

/** The link the site does not read, offered for editing. */
@Composable
private fun UrlPromptDialog(prompt: UrlPrompt, labels: DialogLabels, session: ShellSession) {
  var text by remember(prompt.text) { mutableStateOf(prompt.text) }
  EhAlertDialog(
    onDismissRequest = session::dismissDialog,
    onConfirm = { session.confirmUrlText(text) },
    confirmText = labels.confirm,
    dismissText = labels.dismiss,
    title = prompt.title,
    confirmModifier = Modifier.testTag(PROMPT_CONFIRM_TAG),
    expressive = false,
  ) {
    OutlinedTextField(
      value = text,
      onValueChange = { text = it },
      modifier = Modifier.fillMaxWidth().testTag(PROMPT_FIELD_TAG),
    )
  }
}
