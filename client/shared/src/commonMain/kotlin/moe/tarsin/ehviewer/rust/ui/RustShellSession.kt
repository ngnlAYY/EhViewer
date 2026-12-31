package moe.tarsin.ehviewer.rust.ui

import kotlinx.atomicfu.locks.reentrantLock
import kotlinx.atomicfu.locks.withLock
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import moe.tarsin.ehviewer.rust.ui.image.RustImageSource
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.reader.UploadedPages
import moe.tarsin.ehviewer.rust.ui.reader.readerView
import uniffi.ehviewer.Appearance
import uniffi.ehviewer.AppearanceListener
import uniffi.ehviewer.CommentCard
import uniffi.ehviewer.CommentsScreen
import uniffi.ehviewer.DetailBody
import uniffi.ehviewer.DetailState
import uniffi.ehviewer.DownloadsCard
import uniffi.ehviewer.DownloadsScreen
import uniffi.ehviewer.DownloadsSheet
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.EntryAccount
import uniffi.ehviewer.EntryActions
import uniffi.ehviewer.EntrySearch
import uniffi.ehviewer.EntryUpdate
import uniffi.ehviewer.FavoritesItem
import uniffi.ehviewer.FavoritesScreen
import uniffi.ehviewer.FilterPage
import uniffi.ehviewer.GalleryDetailScreen
import uniffi.ehviewer.GalleryItem
import uniffi.ehviewer.GalleryList
import uniffi.ehviewer.HistoryScreen
import uniffi.ehviewer.ImageSearchScreen
import uniffi.ehviewer.LicensesPage
import uniffi.ehviewer.ListSearch
import uniffi.ehviewer.PlatformFacts
import uniffi.ehviewer.PreviewCell
import uniffi.ehviewer.ProgressScreen
import uniffi.ehviewer.Reader
import uniffi.ehviewer.SavedStack
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.SettingsPage
import uniffi.ehviewer.Shell
import uniffi.ehviewer.ShellListener
import uniffi.ehviewer.ShellSnapshot
import uniffi.ehviewer.SignInScreen
import uniffi.ehviewer.SitePageScreen
import uniffi.ehviewer.ThemeSnapshot
import uniffi.ehviewer.WebViewSignInScreen

/**
 * The session over the Rust shell: it starts the services and the navigator, mirrors the snapshot
 * and the theme's settings on each change notice, passes the inputs on and opens the screens of the
 * stack's entries.
 */
