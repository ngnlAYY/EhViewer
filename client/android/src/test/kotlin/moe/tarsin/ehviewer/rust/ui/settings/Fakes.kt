package moe.tarsin.ehviewer.rust.ui.settings

import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.filter
import moe.tarsin.ehviewer.rust.ui.DefaultThemeSnapshot
import moe.tarsin.ehviewer.rust.ui.EntryView
import moe.tarsin.ehviewer.rust.ui.ShellSession
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.reader.ReaderView
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImages
import uniffi.ehviewer.CommentsScreenInterface
import uniffi.ehviewer.CommentsSnapshot
import uniffi.ehviewer.Destination
import uniffi.ehviewer.DetailSnapshot
import uniffi.ehviewer.DownloadsScreenInterface
import uniffi.ehviewer.DownloadsSnapshot
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.DrawerSnapshot
import uniffi.ehviewer.EntryAccountInterface
import uniffi.ehviewer.EntryActionsInterface
import uniffi.ehviewer.EntrySearchInterface
import uniffi.ehviewer.FavoritesScreenInterface
import uniffi.ehviewer.FavoritesSnapshot
import uniffi.ehviewer.FilterMode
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
import uniffi.ehviewer.Notifications
import uniffi.ehviewer.Phase
import uniffi.ehviewer.ProgressScreenInterface
import uniffi.ehviewer.ProgressSnapshot
import uniffi.ehviewer.ReaderInterface
import uniffi.ehviewer.RootSnapshot
import uniffi.ehviewer.RowId
import uniffi.ehviewer.SavedStack
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.SettingsPageInterface
import uniffi.ehviewer.SettingsSnapshot
import uniffi.ehviewer.ShellSnapshot
import uniffi.ehviewer.SignInScreenInterface
import uniffi.ehviewer.SignInSnapshot
import uniffi.ehviewer.SitePageScreenInterface
import uniffi.ehviewer.SitePageSnapshot
import uniffi.ehviewer.StackEntry
import uniffi.ehviewer.ThemeSnapshot
import uniffi.ehviewer.WebViewSignInScreenInterface
import uniffi.ehviewer.WebViewSignInSnapshot

/** A settings handle whose snapshot a test sets and whose inputs it records. */
internal class FakeSettingsPage(var current: SettingsSnapshot?) : SettingsPageInterface {
  val calls = mutableListOf<String>()

  override fun snapshot() = current

  override fun tap(id: RowId) {
    calls += "tap $id"
  }

  override fun openLink(url: String) {
    calls += "openLink $url"
  }

  override fun setSwitch(id: RowId, on: Boolean) {
    calls += "setSwitch $id $on"
  }

  override fun choose(id: RowId, value: Int) {
    calls += "choose $id $value"
  }

  override fun slide(id: RowId, value: Int) {
    calls += "slide $id $value"
  }

  override fun chooseLanguage(tag: String) {
    calls += "chooseLanguage $tag"
  }

  override fun confirmDialog() {
    calls += "confirmDialog"
  }

  override fun otherDialog() {
    calls += "otherDialog"
  }

  override fun dismissDialog() {
    calls += "dismissDialog"
  }

  override fun pickItem(index: Int) {
    calls += "pickItem $index"
  }

  override fun pickTime(hour: Int, minute: Int) {
    calls += "pickTime $hour $minute"
  }

  override fun copyCookies() {
    calls += "copyCookies"
  }

  override fun dismissNotice() {
    calls += "dismissNotice"
  }
}

/** A filter handle whose snapshot a test sets and whose inputs it records. */
internal class FakeFilterPage(var current: FilterSnapshot?) : FilterPageInterface {
  val calls = mutableListOf<String>()

  override fun snapshot() = current

  override fun addTapped() {
    calls += "addTapped"
  }

  override fun submitAdd(mode: FilterMode, text: String) {
    calls += "submitAdd $mode $text"
  }

  override fun dismissAdd() {
    calls += "dismissAdd"
  }

  override fun toggle(id: Long) {
    calls += "toggle $id"
  }

  override fun delete(id: Long) {
    calls += "delete $id"
  }

  override fun confirmDelete() {
    calls += "confirmDelete"
  }

  override fun cancelDelete() {
    calls += "cancelDelete"
  }

  override fun showHelp() {
    calls += "showHelp"
  }

  override fun dismissHelp() {
    calls += "dismissHelp"
  }

  override fun dismissNotice() {
    calls += "dismissNotice"
  }
}

/** A licenses handle that records the taps. */
internal class FakeLicensesPage(var current: LicensesSnapshot?) : LicensesPageInterface {
  val calls = mutableListOf<String>()

  override fun snapshot() = current

  override fun openLibrary(index: UInt) {
    calls += "openLibrary $index"
  }

  override fun dismissNotice() {
    calls += "dismissNotice"
  }
}

/** The entry id every test page has. */
internal const val ENTRY = 7uL

