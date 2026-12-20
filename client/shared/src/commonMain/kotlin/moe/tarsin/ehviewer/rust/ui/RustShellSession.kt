package moe.tarsin.ehviewer.rust.ui

import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.CancellableContinuation
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.FlowCollector
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.transform
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import moe.tarsin.ehviewer.rust.ui.image.ImageLoadException
import moe.tarsin.ehviewer.rust.ui.image.ImageSource
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.login.SignInSession
import moe.tarsin.ehviewer.rust.ui.login.WebViewSignInSession
import moe.tarsin.ehviewer.rust.ui.reader.PageBitmap
import moe.tarsin.ehviewer.rust.ui.reader.ReaderSession
import moe.tarsin.ehviewer.rust.ui.reader.UploadedPages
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
import uniffi.ehviewer.AdvancedOption
import uniffi.ehviewer.Appearance
import uniffi.ehviewer.AppearanceListener
import uniffi.ehviewer.CommentAction
import uniffi.ehviewer.DecodedImage
import uniffi.ehviewer.DownloadsFabAction
import uniffi.ehviewer.DownloadsScreen
import uniffi.ehviewer.DownloadsSnapshot
import uniffi.ehviewer.DraftFormat
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.FavoritesFab
import uniffi.ehviewer.FavoritesScreen
import uniffi.ehviewer.FavoritesSnapshot
import uniffi.ehviewer.FilterPage
import uniffi.ehviewer.FilterPageInterface
import uniffi.ehviewer.GalleryAction
import uniffi.ehviewer.GalleryList
import uniffi.ehviewer.GalleryListSnapshot
import uniffi.ehviewer.HistoryScreen
import uniffi.ehviewer.HistorySnapshot
import uniffi.ehviewer.ImageFailure
import uniffi.ehviewer.ImageListener
import uniffi.ehviewer.ImageLoader
import uniffi.ehviewer.ImageSearchScreen
import uniffi.ehviewer.ImageSearchSnapshot
import uniffi.ehviewer.ImageTicket
import uniffi.ehviewer.LicensesPage
import uniffi.ehviewer.LicensesPageInterface
import uniffi.ehviewer.ListFab
import uniffi.ehviewer.ListSearch
import uniffi.ehviewer.ListSearchSnapshot
import uniffi.ehviewer.PageArea
import uniffi.ehviewer.PagerLayout
import uniffi.ehviewer.PlatformFacts
import uniffi.ehviewer.PreviewKey
import uniffi.ehviewer.Reader
import uniffi.ehviewer.ReaderChoice
import uniffi.ehviewer.ReaderDoubleTap
import uniffi.ehviewer.ReaderFlag
import uniffi.ehviewer.ReaderKey
import uniffi.ehviewer.ReaderMove
import uniffi.ehviewer.ReaderSettingsPage
import uniffi.ehviewer.ReaderSnapshot
import uniffi.ehviewer.ReaderTexts
import uniffi.ehviewer.SavedStack
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.SettingsPage
import uniffi.ehviewer.SettingsPageInterface
import uniffi.ehviewer.Shell
import uniffi.ehviewer.ShellIntent
import uniffi.ehviewer.ShellListener
import uniffi.ehviewer.ShellSnapshot
import uniffi.ehviewer.TagAction
import uniffi.ehviewer.ThemeSnapshot
import uniffi.ehviewer.ThumbnailKey

/**
 * The session over the Rust shell: it starts the services and the navigator, mirrors the snapshot
 * and the theme's settings on each change notice and passes the inputs on.
 */