class RustShellSession(locales: List<String>, facts: PlatformFacts, restored: SavedStack?) :
  ShellSession {
  private val lock = reentrantLock()

  /** The count of the change notices of each entry a screen was opened for. */
  private val notices = HashMap<ULong, MutableStateFlow<Long>>()
  private val kept = KeptViews()
  private val shell: Shell
  private val state: MutableStateFlow<ShellSnapshot>
  private val appearance: Appearance
  private val themeState: MutableStateFlow<ThemeSnapshot>
  private val uploads = UploadedPages()
  private val thumbnailDelegate = lazy { ThumbnailLoader(RustImageSource(shell.images())) }

  init {
    val themeListener =
      object : AppearanceListener {
        override fun changed() {
          lock.withLock { themeState.value = appearance.snapshot() }
        }
      }
    val listener =
      object : ShellListener {
        override fun changed() {
          // The first notice may come while the constructor still holds the lock.
          lock.withLock {
            val snapshot = shell.snapshot()
            state.value = snapshot
            val entries = snapshot.stack.mapTo(HashSet()) { it.id }
            notices.keys.retainAll(entries)
            kept.retain(entries)
          }
        }

        override fun entryChanged(entry: ULong) {
          lock.withLock { notices[entry]?.let { it.value += 1L } }
        }
      }
    lock.lock()
    try {
      appearance = Appearance.open(themeListener)
      themeState = MutableStateFlow(appearance.snapshot())
      shell = Shell.start(locales, facts, restored, listener, uploads)
      state = MutableStateFlow(shell.snapshot())
    } finally {
      lock.unlock()
    }
  }

  override val snapshot: StateFlow<ShellSnapshot>
    get() = state.asStateFlow()

  override fun select(destination: DrawerDestination) = shell.select(destination)

  override fun drawerSettled(open: Boolean) = shell.drawerSettled(open)

  override fun sideSheetSettled(open: Boolean) = shell.sideSheetSettled(open)

  override fun back() {
    shell.back()
  }

  override fun confirmUrlText(text: String) = shell.confirmUrlText(text)

  override fun dismissDialog() = shell.dismissDialog()

  override fun confirmDialog() = shell.confirmDialog()

  override fun cancelDialog() = shell.cancelDialog()

  override fun checkAppLinkBox(checked: Boolean) = shell.checkAppLinkBox(checked)

  override fun tip(message: String) = shell.tip(message)

  override fun snackbarFinished(serial: ULong, performed: Boolean) =
    shell.snackbarFinished(serial, performed)

  override fun snackbarMeasured(height: Float) = shell.snackbarMeasured(height)

  override fun toastShown(id: ULong) = shell.toastShown(id)

  /** A new activity attached: its window gets what the application set on the one before. */
  fun attached() = shell.attached()

  override fun resumed() = shell.resumed()

  override fun paused() = shell.paused()

  override fun lockFocused() = shell.lockFocused()

  override fun saveStack(): SavedStack? = shell.saveStack()

  override val theme: StateFlow<ThemeSnapshot>
    get() = themeState.asStateFlow()

  override fun reloadTheme() = appearance.reload()

  override val thumbnails: ThumbnailLoader
    get() = thumbnailDelegate.value

  fun trimMemory(level: Int) {
    if (thumbnailDelegate.isInitialized()) thumbnails.trimMemory(level)
  }

  private fun notices(entry: ULong): StateFlow<Long> = lock.withLock {
    notices.getOrPut(entry) { MutableStateFlow(0L) }
  }

  private fun <H, S : Any> view(entry: ULong, handle: H, read: () -> S?): EntryView<H, S> =
    EntryView(handle, read, notices(entry), read)

  override fun signIn(entry: ULong) =
    SignInScreen.open(shell, entry).let { view(entry, it, it::snapshot) }

  override fun webViewSignIn(entry: ULong) =
    WebViewSignInScreen.open(shell, entry).let { view(entry, it, it::snapshot) }

  override fun sitePage(entry: ULong) =
    SitePageScreen.open(shell, entry).let { view(entry, it, it::snapshot) }

  override fun progress(entry: ULong) =
    ProgressScreen.open(shell, entry).let { view(entry, it, it::snapshot) }

  override fun listSearch(entry: ULong) =
    ListSearch.open(shell, entry).let { view(entry, it, it::snapshot) }

  override fun imageSearch(entry: ULong) =
    ImageSearchScreen.open(shell, entry).let { view(entry, it, it::snapshot) }

  override fun settingsPage(entry: ULong, kind: SettingsKind) =
    SettingsPage.open(shell, entry, kind).let { view(entry, it, it::snapshot) }

  override fun filterPage(entry: ULong) =
    FilterPage.open(shell, entry).let { view(entry, it, it::snapshot) }

  override fun licensesPage(entry: ULong) =
    LicensesPage.open(shell, entry).let { view(entry, it, it::snapshot) }

  override fun galleryList(entry: ULong) =
    kept.of(entry) {
      val handle = GalleryList.open(shell, entry)
      val read =
        rowReads(handle::snapshot) { shown, rows: RowStore<GalleryItem> ->
          shown.copy(items = rows.merge(shown.patch, shown.items))
        }
      view(entry, handle, read)
    }

  override fun favorites(entry: ULong) =
    kept.of(entry) {
      val handle = FavoritesScreen.open(shell, entry)
      val read =
        rowReads(handle::snapshot) { shown, rows: RowStore<FavoritesItem> ->
          shown.copy(items = rows.merge(shown.patch, shown.items))
        }
      view(entry, handle, read)
    }

  override fun history(entry: ULong) =
    kept.of(entry) {
      val handle = HistoryScreen.open(shell, entry)
      val read =
        rowReads(handle::snapshot) { shown, rows: RowStore<GalleryItem> ->
          shown.copy(items = rows.merge(shown.patch, shown.items))
        }
      view(entry, handle, read)
    }

  override fun downloads(entry: ULong) =
    kept.of(entry) {
      val handle = DownloadsScreen.open(shell, entry)
      // Sent only when it changed since the held revision.
      var sheet: DownloadsSheet? = null
      val read =
        rowReads(handle::snapshot) { shown, rows: RowStore<DownloadsCard> ->
          sheet = shown.sheet ?: sheet
          shown.copy(cards = rows.merge(shown.patch, shown.cards), sheet = sheet)
        }
      view(entry, handle, read)
    }

  override fun comments(entry: ULong) =
    CommentsScreen.open(shell, entry).let { handle ->
      val rows = RowStore<CommentCard>()
      view(entry, handle) {
        handle.snapshot(rows.revision)?.let {
          it.copy(comments = rows.merge(it.patch, it.comments))
        }
      }
    }

  override fun galleryDetail(entry: ULong) =
    GalleryDetailScreen.open(shell, entry).let { handle ->
      val previews = RowStore<PreviewCell>()
      view(entry, handle) {
        handle.snapshot(previews.revision)?.let { snapshot ->
          val body = snapshot.body as? DetailBody.Content
          val loaded = body?.content?.state as? DetailState.Loaded
          if (body == null || loaded == null) {
            snapshot
          } else {
            val page = loaded.page
            val cells = previews.merge(page.patch, page.previews)
            val state = loaded.copy(page = page.copy(previews = cells))
            snapshot.copy(body = body.copy(content = body.content.copy(state = state)))
          }
        }
      }
    }

  override fun reader(entry: ULong) =
    readerView(Reader.open(shell, entry), notices(entry), uploads::get, Dispatchers.Default)

  override fun entryActions(entry: ULong) = EntryActions.open(shell, entry)

  override fun entryUpdate(entry: ULong) = EntryUpdate.open(shell, entry)

  override fun entrySearch(entry: ULong) = EntrySearch.open(shell, entry)

  override fun entryAccount(entry: ULong) = EntryAccount.open(shell, entry)

  /** Replaces the device's language tags, most preferred first. */
  fun setLocales(locales: List<String>) = shell.setLocales(locales)

  /** Takes the intents the activities delivered to the platform's queue. */
  fun receiveIntents() = shell.receiveIntents()
}
