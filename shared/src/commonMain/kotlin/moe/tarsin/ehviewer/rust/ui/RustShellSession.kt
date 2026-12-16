package moe.tarsin.ehviewer.rust.ui

import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.CancellableContinuation
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onSubscription
import kotlinx.coroutines.suspendCancellableCoroutine
import moe.tarsin.ehviewer.rust.ui.image.ImageLoadException
import moe.tarsin.ehviewer.rust.ui.image.ImageSource
import moe.tarsin.ehviewer.rust.ui.login.SignInSession
import moe.tarsin.ehviewer.rust.ui.login.WebViewSignInSession
import moe.tarsin.ehviewer.rust.ui.screen.GalleryListSurface
import moe.tarsin.ehviewer.rust.ui.settings.SitePageSession
import uniffi.ehviewer.Appearance
import uniffi.ehviewer.AppearanceListener
import uniffi.ehviewer.DecodedImage
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.FilterPage
import uniffi.ehviewer.FilterPageInterface
import uniffi.ehviewer.GalleryAction
import uniffi.ehviewer.GalleryList
import uniffi.ehviewer.GalleryListSnapshot
import uniffi.ehviewer.ImageFailure
import uniffi.ehviewer.ImageListener
import uniffi.ehviewer.ImageLoader
import uniffi.ehviewer.LicensesPage
import uniffi.ehviewer.LicensesPageInterface
import uniffi.ehviewer.ListFab
import uniffi.ehviewer.PageArea
import uniffi.ehviewer.PlatformFacts
import uniffi.ehviewer.SavedStack
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.SettingsPage
import uniffi.ehviewer.SettingsPageInterface
import uniffi.ehviewer.Shell
import uniffi.ehviewer.ShellIntent
import uniffi.ehviewer.ShellListener
import uniffi.ehviewer.ShellSnapshot
import uniffi.ehviewer.ThemeSnapshot
import uniffi.ehviewer.ThumbnailKey

/**
 * The session over the Rust shell: it starts the services and the navigator, mirrors the snapshot
 * and the theme's settings on each change notice and passes the inputs on. [entryChanges] carries
 * the id of an entry whose view data changed, for the screens that follow a handle of their entry.
 */
class RustShellSession(locales: List<String>, facts: PlatformFacts, restored: SavedStack?) :
  ShellSession {
  private val lock = Any()
  private val entries = MutableSharedFlow<ULong>(extraBufferCapacity = 64)
  private val shell: Shell
  private val state: MutableStateFlow<ShellSnapshot>
  private val appearance: Appearance
  private val themeState: MutableStateFlow<ThemeSnapshot>

  init {
    val themeListener =
      object : AppearanceListener {
        override fun changed() {
          synchronized(lock) { themeState.value = appearance.snapshot() }
        }
      }
    val listener =
      object : ShellListener {
        override fun changed() {
          // The first notice may come while the constructor still holds the lock.
          synchronized(lock) { state.value = shell.snapshot() }
        }

        override fun entryChanged(entry: ULong) {
          entries.tryEmit(entry)
        }
      }
    synchronized(lock) {
      appearance = Appearance.open(themeListener)
      themeState = MutableStateFlow(appearance.snapshot())
      shell = Shell.start(locales, facts, restored, listener)
      state = MutableStateFlow(shell.snapshot())
    }
  }

  override val snapshot: StateFlow<ShellSnapshot>
    get() = state.asStateFlow()

  /** The ids of the entries whose view data changed. */
  val entryChanges: SharedFlow<ULong>
    get() = entries.asSharedFlow()

  override fun select(destination: DrawerDestination) = shell.select(destination)

  override fun drawerSettled(open: Boolean) = shell.drawerSettled(open)

  override fun back(): Boolean = shell.back()

  override fun confirmUrlText(text: String) = shell.confirmUrlText(text)

  override fun dismissDialog() = shell.dismissDialog()

  override fun signIn(entry: ULong): SignInSession =
    object : SignInSession {
      private val screen = shell.signIn(entry)

      override val snapshots = follow(entry, screen::snapshot)

      override fun read() = screen.snapshot()

      override fun setUsername(text: String) = screen.setUsername(text)

      override fun setPassword(text: String) = screen.setPassword(text)

      override fun submit() = screen.submit()

      override fun enterGuest() = screen.enterGuest()

      override fun togglePasswordVisibility() = screen.togglePasswordVisibility()

      override fun openRegistration() = screen.openRegistration()

      override fun openWebView() = screen.openWebView()

      override fun dismissFailure() = screen.dismissFailure()
    }

  override fun webViewSignIn(entry: ULong): WebViewSignInSession =
    object : WebViewSignInSession {
      private val screen = shell.webViewSignIn(entry)

      override val snapshots = follow(entry, screen::snapshot)

      override fun read() = screen.snapshot()

      override fun place(area: PageArea) = screen.place(area)
    }

  override fun sitePage(entry: ULong): SitePageSession =
    object : SitePageSession {
      private val screen = shell.sitePage(entry)

      override val snapshots = follow(entry, screen::snapshot)

      override fun read() = screen.snapshot()

      override fun place(area: PageArea) = screen.place(area)

      override fun apply() = screen.apply()

      override fun dismissNotice() = screen.dismissNotice()

      override fun back() {
        shell.back()
      }
    }

  /** The values [read] gives now and after each change notice of [entry]. */
  private fun <T> follow(entry: ULong, read: () -> T): Flow<T> =
    entries.onSubscription { emit(entry) }.filter { it == entry }.map { read() }

  override fun saveStack(): SavedStack? = shell.saveStack()

  override val theme: StateFlow<ThemeSnapshot>
    get() = themeState.asStateFlow()

  override fun reloadTheme() = appearance.reload()

  override val images: ImageSource by lazy { RustImageSource(shell.images()) }

  override fun galleryList(entry: ULong): GalleryListSurface =
    RustGalleryListSurface(GalleryList.open(shell, entry), entry, entries)

  override fun entryChanges(entry: ULong): Flow<ULong> =
    entries.onSubscription { emit(entry) }.filter { it == entry }

  override fun settingsPage(entry: ULong, kind: SettingsKind): SettingsPageInterface =
    SettingsPage.open(shell, entry, kind)

  override fun filterPage(entry: ULong): FilterPageInterface = FilterPage.open(shell, entry)

  override fun licensesPage(entry: ULong): LicensesPageInterface = LicensesPage.open(shell, entry)

  /** Replaces the device's language tags, most preferred first. */
  fun setLocales(locales: List<String>) = shell.setLocales(locales)

  /** Takes the intents the activities delivered to the platform's queue. */
  fun receiveIntents() = shell.receiveIntents()

  /** An intent the activity received. */
  fun openIntent(intent: ShellIntent) = shell.openIntent(intent)

  /** Asks for the permission to post notifications where the platform asks for it. */
  fun askNotifications() = shell.askNotifications()
}