class RustShellSession(locales: List<String>, facts: PlatformFacts, restored: SavedStack?) :
  ShellSession {
  private class EntryTick {
    val flow = MutableStateFlow(0L)
    var collectors = 0
  }

  private val lock = Any()
  private val entryTicks = HashMap<ULong, EntryTick>()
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
          synchronized(lock) { entryTicks[entry]?.let { it.flow.value += 1L } }
        }
      }
    synchronized(lock) {
      appearance = Appearance.open(themeListener)
      themeState = MutableStateFlow(appearance.snapshot())
      shell = Shell.start(locales, facts, restored, listener, uploads)
      state = MutableStateFlow(shell.snapshot())
    }
  }

  override val snapshot: StateFlow<ShellSnapshot>
    get() = state.asStateFlow()

  override fun select(destination: DrawerDestination) = shell.select(destination)

  override fun drawerSettled(open: Boolean) = shell.drawerSettled(open)

  override fun sideSheetSettled(open: Boolean) = shell.sideSheetSettled(open)

  override fun back(): Boolean = shell.back()

  override fun confirmUrlText(text: String) = shell.confirmUrlText(text)

  override fun dismissDialog() = shell.dismissDialog()

  override fun confirmDialog() = shell.confirmDialog()

  override fun cancelDialog() = shell.cancelDialog()

  override fun checkAppLinkBox(checked: Boolean) = shell.checkAppLinkBox(checked)

  override fun tip(message: String, toast: Boolean) = shell.tip(message, toast)

  override fun snackbarFinished(serial: ULong, performed: Boolean) =
    shell.snackbarFinished(serial, performed)

  override fun snackbarMeasured(height: Float) = shell.snackbarMeasured(height)

  override fun toastShown(id: ULong) = shell.toastShown(id)

  override fun resumed() = shell.resumed()

  override fun paused() = shell.paused()

  override fun lockFocused() = shell.lockFocused()

  override fun signIn(entry: ULong): SignInSession =
    object : SignInSession, AutoCloseable {
      private val screen = shell.signIn(entry)
      private val gate = HandleGate(screen::close)

      override val snapshots = follow(entry, gate, screen::snapshot)

      override fun read() = screen.snapshot()

      override fun setUsername(text: String) = screen.setUsername(text)

      override fun setPassword(text: String) = screen.setPassword(text)

      override fun submit() = screen.submit()

      override fun enterGuest() = screen.enterGuest()

      override fun togglePasswordVisibility() = screen.togglePasswordVisibility()

      override fun openRegistration() = screen.openRegistration()

      override fun openWebView() = screen.openWebView()

      override fun dismissFailure() = screen.dismissFailure()

      override fun close() = gate.close()
    }

  override fun webViewSignIn(entry: ULong): WebViewSignInSession =
    object : WebViewSignInSession, AutoCloseable {
      private val screen = shell.webViewSignIn(entry)
      private val gate = HandleGate(screen::close)

      override val snapshots = follow(entry, gate, screen::snapshot)

      override fun read() = screen.snapshot()

      override fun place(area: PageArea) = screen.place(area)

      override fun close() = gate.close()
    }

  override fun progress(entry: ULong): ProgressSession =
    object : ProgressSession, AutoCloseable {
      private val screen = shell.progress(entry)
      private val gate = HandleGate(screen::close)

      override val snapshots = follow(entry, gate, screen::snapshot)

      override fun read() = screen.snapshot()

      override fun retry() = screen.retry()

      override fun close() = gate.close()
    }

  override fun galleryDetail(entry: ULong): GalleryDetailSession =
    object : GalleryDetailSession, AutoCloseable {
      private val screen = shell.galleryDetail(entry)
      private val gate = HandleGate(screen::close)

      override val snapshots = follow(entry, gate, screen::snapshot)

      override fun current() = screen.snapshot()

      override fun prefetch(index: Int) = screen.prefetch(index.toUInt())

      override fun previewShown(position: Int) = screen.previewShown(position)

      override fun retryPreviews() = screen.retryPreviews()

      override fun openPreview(position: Int) = screen.openPreview(position)

      override fun share() = screen.share()

      override fun addTag() = screen.addTag()

      override fun tagsChosen(tags: List<String>) = screen.tagsChosen(tags)

      override fun refresh() = screen.refresh()

      override fun clearCache() = screen.clearCache()

      override fun openBrowser() = screen.openBrowser()

      override fun exportArchive() = screen.exportArchive()

      override fun retry() = screen.retry()

      override fun confirm() = screen.confirm()

      override fun readFromAnswered(read: Boolean) = screen.readFromAnswered(read)

      override fun dismissDialog() = screen.dismissDialog()

      override fun dismissNotice() = screen.dismissNotice()

      override fun pickDownloadLabel(row: Int, remember: Boolean) =
        screen.pickDownloadLabel(row.toUInt(), remember)

      override fun dismissSheet() = screen.dismissSheet()

      override fun dismissSheetNotice() = screen.dismissSheetNotice()

      override fun read() = screen.read()

      override fun download() = screen.download()

      override fun category() = screen.category()

      override fun uploader() = screen.uploader()

      override fun blockUploader() = screen.blockUploader()

      override fun info() = screen.info()

      override fun rate() = screen.rate()

      override fun ratingChosen(stars: Float) = screen.ratingChosen(stars)

      override fun newerVersion(index: Int) = screen.newerVersion(index.toUInt())

      override fun favorite() = screen.favorite()

      override fun pickFavoriteSlot(row: Int, note: String) =
        screen.pickFavoriteSlot(row.toUInt(), note)

      override fun confirmRemove(files: Boolean) = screen.confirmRemove(files)

      override fun similar() = screen.similar()

      override fun archives() = screen.archives()

      override fun pickArchive(source: Int) = screen.pickArchive(source.toUInt())

      override fun torrents() = screen.torrents()

      override fun pickTorrent(index: Int) = screen.pickTorrent(index.toUInt())

      override fun comments() = screen.comments()

      override fun commentLink(url: String) = screen.commentLink(url)

      override fun tagTapped(tag: String) = screen.tagTapped(tag)

      override fun tagMenu(tag: String) = screen.tagMenu(tag)

      override fun pickTagAction(tag: String, action: TagAction) = screen.pickTagAction(tag, action)

      override fun copy(text: String) = screen.copy(text)

      override fun copyLink(url: String) = screen.copyLink(url)

      override fun close() = gate.close()
    }

  override fun comments(entry: ULong): CommentsSession =
    object : CommentsSession, AutoCloseable {
      private val screen = shell.comments(entry)
      private val gate = HandleGate(screen::close)

      override val snapshots = follow(entry, gate, screen::snapshot)

      override fun current() = screen.snapshot()

      override fun takeScroll() = screen.takeScroll()?.toInt()

      override fun setDraft(text: String) = screen.setDraft(text)

      override fun formatDraft(start: Int, end: Int, format: DraftFormat) =
        screen.formatDraft(start.toUInt(), end.toUInt(), format)

      override fun reply() = screen.reply()

      override fun dismissComposer() = screen.dismissComposer()

      override fun send() = screen.send()

      override fun commentTapped(index: Int) = screen.commentTapped(index.toUInt())

      override fun authorTapped(index: Int) = screen.authorTapped(index.toUInt())

      override fun pickAction(action: CommentAction) = screen.pickAction(action)

      override fun confirm() = screen.confirm()

      override fun dismissDialog() = screen.dismissDialog()

      override fun dismissNotice() = screen.dismissNotice()

      override fun more() = screen.more()

      override fun pull() = screen.pull()

      override fun linkTapped(url: String) = screen.linkTapped(url)

      override fun close() = gate.close()
    }

  override fun sitePage(entry: ULong): SitePageSession =
    object : SitePageSession, AutoCloseable {
      private val screen = shell.sitePage(entry)
      private val gate = HandleGate(screen::close)

      override val snapshots = follow(entry, gate, screen::snapshot)

      override fun read() = screen.snapshot()

      override fun place(area: PageArea) = screen.place(area)

      override fun apply() = screen.apply()

      override fun dismissNotice() = screen.dismissNotice()

      override fun back() {
        shell.back()
      }

      override fun close() = gate.close()
    }

  /**
   * What [collect] emits from the count of the change notices of [entry]; the count is kept while
   * the flow is collected.
   */
  private fun <T> ticks(
    entry: ULong,
    collect: suspend FlowCollector<T>.(StateFlow<Long>) -> Unit,
  ): Flow<T> = flow {
    val tick =
      synchronized(lock) { entryTicks.getOrPut(entry) { EntryTick() }.also { it.collectors++ } }
    try {
      collect(tick.flow)
    } finally {
      synchronized(lock) {
        tick.collectors--
        if (tick.collectors == 0 && entryTicks[entry] === tick) {
          entryTicks.remove(entry)
        }
      }
    }
  }

  private fun entryFlow(entry: ULong): Flow<ULong> =
    ticks(entry) { notices -> notices.collect { emit(entry) } }

  /**
   * The values [read] gives now and after each change notice of [entry] while [gate] is open; the
   * values after the first are read off the main thread.
   */
  private fun <T> follow(entry: ULong, gate: HandleGate, read: () -> T): Flow<T> =
    ticks(entry) { notices -> emitAll(gate.follow(notices, Dispatchers.Default, read)) }

  override fun saveStack(): SavedStack? = shell.saveStack()

  override val theme: StateFlow<ThemeSnapshot>
    get() = themeState.asStateFlow()

  override fun reloadTheme() = appearance.reload()

  override val thumbnails: ThumbnailLoader
    get() = thumbnailDelegate.value

  /** Forwards platform memory pressure to the thumbnail cache if initialized. */
  fun trimMemory(level: Int) {
    if (thumbnailDelegate.isInitialized()) thumbnails.trimMemory(level)
  }

  override fun galleryList(entry: ULong): GalleryListSurface =
    GalleryList.open(shell, entry).let { handle ->
      HandleGate(handle::close).let { gate ->
        RustGalleryListSurface(handle, gate, follow(entry, gate, handle::snapshot))
      }
    }

  override fun favorites(entry: ULong): FavoritesSurface =
    FavoritesScreen.open(shell, entry).let { handle ->
      HandleGate(handle::close).let { gate ->
        RustFavoritesSurface(handle, gate, follow(entry, gate, handle::snapshot))
      }
    }

  override fun entryChanges(entry: ULong): Flow<ULong> = entryFlow(entry)

  override fun settingsPage(entry: ULong, kind: SettingsKind): SettingsPageInterface =
    SettingsPage.open(shell, entry, kind)

  override fun filterPage(entry: ULong): FilterPageInterface = FilterPage.open(shell, entry)

  override fun licensesPage(entry: ULong): LicensesPageInterface = LicensesPage.open(shell, entry)

  override fun listSearch(entry: ULong): ListSearchSurface =
    ListSearch.open(shell, entry).let { handle ->
      HandleGate(handle::close).let { gate ->
        RustListSearchSurface(handle, gate, follow(entry, gate, handle::snapshot))
      }
    }

  override fun history(entry: ULong): HistorySurface =
    HistoryScreen.open(shell, entry).let { handle ->
      HandleGate(handle::close).let { gate ->
        RustHistorySurface(handle, gate, follow(entry, gate, handle::snapshot))
      }
    }

  override fun imageSearch(entry: ULong): ImageSearchSurface =
    ImageSearchScreen.open(shell, entry).let { handle ->
      HandleGate(handle::close).let { gate ->
        RustImageSearchSurface(handle, gate, follow(entry, gate, handle::snapshot))
      }
    }

  override fun reader(entry: ULong): ReaderSession =
    Reader.open(shell, entry).let { handle ->
      RustReaderSession(handle, entryFlow(entry), uploads) { shell.back() }
    }

  override fun downloads(entry: ULong): DownloadsSurface =
    DownloadsScreen.open(shell, entry).let { handle ->
      HandleGate(handle::close).let { gate ->
        RustDownloadsSurface(handle, gate, follow(entry, gate, handle::snapshot))
      }
    }

  /** Replaces the device's language tags, most preferred first. */
  fun setLocales(locales: List<String>) = shell.setLocales(locales)

  /** Takes the intents the activities delivered to the platform's queue. */
  fun receiveIntents() = shell.receiveIntents()

  /** An intent the activity received. */
  fun openIntent(intent: ShellIntent) = shell.openIntent(intent)

  /** Asks for the permission to post notifications where the platform asks for it. */
  fun askNotifications() = shell.askNotifications()
}

