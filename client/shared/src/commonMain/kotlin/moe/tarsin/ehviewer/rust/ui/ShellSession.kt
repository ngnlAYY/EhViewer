package moe.tarsin.ehviewer.rust.ui

import kotlinx.coroutines.flow.StateFlow
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.reader.ReaderView
import uniffi.ehviewer.CommentsScreenInterface
import uniffi.ehviewer.CommentsSnapshot
import uniffi.ehviewer.DetailSnapshot
import uniffi.ehviewer.DownloadsScreenInterface
import uniffi.ehviewer.DownloadsSnapshot
import uniffi.ehviewer.DrawerDestination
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
import uniffi.ehviewer.ProgressScreenInterface
import uniffi.ehviewer.ProgressSnapshot
import uniffi.ehviewer.ReaderInterface
import uniffi.ehviewer.SavedStack
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.SettingsPageInterface
import uniffi.ehviewer.SettingsSnapshot
import uniffi.ehviewer.ShellSnapshot
import uniffi.ehviewer.SignInScreenInterface
import uniffi.ehviewer.SignInSnapshot
import uniffi.ehviewer.SitePageScreenInterface
import uniffi.ehviewer.SitePageSnapshot
import uniffi.ehviewer.ThemeSnapshot
import uniffi.ehviewer.WebViewSignInScreenInterface
import uniffi.ehviewer.WebViewSignInSnapshot

/**
 * What the UI reads of the application root and the inputs it sends. The snapshot is Rust's; every
 * input is a call into the navigator.
 */
interface ShellSession {
  /**
   * A number of this session that no session of an earlier process shares. The ids of the stack's
   * entries are unique within it only.
   */
  val instance: Long

  /** The shell as Rust shows it now; it moves when the listener of the Rust side is told. */
  val snapshot: StateFlow<ShellSnapshot>

  /** Opens a drawer entry and closes the drawer. */
  fun select(destination: DrawerDestination)

  /** The drawer settled open or closed after the user's gesture or the program's animation. */
  fun drawerSettled(open: Boolean)

  /** A side sheet of the screen opened or closed; while one is open the drawer takes no swipe. */
  fun sideSheetSettled(open: Boolean)

  /** Back was pressed or swiped; false when nothing in the application took it. */
  fun back(): Boolean

  /** The URL prompt was confirmed with the edited text. */
  fun confirmUrlText(text: String)

  /** The URL prompt was dismissed. */
  fun dismissDialog()

  /** The confirm button of the startup check's dialog was pressed. */
  fun confirmDialog()

  /** The cancel button of the startup check's dialog was pressed. */
  fun cancelDialog()

  /** The box of the app-link dialog was set. */
  fun checkAppLinkBox(checked: Boolean)

  /** A screen shows [message] as a tip: a snackbar, or a toast when [toast]. */
  fun tip(message: String, toast: Boolean = false)

  /** The snackbar numbered [serial] ended; [performed] when its action button was pressed. */
  fun snackbarFinished(serial: ULong, performed: Boolean)

  /** The snackbar host measured its height, in dp. */
  fun snackbarMeasured(height: Float)

  /** The toast numbered [id] was shown. */
  fun toastShown(id: ULong)

  /** The activity resumed. */
  fun resumed()

  /** The activity paused. */
  fun paused()

  /** The window gained focus while the application lock covers the application. */
  fun lockFocused()

  /** The back stack for the platform's saved state; null until the services run. */
  fun saveStack(): SavedStack?

  /** The settings the theme takes, as Rust reads them. */
  val theme: StateFlow<ThemeSnapshot>

  /** Reads the theme's settings again; [theme] moves when they differ. */
  fun reloadTheme()

  /** The loader of the thumbnails the lists show. */
  val thumbnails: ThumbnailLoader

  /** The sign-in screen of the stack entry [entry]. */
  fun signIn(entry: ULong): EntryView<SignInScreenInterface, SignInSnapshot>

  /** The WebView sign-in screen of the stack entry [entry]. */
  fun webViewSignIn(entry: ULong): EntryView<WebViewSignInScreenInterface, WebViewSignInSnapshot>

  /** The site page (my tags or the user configuration) of the stack entry [entry]. */
  fun sitePage(entry: ULong): EntryView<SitePageScreenInterface, SitePageSnapshot>

  /** The gallery detail screen of the stack entry [entry]. */
  fun galleryDetail(entry: ULong): EntryView<GalleryDetailScreenInterface, DetailSnapshot>

  /** The comments screen of the stack entry [entry]. */
  fun comments(entry: ULong): EntryView<CommentsScreenInterface, CommentsSnapshot>

  /** The progress screen of the stack entry [entry]. */
  fun progress(entry: ULong): EntryView<ProgressScreenInterface, ProgressSnapshot>

  /** The gallery list of the stack entry [entry]. */
  fun galleryList(entry: ULong): EntryView<GalleryListInterface, GalleryListSnapshot>

  /** The search of the gallery list of the stack entry [entry]. */
  fun listSearch(entry: ULong): EntryView<ListSearchInterface, ListSearchSnapshot>

  /** The favorites of the stack entry [entry]. */
  fun favorites(entry: ULong): EntryView<FavoritesScreenInterface, FavoritesSnapshot>

  /** The history of the stack entry [entry]. */
  fun history(entry: ULong): EntryView<HistoryScreenInterface, HistorySnapshot>

  /** The downloads screen of the stack entry [entry]. */
  fun downloads(entry: ULong): EntryView<DownloadsScreenInterface, DownloadsSnapshot>

  /** The image search of the stack entry [entry]. */
  fun imageSearch(entry: ULong): EntryView<ImageSearchScreenInterface, ImageSearchSnapshot>

  /** The settings page [kind] of the stack entry [entry]. */
  fun settingsPage(
    entry: ULong,
    kind: SettingsKind,
  ): EntryView<SettingsPageInterface, SettingsSnapshot>

  /** The filter page of the stack entry [entry]. */
  fun filterPage(entry: ULong): EntryView<FilterPageInterface, FilterSnapshot>

  /** The licenses page of the stack entry [entry]. */
  fun licensesPage(entry: ULong): EntryView<LicensesPageInterface, LicensesSnapshot>

  /** The reader (a gallery or an archive) of the stack entry [entry]. */
  fun reader(entry: ULong): EntryView<ReaderInterface, ReaderView>

  /** The action sheet of the stack entry [entry]. */
  fun entryActions(entry: ULong): EntryActionsInterface

  /** The search bar of the stack entry [entry]. */
  fun entrySearch(entry: ULong): EntrySearchInterface

  /** The account button of the stack entry [entry]. */
  fun entryAccount(entry: ULong): EntryAccountInterface
}