/** The thumbnails Rust loads, one request per call that Rust answers with decoded pixels. */
private class RustImageSource(private val loader: ImageLoader) : ImageSource {
  override suspend fun load(key: ThumbnailKey): DecodedImage =
    suspendCancellableCoroutine { continuation: CancellableContinuation<DecodedImage> ->
      val ticket =
        loader.request(
          key,
          object : ImageListener {
            override fun loaded(image: DecodedImage) = continuation.resume(image)

            override fun failed(failure: ImageFailure) =
              continuation.resumeWithException(
                ImageLoadException(
                  when (failure) {
                    ImageFailure.Unavailable -> "unavailable"
                    is ImageFailure.Failed -> failure.message
                  }
                )
              )
          },
        )
      continuation.invokeOnCancellation { ticket.cancel() }
    }

  override fun prefetch(keys: List<ThumbnailKey>) = loader.prefetch(keys)

  override val memoryBudget: Long
    get() = loader.memoryBudget().toLong()

  override fun trimMemory(level: Int) = loader.trimMemory(level.toUInt())
}

/** The gallery list of one entry: Rust's handle, read again on each notice of the entry. */
private class RustGalleryListSurface(
  private val handle: GalleryList,
  private val entry: ULong,
  changes: SharedFlow<ULong>,
) : GalleryListSurface {
  override val snapshot: Flow<GalleryListSnapshot?> =
    changes.onSubscription { emit(entry) }.filter { it == entry }.map { handle.snapshot() }

  override fun prefetch(index: Int): List<ThumbnailKey> = handle.prefetch(index.toUInt())

  override fun itemShown(index: Int) = handle.itemShown(index.toUInt())

  override fun retry() = handle.retry()

  override fun pull() = handle.pull()

  override fun openItem(index: Int) = handle.openItem(index.toUInt())

  override fun longPress(index: Int) = handle.longPress(index.toUInt())

  override fun pickToplist(keyword: String) = handle.pickToplist(keyword)

  override fun fab(fab: ListFab) = handle.fab(fab)

  override fun setFabsHidden(hidden: Boolean) = handle.setFabsHidden(hidden)

  override fun setFabsExpanded(expanded: Boolean) = handle.setFabsExpanded(expanded)

  override fun submitPage(input: String) = handle.submitPage(input)

  override fun pickDate(date: String) = handle.pickDate(date)

  override fun cancelDialog() = handle.cancelDialog()

  override fun setGrid(grid: Boolean) = handle.setGrid(grid)

  override fun pickAction(action: GalleryAction) = handle.pickAction(action)

  override fun pickDownloadLabel(row: Int, remember: Boolean) =
    handle.pickDownloadLabel(row.toUInt(), remember)

  override fun pickFavoriteSlot(row: Int, note: String) =
    handle.pickFavoriteSlot(row.toUInt(), note)

  override fun confirmRemove(files: Boolean) = handle.confirmRemove(files)

  override fun pickMoveLabel(row: Int) = handle.pickMoveLabel(row.toUInt())

  override fun dismissSheet() = handle.dismissSheet()

  override fun dismissNotice() = handle.dismissNotice()
}