/**
 * The thumbnails Rust loads, one request per call that Rust answers with decoded pixels. A request
 * starts and answers on the default dispatcher: the caller's thread makes no call into Rust, and
 * the thread of Rust's runtime that brings the pixels hands them over without working on them.
 */
private class RustImageSource(private val loader: ImageLoader) : ImageSource {
  override suspend fun load(key: ThumbnailKey): DecodedImage = decoded { listener ->
    loader.request(key, listener)
  }

  override suspend fun loadPreview(key: PreviewKey): DecodedImage = decoded { listener ->
    loader.requestPreview(key, listener)
  }

  private suspend fun decoded(start: (ImageListener) -> ImageTicket): DecodedImage =
    withContext(Dispatchers.Default) {
      suspendCancellableCoroutine { continuation: CancellableContinuation<DecodedImage> ->
        val ticket =
          start(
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
            }
          )
        continuation.invokeOnCancellation { ticket.cancel() }
      }
    }

  override suspend fun loadPicture(address: String): DecodedImage = decoded { listener ->
    loader.requestPicture(address, listener)
  }

  override fun prefetch(keys: List<ThumbnailKey>) = loader.prefetch(keys)

  override fun prefetchPreviews(keys: List<PreviewKey>) = loader.prefetchPreviews(keys)

  override val memoryBudget: Long
    get() = loader.memoryBudget().toLong()

  override fun trimMemory(level: Int) = loader.trimMemory(level.toUInt())
}

