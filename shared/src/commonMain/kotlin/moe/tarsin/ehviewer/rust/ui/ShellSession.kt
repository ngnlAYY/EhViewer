package moe.tarsin.ehviewer.rust.ui

import kotlinx.coroutines.flow.StateFlow
import moe.tarsin.ehviewer.rust.ui.image.ImageSource
import moe.tarsin.ehviewer.rust.ui.login.SignInSession
import moe.tarsin.ehviewer.rust.ui.login.WebViewSignInSession
import moe.tarsin.ehviewer.rust.ui.screen.GalleryListSurface
import moe.tarsin.ehviewer.rust.ui.settings.SitePageSession
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.SavedStack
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

  /** Back was pressed or swiped; false when nothing in the application took it. */
  fun back(): Boolean

  /** The URL prompt was confirmed with the edited text. */
  fun confirmUrlText(text: String)

  /** The URL prompt was dismissed. */
  fun dismissDialog()

  /** The sign-in screen of the stack entry [entry]. */
  fun signIn(entry: ULong): SignInSession

  /** The WebView sign-in screen of the stack entry [entry]. */
  fun webViewSignIn(entry: ULong): WebViewSignInSession

  /** The site page (my tags or the user configuration) of the stack entry [entry]. */
  fun sitePage(entry: ULong): SitePageSession

  /** The back stack for the platform's saved state; null until the services run. */
  fun saveStack(): SavedStack?

  /** The settings the theme takes, as Rust reads them. */
  val theme: StateFlow<ThemeSnapshot>

  /** Reads the theme's settings again; [theme] moves when they differ. */
  fun reloadTheme()

  /** The loader of the thumbnails the lists show. */
  val images: ImageSource

  /** The handle of the gallery list at entry [entry] of the stack. */
  fun galleryList(entry: ULong): GalleryListSurface
}
