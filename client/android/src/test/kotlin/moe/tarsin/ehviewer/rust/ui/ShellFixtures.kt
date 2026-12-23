package moe.tarsin.ehviewer.rust.ui

import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.filter
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.login.FakeSignInSession
import moe.tarsin.ehviewer.rust.ui.login.FakeWebViewSession
import moe.tarsin.ehviewer.rust.ui.reader.FakeReader
import moe.tarsin.ehviewer.rust.ui.reader.ReaderView
import moe.tarsin.ehviewer.rust.ui.screen.comments.FakeCommentsScreen
import moe.tarsin.ehviewer.rust.ui.screen.detail.FakeDetailScreen
import moe.tarsin.ehviewer.rust.ui.screen.downloads.FakeDownloadsSurface
import moe.tarsin.ehviewer.rust.ui.screen.favorites.FakeFavoritesSurface
import moe.tarsin.ehviewer.rust.ui.screen.history.FakeHistorySurface
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeEntryAccount
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeEntryActions
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeEntrySearch
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImageSearchSurface
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImages
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeSearchSurface
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeSurface
import moe.tarsin.ehviewer.rust.ui.screen.list.fakeList
import moe.tarsin.ehviewer.rust.ui.screen.progress.FakeProgressSession
import moe.tarsin.ehviewer.rust.ui.settings.FakeFilterPage
import moe.tarsin.ehviewer.rust.ui.settings.FakeLicensesPage
import moe.tarsin.ehviewer.rust.ui.settings.FakeSettingsPage
import moe.tarsin.ehviewer.rust.ui.settings.FakeSitePageSession
import uniffi.ehviewer.CommentsScreenInterface
import uniffi.ehviewer.CommentsSnapshot
import uniffi.ehviewer.DarkMode
import uniffi.ehviewer.Destination
import uniffi.ehviewer.DetailSnapshot
import uniffi.ehviewer.DownloadsScreenInterface
import uniffi.ehviewer.DownloadsSnapshot
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.DrawerEntry
import uniffi.ehviewer.DrawerSnapshot
import uniffi.ehviewer.EntryAccountInterface
import uniffi.ehviewer.EntryActionsInterface
import uniffi.ehviewer.EntrySearchInterface
import uniffi.ehviewer.FavoritesScreenInterface
import uniffi.ehviewer.FavoritesSnapshot
import uniffi.ehviewer.FilterPageInterface
import uniffi.ehviewer.FilterSnapshot
import uniffi.ehviewer.GalleryDetailScreenInterface
import uniffi.ehviewer.GalleryListInterface
import uniffi.ehviewer.GalleryListSnapshot
import uniffi.ehviewer.HistoryScreenInterface
import uniffi.ehviewer.HistorySnapshot
import uniffi.ehviewer.ImageSearchScreenInterface
import uniffi.ehviewer.ImageSearchSnapshot
import uniffi.ehviewer.LicensesPageInterface
import uniffi.ehviewer.LicensesSnapshot
import uniffi.ehviewer.ListSearchInterface
import uniffi.ehviewer.ListSearchSnapshot
import uniffi.ehviewer.Phase
import uniffi.ehviewer.ProgressScreenInterface
import uniffi.ehviewer.ProgressSnapshot
import uniffi.ehviewer.ReaderInterface
import uniffi.ehviewer.RootDialog
import uniffi.ehviewer.RootSnapshot
import uniffi.ehviewer.SavedEntry
import uniffi.ehviewer.SavedStack
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.SettingsPageInterface
import uniffi.ehviewer.SettingsSnapshot
import uniffi.ehviewer.ShellSnapshot
import uniffi.ehviewer.SignInScreenInterface
import uniffi.ehviewer.SignInSnapshot
import uniffi.ehviewer.SitePageScreenInterface
import uniffi.ehviewer.SitePageSnapshot
import uniffi.ehviewer.SnackbarSnapshot
import uniffi.ehviewer.StackEntry
import uniffi.ehviewer.ThemeSnapshot
import uniffi.ehviewer.ToastSnapshot
import uniffi.ehviewer.UrlPrompt
import uniffi.ehviewer.WebViewSignInScreenInterface
import uniffi.ehviewer.WebViewSignInSnapshot

/** A session whose snapshot a test sets and whose inputs it records. */
internal class FakeSession(initial: ShellSnapshot) : ShellSession {
  override val snapshot: MutableStateFlow<ShellSnapshot> = MutableStateFlow(initial)
  val selected = mutableListOf<DrawerDestination>()
  val settled = mutableListOf<Boolean>()
  val confirmed = mutableListOf<String>()
  var dismissed = 0
  var backs = 0

  override fun select(destination: DrawerDestination) {
    selected += destination
  }

  override fun drawerSettled(open: Boolean) {
    settled += open
  }

  override fun sideSheetSettled(open: Boolean) = Unit

  /** Pops like the navigator: the top entry leaves while another one is below it. */
  override fun back() {
    backs++
    val current = snapshot.value
    if (current.stack.size < 2) return
    snapshot.value = current.copy(stack = current.stack.dropLast(1))
  }

