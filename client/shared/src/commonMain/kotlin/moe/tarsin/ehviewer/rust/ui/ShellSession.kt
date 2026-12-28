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
import uniffi.ehviewer.EntryUpdateInterface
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
  /** The shell as Rust shows it now; it moves when the listener of the Rust side is told. */
  val snapshot: StateFlow<ShellSnapshot>

  /** Opens a drawer entry and closes the drawer. */
  fun select(destination: DrawerDestination)

  /** The drawer settled open or closed after the user's gesture or the program's animation. */
  fun drawerSettled(open: Boolean)

  /** A side sheet of the screen opened or closed; while one is open the drawer takes no swipe. */
  fun sideSheetSettled(open: Boolean)

  fun back()

  fun confirmUrlText(text: String)

  /** The URL prompt or the startup check's dialog was dismissed. */
  fun dismissDialog()

  /** The confirm button of the startup check's dialog was pressed. */
  fun confirmDialog()

  /** The cancel button of the startup check's dialog was pressed. */
  fun cancelDialog()

  fun checkAppLinkBox(checked: Boolean)

  /** A screen shows [message] as a tip, in a snackbar. */
  fun tip(message: String)

  /** The snackbar numbered [serial] ended; [performed] when its action button was pressed. */
  fun snackbarFinished(serial: ULong, performed: Boolean)

  /** The snackbar host measured its height, in dp. */
  fun snackbarMeasured(height: Float)

  fun toastShown(id: ULong)

  fun resumed()

  fun paused()

  /** The window gained focus while the application lock covers the application. */
  fun lockFocused()

  /** The back stack for the platform's saved state; null until the services run. */
  fun saveStack(): SavedStack?

  val theme: StateFlow<ThemeSnapshot>

  /** Reads the theme's settings again; [theme] moves when they differ. */
  fun reloadTheme()

  val thumbnails: ThumbnailLoader

  fun signIn(entry: ULong): EntryView<SignInScreenInterface, SignInSnapshot>

  fun webViewSignIn(entry: ULong): EntryView<WebViewSignInScreenInterface, WebViewSignInSnapshot>

  /** The site page (my tags or the user configuration) of the stack entry [entry]. */
  fun sitePage(entry: ULong): EntryView<SitePageScreenInterface, SitePageSnapshot>

  fun galleryDetail(entry: ULong): EntryView<GalleryDetailScreenInterface, DetailSnapshot>

  fun comments(entry: ULong): EntryView<CommentsScreenInterface, CommentsSnapshot>

  fun progress(entry: ULong): EntryView<ProgressScreenInterface, ProgressSnapshot>

  fun galleryList(entry: ULong): EntryView<GalleryListInterface, GalleryListSnapshot>

  /** The search of the gallery list of the stack entry [entry]. */
  fun listSearch(entry: ULong): EntryView<ListSearchInterface, ListSearchSnapshot>

  fun favorites(entry: ULong): EntryView<FavoritesScreenInterface, FavoritesSnapshot>

  fun history(entry: ULong): EntryView<HistoryScreenInterface, HistorySnapshot>

  fun downloads(entry: ULong): EntryView<DownloadsScreenInterface, DownloadsSnapshot>

  fun imageSearch(entry: ULong): EntryView<ImageSearchScreenInterface, ImageSearchSnapshot>

  fun settingsPage(
    entry: ULong,
    kind: SettingsKind,
  ): EntryView<SettingsPageInterface, SettingsSnapshot>

  fun filterPage(entry: ULong): EntryView<FilterPageInterface, FilterSnapshot>

  fun licensesPage(entry: ULong): EntryView<LicensesPageInterface, LicensesSnapshot>

  /** The reader (a gallery or an archive) of the stack entry [entry]. */
  fun reader(entry: ULong): EntryView<ReaderInterface, ReaderView>

  /** The action sheet of the stack entry [entry]. */
  fun entryActions(entry: ULong): EntryActionsInterface

  /** The update dialog of the stack entry [entry]. */
  fun entryUpdate(entry: ULong): EntryUpdateInterface

  /** The search bar of the stack entry [entry]. */
  fun entrySearch(entry: ULong): EntrySearchInterface

  /** The account button of the stack entry [entry]. */
  fun entryAccount(entry: ULong): EntryAccountInterface
}