/** The gallery list of one entry: Rust's handle, read again on each notice of the entry. */
private class RustGalleryListSurface(
  private val handle: GalleryList,
  private val gate: HandleGate,
  override val snapshot: Flow<GalleryListSnapshot?>,
) : GalleryListSurface, AutoCloseable {
  override fun close() = gate.close()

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

/** The favorites screen of one entry: Rust's handle, read again on each notice of the entry. */
private class RustFavoritesSurface(
  private val handle: FavoritesScreen,
  private val gate: HandleGate,
  override val snapshot: Flow<FavoritesSnapshot?>,
) : FavoritesSurface, AutoCloseable {
  override fun close() = gate.close()

  override fun prefetch(index: Int): List<ThumbnailKey> = handle.prefetch(index.toUInt())

  override fun itemShown(index: Int) = handle.itemShown(index.toUInt())

  override fun retry() = handle.retry()

  override fun pull() = handle.pull()

  override fun tap(gid: Long) = handle.tap(gid)

  override fun longPress(gid: Long) = handle.longPress(gid)

  override fun pickCategory(category: Int) = handle.pickCategory(category)

  override fun fab(fab: FavoritesFab) = handle.fab(fab)

  override fun setFabsHidden(hidden: Boolean) = handle.setFabsHidden(hidden)

  override fun setFabsExpanded(expanded: Boolean) = handle.setFabsExpanded(expanded)

  override fun setSearchText(text: String) = handle.setSearchText(text)

  override fun submit(text: String) = handle.submit(text)

  override fun tapSuggestion(row: Int) = handle.tapSuggestion(row.toUInt())

  override fun deleteSuggestion(row: Int) = handle.deleteSuggestion(row.toUInt())

  override fun answerSearchDelete(confirmed: Boolean) = handle.answerSearchDelete(confirmed)

  override fun setSearchExpanded(expanded: Boolean) = handle.setSearchExpanded(expanded)

  override fun openImageSearch() = handle.openImageSearch()

  override fun pickDate(date: String) = handle.pickDate(date)

  override fun confirmDelete() = handle.confirmDelete()

  override fun moveTo(row: Int) = handle.moveTo(row.toUInt())

  override fun cancelDialog() = handle.cancelDialog()

  override fun accountTapped() = handle.accountTapped()

  override fun signInConfirmed() = handle.signInConfirmed()

  override fun resetLimits() = handle.resetLimits()

  override fun dismissAccountDialog() = handle.dismissAccountDialog()

  override fun dismissAccountNotice() = handle.dismissAccountNotice()

  override fun dismissNotice() = handle.dismissNotice()

  override fun pickDownloadLabel(row: Int, remember: Boolean) =
    handle.pickDownloadLabel(row.toUInt(), remember)

  override fun dismissSheet() = handle.dismissSheet()

  override fun dismissSheetNotice() = handle.dismissSheetNotice()
}

/** The history entry: Rust's handle, read again on each notice of the entry. */
private class RustHistorySurface(
  private val handle: HistoryScreen,
  private val gate: HandleGate,
  override val snapshot: Flow<HistorySnapshot?>,
) : HistorySurface, AutoCloseable {
  override fun close() = gate.close()

  override fun itemShown(index: Int) = handle.itemShown(index.toUInt())

  override fun retry() = handle.retry()

  override fun openItem(gid: Long) = handle.openItem(gid)

  override fun longPress(gid: Long) = handle.longPress(gid)

  override fun dismissItem(gid: Long) = handle.dismissItem(gid)

  override fun clearTapped() = handle.clearTapped()

  override fun answerClear(confirmed: Boolean) = handle.answerClear(confirmed)

  override fun setExpanded(expanded: Boolean) = handle.setExpanded(expanded)

  override fun textChanged(text: String) = handle.textChanged(text)

  override fun submit(text: String) = handle.submit(text)

  override fun tapSuggestion(row: Int) = handle.tapSuggestion(row.toUInt())

  override fun deleteSuggestion(row: Int) = handle.deleteSuggestion(row.toUInt())

  override fun answerSearchDelete(confirmed: Boolean) = handle.answerSearchDelete(confirmed)

  override fun openImageSearch() = handle.openImageSearch()

  override fun dismissNotice() = handle.dismissNotice()

  override fun dismissSheetNotice() = handle.dismissSheetNotice()

  override fun pickAction(action: GalleryAction) = handle.pickAction(action)

  override fun pickDownloadLabel(row: Int, remember: Boolean) =
    handle.pickDownloadLabel(row.toUInt(), remember)

  override fun pickFavoriteSlot(row: Int, note: String) =
    handle.pickFavoriteSlot(row.toUInt(), note)

  override fun confirmRemove(files: Boolean) = handle.confirmRemove(files)

  override fun pickMoveLabel(row: Int) = handle.pickMoveLabel(row.toUInt())

  override fun dismissSheet() = handle.dismissSheet()
}

/** The search of one gallery list entry: Rust's handle, read again on each notice of the entry. */
private class RustListSearchSurface(
  private val handle: ListSearch,
  private val gate: HandleGate,
  override val snapshot: Flow<ListSearchSnapshot?>,
) : ListSearchSurface, AutoCloseable {
  override fun close() = gate.close()

  override fun setExpanded(expanded: Boolean) = handle.setExpanded(expanded)

  override fun textChanged(text: String) = handle.textChanged(text)

  override fun submit(text: String) = handle.submit(text)

  override fun tapSuggestion(row: Int) = handle.tapSuggestion(row.toUInt())

  override fun deleteSuggestion(row: Int) = handle.deleteSuggestion(row.toUInt())

  override fun answerSearchDelete(confirmed: Boolean) = handle.answerSearchDelete(confirmed)

  override fun openImageSearch() = handle.openImageSearch()

  override fun toggleCategory(category: Int) = handle.toggleCategory(category)

  override fun setLanguage(language: Int) = handle.setLanguage(language)

  override fun setRating(index: Int) = handle.setRating(index)

  override fun toggleAdvanced(option: AdvancedOption) = handle.toggleAdvanced(option)

  override fun openPageRange() = handle.openPageRange()

  override fun editPageRange(from: Int, to: Int) = handle.editPageRange(from, to)

  override fun submitPageRange() = handle.submitPageRange()

  override fun quickSheetShown() = handle.quickSheetShown()

  override fun quickHelp() = handle.quickHelp()

  override fun quickAdd(firstVisible: Int) = handle.quickAdd(firstVisible.toUInt())

  override fun submitQuickName(input: String, saveProgress: Boolean) =
    handle.submitQuickName(input, saveProgress)

  override fun quickSwiped(index: Int) = handle.quickSwiped(index.toUInt())

  override fun answerQuickDelete(confirmed: Boolean) = handle.answerQuickDelete(confirmed)

  override fun quickTapped(index: Int) = handle.quickTapped(index.toUInt())

  override fun quickMoved(from: Int, to: Int) = handle.quickMoved(from.toUInt(), to.toUInt())

  override fun cancelDialog() = handle.cancelDialog()

  override fun dismissNotice() = handle.dismissNotice()

  override fun accountTapped() = handle.accountTapped()

  override fun signInConfirmed() = handle.signInConfirmed()

  override fun resetLimits() = handle.resetLimits()

  override fun dismissAccountDialog() = handle.dismissAccountDialog()

  override fun dismissAccountNotice() = handle.dismissAccountNotice()
}

/** The downloads screen of one entry: Rust's handle, read again on each notice of the entry. */
private class RustDownloadsSurface(
  private val handle: DownloadsScreen,
  private val gate: HandleGate,
  override val snapshot: Flow<DownloadsSnapshot?>,
) : DownloadsSurface, AutoCloseable {
  override fun close() = gate.close()

  override fun tap(gid: Long) = handle.tap(gid)

  override fun longPress(gid: Long) = handle.longPress(gid)

  override fun openDetail(gid: Long) = handle.openDetail(gid)

  override fun start(gid: Long) = handle.start(gid)

  override fun stop(gid: Long) = handle.stop(gid)

  override fun fab(action: DownloadsFabAction) = handle.fab(action)

  override fun setFabExpanded(expanded: Boolean) = handle.setFabExpanded(expanded)

  override fun setFabHidden(hidden: Boolean) = handle.setFabHidden(hidden)

  override fun toggleGrid() = handle.toggleGrid()

  override fun startAll() = handle.startAll()

  override fun stopAll() = handle.stopAll()

  override fun startAllReversed() = handle.startAllReversed()

  override fun resetProgress() = handle.resetProgress()

  override fun confirmReset() = handle.confirmReset()

  override fun setSearchExpanded(expanded: Boolean) = handle.setSearchExpanded(expanded)

  override fun searchText(text: String) = handle.searchText(text)

  override fun submitSearch(text: String) = handle.submitSearch(text)

  override fun tapSuggestion(row: Int) = handle.tapSuggestion(row.toUInt())

  override fun deleteSuggestion(row: Int) = handle.deleteSuggestion(row.toUInt())

  override fun answerSearchDelete(confirmed: Boolean) = handle.answerSearchDelete(confirmed)

  override fun openImageSearch() = handle.openImageSearch()

  override fun showAll() = handle.showAll()

  override fun showUngrouped() = handle.showUngrouped()

  override fun showGroup(name: String) = handle.showGroup(name)

  override fun chooseGrouping() = handle.chooseGrouping()

  override fun chooseDefaultLabel() = handle.chooseDefaultLabel()

  override fun newLabel() = handle.newLabel()

  override fun renameLabel(name: String) = handle.renameLabel(name)

  override fun deleteLabel(name: String) = handle.deleteLabel(name)

  override fun moveLabel(from: Int, to: Int) = handle.moveLabel(from.toUInt(), to.toUInt())

  override fun sortPicked(row: Int, group: Boolean) = handle.sortPicked(row.toUInt(), group)

  override fun statePicked(row: Int) = handle.statePicked(row.toUInt())

  override fun groupingPicked(row: Int) = handle.groupingPicked(row.toUInt())

  override fun confirmRemove(files: Boolean) = handle.confirmRemove(files)

  override fun moveTo(row: Int) = handle.moveTo(row.toUInt())

  override fun confirmLabel(text: String) = handle.confirmLabel(text)

  override fun confirmDeleteLabel() = handle.confirmDeleteLabel()

  override fun defaultLabelPicked(row: Int) = handle.defaultLabelPicked(row.toUInt())

  override fun dismissDialog() = handle.dismissDialog()

  override fun dismissNotice() = handle.dismissNotice()
}

/** The image search of one entry: Rust's handle, read again on each notice of the entry. */
private class RustImageSearchSurface(
  private val handle: ImageSearchScreen,
  private val gate: HandleGate,
  override val snapshot: Flow<ImageSearchSnapshot?>,
) : ImageSearchSurface, AutoCloseable {
  override fun close() = gate.close()

  override fun selectImage() = handle.selectImage()

  override fun search() = handle.search()

  override fun dismissNotice() = handle.dismissNotice()
}

/**
 * The reader of one entry: Rust's handle, read again off the main thread on each of the [notices]
 * of the entry.
 */
private class RustReaderSession(
  private val handle: Reader,
  notices: Flow<ULong>,
  private val uploads: UploadedPages,
  private val leave: () -> Unit,
) : ReaderSession, AutoCloseable {
  /** The calls made off the main thread, which can start as the session closes. */
  private val pixels = HandleGate(handle::close)

  /**
   * The screen after each notice. The notices that come while one screen is read or shown end in
   * one read, and a notice that comes as the session closes is read no more.
   */
  override val snapshots: Flow<ReaderSnapshot?> =
    notices
      .transform {
        var open = false
        val snapshot =
          pixels.call(null) {
            open = true
            handle.snapshot()
          }
        if (open) emit(snapshot)
      }
      .conflate()
      .flowOn(Dispatchers.Default)

  override fun close() = pixels.close()

  override fun read(): ReaderSnapshot? = handle.snapshot()

  override val texts: ReaderTexts by lazy { handle.texts() }

  override fun pagerLayout(rtl: Boolean, systemRtl: Boolean, vertical: Boolean): PagerLayout =
    handle.pagerLayout(rtl, systemRtl, vertical)

  override fun pageVisible(index: Int) = handle.pageVisible(index.toUInt())

  override fun uploadedPage(image: ULong): PageBitmap? = uploads[image]

  override fun pinImage(index: Int, image: ULong): Boolean = handle.pinImage(index.toUInt(), image)

  override fun pagePixels(index: Int, image: ULong): DecodedImage? =
    pixels.call(null) { handle.pagePixels(index.toUInt(), image) }

  override fun pageFrame(index: Int, image: ULong, frame: Int): DecodedImage? =
    pixels.call(null) { handle.pageFrame(index.toUInt(), image, frame.toUInt()) }

  override fun imageReleased(index: Int, image: ULong) = handle.imageReleased(index.toUInt(), image)

  override fun pageReleased(index: Int) = handle.pageReleased(index.toUInt())

  override fun pageShown(index: Int) = handle.pageShown(index.toUInt())

  override fun sliderTo(value: Int) = handle.sliderTo(value.toUInt())

  override fun touchReleased() = handle.touchReleased()

  override fun takeMoves(): List<ReaderMove> = handle.takeMoves()

  override fun tap(x: Float, y: Float, remainingLeft: Float?, remainingRight: Float?) =
    handle.tap(x, y, remainingLeft, remainingRight)

  override fun key(key: ReaderKey, down: Boolean): Boolean = handle.key(key, down)

  override fun wheel(down: Boolean) = handle.wheel(down)

  override fun doubleTap(zoomFraction: Float?): ReaderDoubleTap = handle.doubleTap(zoomFraction)

  override fun toggleBars() = handle.toggleBars()

  override fun retry(index: Int, original: Boolean) = handle.retry(index.toUInt(), original)

  override fun passwordEntered(password: String) = handle.passwordEntered(password)

  override fun passwordDismissed() = handle.passwordDismissed()

  override fun setFlag(flag: ReaderFlag, on: Boolean) = handle.setFlag(flag, on)

  override fun setChoice(choice: ReaderChoice, value: Int) = handle.setChoice(choice, value)

  override fun openSettings() = handle.openSettings()

  override fun settingsPage(page: ReaderSettingsPage) = handle.settingsPage(page)

  override fun dismissDialog() = handle.dismissDialog()

  override fun pagePressed(index: Int) = handle.pagePressed(index.toUInt())

  override fun share(index: Int) = handle.share(index.toUInt())

  override fun copy(index: Int) = handle.copy(index.toUInt())

  override fun save(index: Int) = handle.save(index.toUInt())

  override fun saveTo(index: Int) = handle.saveTo(index.toUInt())

  override fun dismissNotice() = handle.dismissNotice()

  override fun back() = leave()
}