  override fun confirmUrlText(text: String) {
    confirmed += text
  }

  override fun dismissDialog() {
    dismissed++
  }

  val dialogAnswers = mutableListOf<String>()
  val tips = mutableListOf<String>()
  val finished = mutableListOf<Pair<ULong, Boolean>>()
  val measured = mutableListOf<Float>()
  val toasted = mutableListOf<ULong>()
  val boxes = mutableListOf<Boolean>()
  val lifecycle = mutableListOf<String>()

  override fun confirmDialog() {
    dialogAnswers += "confirm"
  }

  override fun cancelDialog() {
    dialogAnswers += "cancel"
  }

  override fun checkAppLinkBox(checked: Boolean) {
    boxes += checked
  }

  override fun tip(message: String) {
    tips += message
  }

  override fun snackbarFinished(serial: ULong, performed: Boolean) {
    finished += serial to performed
  }

  override fun snackbarMeasured(height: Float) {
    measured += height
  }

  override fun toastShown(id: ULong) {
    toasted += id
  }

  override fun resumed() {
    lifecycle += "resumed"
  }

  override fun paused() {
    lifecycle += "paused"
  }

  var lockFocuses = 0

  override fun lockFocused() {
    lockFocuses++
  }

  val signIns = mutableMapOf<ULong, FakeSignInSession>()
  val webViews = mutableMapOf<ULong, FakeWebViewSession>()

  override fun signIn(entry: ULong): EntryView<SignInScreenInterface, SignInSnapshot> =
    signIns.getOrPut(entry) { FakeSignInSession() }.view

  override fun webViewSignIn(
    entry: ULong
  ): EntryView<WebViewSignInScreenInterface, WebViewSignInSnapshot> =
    webViews.getOrPut(entry) { FakeWebViewSession() }.view

  val sitePages = mutableMapOf<ULong, FakeSitePageSession>()

  override fun sitePage(entry: ULong): EntryView<SitePageScreenInterface, SitePageSnapshot> =
    sitePages.getOrPut(entry) { FakeSitePageSession() }.view

  val details = mutableMapOf<ULong, FakeDetailScreen>()

  override fun galleryDetail(
    entry: ULong
  ): EntryView<GalleryDetailScreenInterface, DetailSnapshot> =
    details.getOrPut(entry) { FakeDetailScreen() }.view

  val commentScreens = mutableMapOf<ULong, FakeCommentsScreen>()

  override fun comments(entry: ULong): EntryView<CommentsScreenInterface, CommentsSnapshot> =
    commentScreens.getOrPut(entry) { FakeCommentsScreen() }.view

  val progresses = mutableMapOf<ULong, FakeProgressSession>()

  override fun progress(entry: ULong): EntryView<ProgressScreenInterface, ProgressSnapshot> =
    progresses.getOrPut(entry) { FakeProgressSession() }.view

  val images = FakeImages()
  override val thumbnails = ThumbnailLoader(images)
  val surfaces = mutableMapOf<ULong, FakeSurface>()

  override fun galleryList(entry: ULong): EntryView<GalleryListInterface, GalleryListSnapshot> =
    surfaces.getOrPut(entry) { FakeSurface(fakeList()) }.view

  val favoriteSurfaces = mutableMapOf<ULong, FakeFavoritesSurface>()

  override fun favorites(entry: ULong): EntryView<FavoritesScreenInterface, FavoritesSnapshot> =
    favoriteSurfaces.getOrPut(entry) { FakeFavoritesSurface() }.view

  var settings = FakeSettingsPage(null)
  var filter = FakeFilterPage(null)
  var licenses = FakeLicensesPage(null)
  val changes = MutableSharedFlow<ULong>(extraBufferCapacity = 16)
  val kinds = mutableListOf<SettingsKind>()

  override fun settingsPage(
    entry: ULong,
    kind: SettingsKind,
  ): EntryView<SettingsPageInterface, SettingsSnapshot> {
    kinds += kind
    return view(entry, settings, settings::snapshot)
  }

  override fun filterPage(entry: ULong): EntryView<FilterPageInterface, FilterSnapshot> =
    view(entry, filter, filter::snapshot)

  override fun licensesPage(entry: ULong): EntryView<LicensesPageInterface, LicensesSnapshot> =
    view(entry, licenses, licenses::snapshot)

  /** The view of a page of [entry]: it reads again when [changes] names the entry. */
  private fun <H, S : Any> view(entry: ULong, page: H, read: () -> S?): EntryView<H, S> =
    EntryView(page, read, changes.filter { it == entry }, read, EmptyCoroutineContext)

  val searches = mutableMapOf<ULong, FakeSearchSurface>()

  override fun listSearch(entry: ULong): EntryView<ListSearchInterface, ListSearchSnapshot> =
    searches.getOrPut(entry) { FakeSearchSurface() }.view

