package moe.tarsin.ehviewer.rust.ui

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.login.SignInSession
import moe.tarsin.ehviewer.rust.ui.login.WebViewSignInSession
import moe.tarsin.ehviewer.rust.ui.reader.ReaderSession
import moe.tarsin.ehviewer.rust.ui.screen.comments.CommentsSession
import moe.tarsin.ehviewer.rust.ui.screen.detail.GalleryDetailSession
import moe.tarsin.ehviewer.rust.ui.screen.downloads.DownloadsSurface
import moe.tarsin.ehviewer.rust.ui.screen.favorites.FavoritesSurface
import moe.tarsin.ehviewer.rust.ui.screen.history.HistorySurface
import moe.tarsin.ehviewer.rust.ui.screen.list.GalleryListSurface
import moe.tarsin.ehviewer.rust.ui.screen.list.ListSearchSurface
import moe.tarsin.ehviewer.rust.ui.screen.progress.ProgressSession
import moe.tarsin.ehviewer.rust.ui.screen.search.ImageSearchSurface
import moe.tarsin.ehviewer.rust.ui.settings.SitePageSession
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.FilterPageInterface
import uniffi.ehviewer.LicensesPageInterface
import uniffi.ehviewer.SavedStack
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.SettingsPageInterface
import uniffi.ehviewer.ShellSnapshot
import uniffi.ehviewer.ThemeSnapshot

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

  /** The sign-in screen of the stack entry [entry]. */
  fun signIn(entry: ULong): SignInSession

  /** The WebView sign-in screen of the stack entry [entry]. */
  fun webViewSignIn(entry: ULong): WebViewSignInSession

  /** The site page (my tags or the user configuration) of the stack entry [entry]. */
  fun sitePage(entry: ULong): SitePageSession

  /** The gallery detail screen of the stack entry [entry]. */
  fun galleryDetail(entry: ULong): GalleryDetailSession

  /** The comments screen of the stack entry [entry]. */
  fun comments(entry: ULong): CommentsSession

  /** The progress screen of the stack entry [entry]. */
  fun progress(entry: ULong): ProgressSession

  /** The back stack for the platform's saved state; null until the services run. */
  fun saveStack(): SavedStack?

  /** The settings the theme takes, as Rust reads them. */
  val theme: StateFlow<ThemeSnapshot>

  /** Reads the theme's settings again; [theme] moves when they differ. */
  fun reloadTheme()

  /** The loader of the thumbnails the lists show. */
  val thumbnails: ThumbnailLoader

  /** The handle of the gallery list at entry [entry] of the stack. */
  fun galleryList(entry: ULong): GalleryListSurface

  /** The handle of the favorites screen at entry [entry] of the stack. */
  fun favorites(entry: ULong): FavoritesSurface

  /** Emits each time the view data of the entry [entry] changed; a screen reads its snapshot. */
  fun entryChanges(entry: ULong): Flow<ULong>

  /** The handle of the settings page [kind] of the entry [entry]. */
  fun settingsPage(entry: ULong, kind: SettingsKind): SettingsPageInterface

  /** The handle of the filter page of the entry [entry]. */
  fun filterPage(entry: ULong): FilterPageInterface

  /** The handle of the licenses page of the entry [entry]. */
  fun licensesPage(entry: ULong): LicensesPageInterface

  /** The handle of the search of the gallery list at entry [entry] of the stack. */
  fun listSearch(entry: ULong): ListSearchSurface

  /** The handle of the history at entry [entry] of the stack. */
  fun history(entry: ULong): HistorySurface

  /** The handle of the image search at entry [entry] of the stack. */
  fun imageSearch(entry: ULong): ImageSearchSurface

  /** The reader (a gallery or an archive) of the stack entry [entry]. */
  fun reader(entry: ULong): ReaderSession

  /** The handle of the downloads screen at entry [entry] of the stack. */
  fun downloads(entry: ULong): DownloadsSurface
}