/** The stack entry of a test page, titled as Rust titles it. */
internal fun stackEntry(
  title: String,
  root: Boolean = false,
  destination: Destination = Destination.Settings,
) = StackEntry(ENTRY, destination, title, root)

/** A session over fake handles that records the shell's inputs. */
internal class FakeShell(destination: Destination = Destination.Settings) : ShellSession {
  override val instance = 1L

  var settings: FakeSettingsPage = FakeSettingsPage(null)
  var filter: FakeFilterPage = FakeFilterPage(null)
  var licenses: FakeLicensesPage = FakeLicensesPage(null)
  val changes = MutableSharedFlow<ULong>(extraBufferCapacity = 16)
  val settled = mutableListOf<Boolean>()
  val sideSheets = mutableListOf<Boolean>()
  var backs = 0
  var themeReloads = 0
  var kinds = mutableListOf<SettingsKind>()

  override val snapshot: MutableStateFlow<ShellSnapshot> =
    MutableStateFlow(
      ShellSnapshot(
        locale = "en-US",
        phase = Phase.Ready,
        stack = listOf(StackEntry(ENTRY, destination, "", root = false)),
        application =
          RootSnapshot(
            drawer = DrawerSnapshot(emptyList(), open = false, gestures = false),
            signInRequired = false,
            notifications = Notifications.GRANTED,
            urlPrompt = null,
            backEnabled = true,
            dialog = null,
            snackbar = null,
            snackbarPadding = 0f,
            toast = null,
            locked = false,
          ),
      )
    )

  override fun select(destination: DrawerDestination) = Unit

  override fun confirmDialog() = Unit

  override fun cancelDialog() = Unit

  override fun checkAppLinkBox(checked: Boolean) = Unit

  override fun tip(message: String, toast: Boolean) = Unit

  override fun snackbarFinished(serial: ULong, performed: Boolean) = Unit

  override fun snackbarMeasured(height: Float) = Unit

  override fun toastShown(id: ULong) = Unit

  override fun resumed() = Unit

  override fun paused() = Unit

  override fun lockFocused() = Unit

  override fun drawerSettled(open: Boolean) {
    settled += open
  }

  override fun sideSheetSettled(open: Boolean) {
    sideSheets += open
  }

  override fun back(): Boolean {
    backs++
    return true
  }

  override fun confirmUrlText(text: String) = Unit

  override fun dismissDialog() = Unit

  override fun signIn(entry: ULong): EntryView<SignInScreenInterface, SignInSnapshot> =
    error("no sign-in screen in this test")

  override fun webViewSignIn(
    entry: ULong
  ): EntryView<WebViewSignInScreenInterface, WebViewSignInSnapshot> =
    error("no WebView sign-in screen in this test")

  override fun sitePage(entry: ULong): EntryView<SitePageScreenInterface, SitePageSnapshot> =
    error("no site page in this test")

  override val thumbnails: ThumbnailLoader = ThumbnailLoader(FakeImages())

  override fun galleryList(entry: ULong): EntryView<GalleryListInterface, GalleryListSnapshot> =
    error("no gallery list in this test")

  override fun favorites(entry: ULong): EntryView<FavoritesScreenInterface, FavoritesSnapshot> =
    error("no favorites in this test")

  override fun listSearch(entry: ULong): EntryView<ListSearchInterface, ListSearchSnapshot> =
    error("no list search in this test")

  override fun history(entry: ULong): EntryView<HistoryScreenInterface, HistorySnapshot> =
    error("no history in this test")

  override fun imageSearch(
    entry: ULong
  ): EntryView<ImageSearchScreenInterface, ImageSearchSnapshot> =
    error("no image search in this test")

  override fun galleryDetail(
    entry: ULong
  ): EntryView<GalleryDetailScreenInterface, DetailSnapshot> =
    error("no gallery detail in this test")

  override fun comments(entry: ULong): EntryView<CommentsScreenInterface, CommentsSnapshot> =
    error("no comments in this test")

  override fun progress(entry: ULong): EntryView<ProgressScreenInterface, ProgressSnapshot> =
    error("no progress screen in this test")

  override fun reader(entry: ULong): EntryView<ReaderInterface, ReaderView> =
    error("no reader in this test")

  override fun downloads(entry: ULong): EntryView<DownloadsScreenInterface, DownloadsSnapshot> =
    error("no downloads in this test")

  override fun entryActions(entry: ULong): EntryActionsInterface =
    error("no action sheet in this test")

  override fun entrySearch(entry: ULong): EntrySearchInterface = error("no search bar in this test")

  override fun entryAccount(entry: ULong): EntryAccountInterface =
    error("no account button in this test")

  override fun saveStack(): SavedStack? = null

  override val theme: StateFlow<ThemeSnapshot> = MutableStateFlow(DefaultThemeSnapshot)

  override fun reloadTheme() {
    themeReloads++
  }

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
}
