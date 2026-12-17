package moe.tarsin.ehviewer.rust.ui

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.emptyFlow
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.login.FakeSignInSession
import moe.tarsin.ehviewer.rust.ui.login.FakeWebViewSession
import moe.tarsin.ehviewer.rust.ui.login.SignInSession
import moe.tarsin.ehviewer.rust.ui.login.WebViewSignInSession
import moe.tarsin.ehviewer.rust.ui.reader.FakeReaderSession
import moe.tarsin.ehviewer.rust.ui.reader.ReaderSession
import moe.tarsin.ehviewer.rust.ui.screen.comments.CommentsSession
import moe.tarsin.ehviewer.rust.ui.screen.comments.FakeCommentsSession
import moe.tarsin.ehviewer.rust.ui.screen.detail.FakeGalleryDetailSession
import moe.tarsin.ehviewer.rust.ui.screen.detail.GalleryDetailSession
import moe.tarsin.ehviewer.rust.ui.screen.downloads.DownloadsSurface
import moe.tarsin.ehviewer.rust.ui.screen.downloads.FakeDownloadsSurface
import moe.tarsin.ehviewer.rust.ui.screen.favorites.FakeFavoritesSurface
import moe.tarsin.ehviewer.rust.ui.screen.favorites.FavoritesSurface
import moe.tarsin.ehviewer.rust.ui.screen.history.FakeHistorySurface
import moe.tarsin.ehviewer.rust.ui.screen.history.HistorySurface
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImageSearchSurface
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImages
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeSearchSurface
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeSurface
import moe.tarsin.ehviewer.rust.ui.screen.list.GalleryListSurface
import moe.tarsin.ehviewer.rust.ui.screen.list.ListSearchSurface
import moe.tarsin.ehviewer.rust.ui.screen.list.fakeList
import moe.tarsin.ehviewer.rust.ui.screen.progress.FakeProgressSession
import moe.tarsin.ehviewer.rust.ui.screen.progress.ProgressSession
import moe.tarsin.ehviewer.rust.ui.screen.search.ImageSearchSurface
import moe.tarsin.ehviewer.rust.ui.settings.FakeSitePageSession
import moe.tarsin.ehviewer.rust.ui.settings.SitePageSession
import uniffi.ehviewer.Destination
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.DrawerEntry
import uniffi.ehviewer.DrawerSnapshot
import uniffi.ehviewer.FilterPageInterface
import uniffi.ehviewer.LicensesPageInterface
import uniffi.ehviewer.Notifications
import uniffi.ehviewer.Phase
import uniffi.ehviewer.RootDialog
import uniffi.ehviewer.RootSnapshot
import uniffi.ehviewer.SavedEntry
import uniffi.ehviewer.SavedStack
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.SettingsPageInterface
import uniffi.ehviewer.ShellSnapshot
import uniffi.ehviewer.SnackbarSnapshot
import uniffi.ehviewer.StackEntry
import uniffi.ehviewer.ThemeSnapshot
import uniffi.ehviewer.ToastSnapshot
import uniffi.ehviewer.UrlPrompt

/** A session whose snapshot a test sets and whose inputs it records. */
internal class FakeSession(initial: ShellSnapshot) : ShellSession {
  override val snapshot: MutableStateFlow<ShellSnapshot> = MutableStateFlow(initial)
  val selected = mutableListOf<DrawerDestination>()
  val settled = mutableListOf<Boolean>()
  val sideSheets = mutableListOf<Boolean>()
  val confirmed = mutableListOf<String>()
  var dismissed = 0
  var backs = 0

  override fun select(destination: DrawerDestination) {
    selected += destination
  }

  override fun drawerSettled(open: Boolean) {
    settled += open
  }

  override fun sideSheetSettled(open: Boolean) {
    sideSheets += open
  }

  /** Pops like the navigator: the top entry leaves while another one is below it. */
  override fun back(): Boolean {
    backs++
    val current = snapshot.value
    if (current.stack.size < 2) return false
    snapshot.value = current.copy(stack = current.stack.dropLast(1))
    return true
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

  override fun tip(message: String, toast: Boolean) {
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

  override fun signIn(entry: ULong): SignInSession = signIns.getOrPut(entry) { FakeSignInSession() }

  override fun webViewSignIn(entry: ULong): WebViewSignInSession =
    webViews.getOrPut(entry) { FakeWebViewSession() }

  val sitePages = mutableMapOf<ULong, FakeSitePageSession>()

  override fun sitePage(entry: ULong): SitePageSession =
    sitePages.getOrPut(entry) { FakeSitePageSession() }

  val details = mutableMapOf<ULong, FakeGalleryDetailSession>()

  override fun galleryDetail(entry: ULong): GalleryDetailSession =
    details.getOrPut(entry) { FakeGalleryDetailSession() }

  val commentSessions = mutableMapOf<ULong, FakeCommentsSession>()

  override fun comments(entry: ULong): CommentsSession =
    commentSessions.getOrPut(entry) { FakeCommentsSession() }

  val progresses = mutableMapOf<ULong, FakeProgressSession>()

  override fun progress(entry: ULong): ProgressSession =
    progresses.getOrPut(entry) { FakeProgressSession() }

  val images = FakeImages()
  override val thumbnails = ThumbnailLoader(images)
  val surfaces = mutableMapOf<ULong, FakeSurface>()

  override fun galleryList(entry: ULong): GalleryListSurface =
    surfaces.getOrPut(entry) { FakeSurface(fakeList()) }

  val favoriteSurfaces = mutableMapOf<ULong, FakeFavoritesSurface>()

  override fun favorites(entry: ULong): FavoritesSurface =
    favoriteSurfaces.getOrPut(entry) { FakeFavoritesSurface() }

  override fun entryChanges(entry: ULong): Flow<ULong> = emptyFlow()

  override fun settingsPage(entry: ULong, kind: SettingsKind): SettingsPageInterface =
    error("no settings page in this test")

  override fun filterPage(entry: ULong): FilterPageInterface = error("no filter page in this test")

  override fun licensesPage(entry: ULong): LicensesPageInterface =
    error("no licenses page in this test")

  val searches = mutableMapOf<ULong, FakeSearchSurface>()

  override fun listSearch(entry: ULong): ListSearchSurface =
    searches.getOrPut(entry) { FakeSearchSurface() }

  val historySurfaces = mutableMapOf<ULong, FakeHistorySurface>()

  override fun history(entry: ULong): HistorySurface =
    historySurfaces.getOrPut(entry) { FakeHistorySurface() }

  val imageSearches = mutableMapOf<ULong, FakeImageSearchSurface>()

  override fun imageSearch(entry: ULong): ImageSearchSurface =
    imageSearches.getOrPut(entry) { FakeImageSearchSurface() }

  val readers = mutableMapOf<ULong, FakeReaderSession>()

  override fun reader(entry: ULong): ReaderSession = readers.getOrPut(entry) { FakeReaderSession() }

  val downloadSurfaces = mutableMapOf<ULong, FakeDownloadsSurface>()

  override fun downloads(entry: ULong): DownloadsSurface =
    downloadSurfaces.getOrPut(entry) { FakeDownloadsSurface() }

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
  back: Boolean = stack.size > 1,
  dialog: RootDialog? = null,
  snackbar: SnackbarSnapshot? = null,
  toast: ToastSnapshot? = null,
  locked: Boolean = false,
) =
  ShellSnapshot(
    revision = 0uL,
    locale = "zh-CN",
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
        signInRequired = false,
        notifications = Notifications.NOT_ASKED,
        urlPrompt = prompt,
        backEnabled = back,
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