  val historySurfaces = mutableMapOf<ULong, FakeHistorySurface>()

  override fun history(entry: ULong): EntryView<HistoryScreenInterface, HistorySnapshot> =
    historySurfaces.getOrPut(entry) { FakeHistorySurface() }.view

  val imageSearches = mutableMapOf<ULong, FakeImageSearchSurface>()

  override fun imageSearch(
    entry: ULong
  ): EntryView<ImageSearchScreenInterface, ImageSearchSnapshot> =
    imageSearches.getOrPut(entry) { FakeImageSearchSurface() }.view

  val readers = mutableMapOf<ULong, FakeReader>()

  override fun reader(entry: ULong): EntryView<ReaderInterface, ReaderView> =
    readers.getOrPut(entry) { FakeReader() }.view

  val downloadSurfaces = mutableMapOf<ULong, FakeDownloadsSurface>()

  override fun downloads(entry: ULong): EntryView<DownloadsScreenInterface, DownloadsSnapshot> =
    downloadSurfaces.getOrPut(entry) { FakeDownloadsSurface() }.view

  override fun entryActions(entry: ULong): EntryActionsInterface =
    details[entry]?.actions
      ?: surfaces[entry]?.actions
      ?: favoriteSurfaces[entry]?.actions
      ?: historySurfaces[entry]?.actions
      ?: FakeEntryActions(entryCalls)

  override fun entrySearch(entry: ULong): EntrySearchInterface =
    searches[entry]?.bar
      ?: favoriteSurfaces[entry]?.bar
      ?: historySurfaces[entry]?.bar
      ?: downloadSurfaces[entry]?.bar
      ?: FakeEntrySearch(entryCalls)

  override fun entryAccount(entry: ULong): EntryAccountInterface =
    searches[entry]?.account ?: favoriteSurfaces[entry]?.account ?: FakeEntryAccount(entryCalls)

  /** What the entry handles of a screen without its own fake record. */
  val entryCalls = mutableListOf<String>()

  override fun saveStack(): SavedStack =
    SavedStack(1u, snapshot.value.stack.map { SavedEntry(it.destination, null) })

  override val theme: MutableStateFlow<ThemeSnapshot> = MutableStateFlow(DefaultThemeSnapshot)
  var reloads = 0

  override fun reloadTheme() {
    reloads++
  }
}

internal val labels =
  listOf(
    DrawerDestination.HOME_PAGE to "主页",
    DrawerDestination.SUBSCRIPTION to "订阅",
    DrawerDestination.WHATSHOT to "热门",
    DrawerDestination.TOPLIST to "排行榜",
    DrawerDestination.FAVOURITES to "收藏",
    DrawerDestination.HISTORY to "历史",
    DrawerDestination.DOWNLOADS to "下载",
    DrawerDestination.SETTINGS to "设置",
  )

internal fun snapshot(
  stack: List<Destination> = listOf(Destination.HomePage),
  selected: DrawerDestination = DrawerDestination.HOME_PAGE,
  open: Boolean = false,
  gestures: Boolean = true,
  phase: Phase = Phase.Ready,
  prompt: UrlPrompt? = null,
  dialog: RootDialog? = null,
  snackbar: SnackbarSnapshot? = null,
  toast: ToastSnapshot? = null,
  locked: Boolean = false,
) =
  ShellSnapshot(
    phase = phase,
    stack = stack.mapIndexed { index, d -> StackEntry(index.toULong(), d, titleOf(d), index == 0) },
    application =
      RootSnapshot(
        drawer =
          DrawerSnapshot(
            entries = labels.map { (d, label) -> DrawerEntry(d, label, d == selected) },
            open = open,
            gestures = gestures,
          ),
        urlPrompt = prompt,
        backEnabled = stack.size > 1,
        dialog = dialog,
        snackbar = snackbar,
        snackbarPadding = 0f,
        toast = toast,
        locked = locked,
      ),
  )

internal val dialogLabels = DialogLabels("OK", "Cancel")

/** A platform whose toasts and assistant page a test reads and whose resumed state it sets. */
internal class FakePlatform : RootPlatform {
  val toasts = mutableListOf<String>()
  var assistUrl: String? = null
  val darkModes = mutableListOf<DarkMode>()

  override fun applyDarkMode(mode: DarkMode) {
    darkModes += mode
  }

  override val resumed = MutableStateFlow(false)

  override fun showToast(text: String) {
    toasts += text
  }

  override fun provideAssistUrl(url: String?) {
    assistUrl = url
  }
}

/** The titles Rust gives the destinations the tests use, in zh-CN. */
private fun titleOf(destination: Destination): String =
  when (destination) {
    Destination.HomePage -> "主页"
    Destination.Settings -> "设置"
    Destination.History -> "历史"
    Destination.Favourites -> "收藏"
    Destination.Downloads -> "下载"
    Destination.MyTags -> "我的标签"
    Destination.UserConfig -> "EHentai 设置"
    Destination.ImageSearch -> "图片搜索"
    else -> ""
  }
