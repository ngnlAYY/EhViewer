package moe.tarsin.ehviewer.rust.ui.reader

import com.sun.jna.Memory
import com.sun.jna.Pointer
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.flow.MutableStateFlow
import uniffi.ehviewer.ChoiceLabel
import uniffi.ehviewer.NavRegion
import uniffi.ehviewer.NavZone
import uniffi.ehviewer.PageSize
import uniffi.ehviewer.PageState
import uniffi.ehviewer.PagerLayout
import uniffi.ehviewer.PixelBuffer
import uniffi.ehviewer.PixelSink
import uniffi.ehviewer.ReaderBody
import uniffi.ehviewer.ReaderChoice
import uniffi.ehviewer.ReaderDialog
import uniffi.ehviewer.ReaderDoubleTap
import uniffi.ehviewer.ReaderFlag
import uniffi.ehviewer.ReaderInterface
import uniffi.ehviewer.ReaderKey
import uniffi.ehviewer.ReaderMode
import uniffi.ehviewer.ReaderMove
import uniffi.ehviewer.ReaderOptions
import uniffi.ehviewer.ReaderPage
import uniffi.ehviewer.ReaderSettingsPage
import uniffi.ehviewer.ReaderSettingsView
import uniffi.ehviewer.ReaderSnapshot
import uniffi.ehviewer.ReaderTexts
import uniffi.ehviewer.ReadingSnapshot
import uniffi.ehviewer.RowPatch

/** The texts Rust gives in en-US. */
internal val EnglishTexts =
  ReaderTexts(
    passwordTitle = "Archive need password",
    passwordHint = "password",
    pageError = "The image couldn't be loaded",
    retry = "Retry",
    zonePrevious = "Prev",
    zoneNext = "Next",
    zoneLeft = "Left",
    zoneRight = "Right",
    actionRefresh = "Refresh",
    actionViewOriginal = "View original image",
    actionShare = "Share",
    actionCopy = "Copy",
    actionSave = "Save",
    actionSaveTo = "Save to…",
    barViewer = "Reading mode",
    barRotation = "Default rotation type",
    barCropBorders = "Crop borders",
    barSettings = "Settings",
    tabMode = "Reading mode",
    tabGeneral = "General",
    tabColorFilter = "Custom filter",
    pagerViewer = "Paged",
    webtoonViewer = "Webtoon",
    settingReadingMode = "Reading mode",
    settingOrientation = "Rotation type",
    settingNavigation = "Tap zones",
    settingTappingInverted = "Invert tap zones",
    settingNavigatePan = "Pan wide images when tapping",
    settingScaleType = "Scale type",
    settingLandscapeZoom = "Zoom landscape image",
    settingZoomStart = "Zoom start position",
    settingCropBorders = "Crop borders",
    settingSidePadding = "Side padding",
    settingReaderTheme = "Background color",
    settingPageNumber = "Show page number",
    settingSeekbar = "Show page jumping seekbar",
    settingDoubleTap = "Double tap to zoom",
    settingFullscreen = "Fullscreen",
    settingCutout = "Show content in cutout area",
    settingKeepScreenOn = "Keep screen on",
    settingLongTap = "Show on long tap",
    settingPageTransitions = "Animate page transitions",
    settingVolumeKeys = "Use volume keys to turn pages",
    settingVolumeKeysInverted = "Reverse volume keys",
    settingCustomBrightness = "Custom brightness",
    settingColorFilter = "Custom color filter",
    settingColorFilterMode = "Color filter blend mode",
    settingGrayScale = "Grayscale",
    settingInvertedColors = "Inverted",
    options =
      ReaderOptions(
        readingMode =
          listOf(
            ChoiceLabel(0, "Default"),
            ChoiceLabel(1, "Left to right"),
            ChoiceLabel(2, "Right to left"),
            ChoiceLabel(3, "Vertical"),
            ChoiceLabel(4, "Webtoon"),
            ChoiceLabel(5, "Continuous vertical"),
          ),
        orientation =
          listOf(
            ChoiceLabel(0, "Default"),
            ChoiceLabel(1, "Free"),
            ChoiceLabel(2, "Portrait"),
            ChoiceLabel(3, "Landscape"),
            ChoiceLabel(4, "Locked portrait"),
            ChoiceLabel(5, "Locked landscape"),
            ChoiceLabel(6, "Reverse portrait"),
          ),
        pagerNav =
          listOf(
            ChoiceLabel(0, "Default"),
            ChoiceLabel(1, "L shaped"),
            ChoiceLabel(2, "Kindle-ish"),
            ChoiceLabel(3, "Edge"),
            ChoiceLabel(4, "Right and Left"),
            ChoiceLabel(5, "Disabled"),
          ),
        webtoonNav =
          listOf(
            ChoiceLabel(0, "Default"),
            ChoiceLabel(1, "L shaped"),
            ChoiceLabel(2, "Kindle-ish"),
            ChoiceLabel(3, "Edge"),
            ChoiceLabel(4, "Right and Left"),
            ChoiceLabel(5, "Disabled"),
          ),
        tappingInverted =
          listOf(
            ChoiceLabel(0, "None"),
            ChoiceLabel(1, "Horizontal"),
            ChoiceLabel(2, "Vertical"),
            ChoiceLabel(3, "Both"),
          ),
        scaleType =
          listOf(
            ChoiceLabel(1, "Fit screen"),
            ChoiceLabel(2, "Stretch"),
            ChoiceLabel(3, "Fit width"),
            ChoiceLabel(4, "Fit height"),
            ChoiceLabel(5, "Original size"),
            ChoiceLabel(6, "Smart fit"),
          ),
        zoomStart =
          listOf(
            ChoiceLabel(1, "Automatic"),
            ChoiceLabel(2, "Left"),
            ChoiceLabel(3, "Right"),
            ChoiceLabel(4, "Center"),
          ),
        sidePadding =
          listOf(
            ChoiceLabel(0, "None"),
            ChoiceLabel(5, "5%"),
            ChoiceLabel(10, "10%"),
            ChoiceLabel(15, "15%"),
            ChoiceLabel(20, "20%"),
            ChoiceLabel(25, "25%"),
          ),
        readerTheme =
          listOf(
            ChoiceLabel(1, "Black"),
            ChoiceLabel(2, "Gray"),
            ChoiceLabel(0, "White"),
            ChoiceLabel(3, "Auto"),
          ),
        colorFilterMode =
          listOf(
            ChoiceLabel(0, "Default"),
            ChoiceLabel(1, "Multiply"),
            ChoiceLabel(2, "Screen"),
            ChoiceLabel(3, "Overlay"),
            ChoiceLabel(4, "Dodge / Lighten"),
            ChoiceLabel(5, "Burn / Darken"),
          ),
      ),
  )

/** The colors of the three fake pages: red, green and blue. */
internal val PageColors = listOf(0xFFC62828u, 0xFF2E7D32u, 0xFF1565C0u)

/** The pixels of a page in the memory of the test, as Rust holds them. */
internal class SolidImage(val width: Int, val height: Int, private val rgba: ByteArray) {
  /** Hands the pixels to [take] in native memory that is cleared once it returns. */
  fun <R> lend(take: (PixelBuffer) -> R): R {
    val memory = Memory(rgba.size.toLong())
    memory.write(0, rgba, 0, rgba.size)
    val address = Pointer.nativeValue(memory).toULong()
    try {
      return take(PixelBuffer(width.toUInt(), height.toUInt(), address))
    } finally {
      memory.clear()
    }
  }

  /** The pixels as a page the platform keeps. */
  fun toPageBitmap(): PageBitmap = lend { it.toPageBitmap() }
}

/**
 * A page of [width] by [height] pixels in one opaque [color] (ARGB). The bytes are in the order the
 * Robolectric host keeps bitmaps in, blue first, so the page draws in [color]; a device takes the
 * red-first order Rust gives.
 */
internal fun solidImage(color: UInt, width: Int = 300, height: Int = 400): SolidImage {
  val rgba = ByteArray(width * height * 4)
  val red = (color shr 16 and 0xFFu).toByte()
  val green = (color shr 8 and 0xFFu).toByte()
  val blue = (color and 0xFFu).toByte()
  for (pixel in 0 until width * height) {
    rgba[pixel * 4] = blue
    rgba[pixel * 4 + 1] = green
    rgba[pixel * 4 + 2] = red
    rgba[pixel * 4 + 3] = -1
  }
  return SolidImage(width, height, rgba)
}

/** A ready page: its image identity is its index plus one. */
internal fun readyPage(index: Int, width: Int = 300, height: Int = 400) =
  ReaderPage(
    index.toUInt(),
    PageState.Ready((index + 1).toULong(), listOf(0u), 1u),
    PageSize(width.toUInt(), height.toUInt()),
  )

/** The default of the stored settings, with the black reader theme. */
internal fun settingsView() =
  ReaderSettingsView(
    showPageNumber = true,
    showSeekbar = true,
    doubleTapToZoom = true,
    fullscreen = false,
    cutoutShort = true,
    keepScreenOn = true,
    longTapAction = true,
    pageTransitions = true,
    volumeKeys = false,
    volumeKeysInverted = false,
    navigateToPan = true,
    landscapeZoom = true,
    cropBorders = false,
    customBrightness = false,
    colorFilter = false,
    grayScale = false,
    invertedColors = false,
    readerTheme = 1,
    readingMode = 0,
    orientation = 0,
    pagerNav = 0,
    pagerNavInverted = 0,
    webtoonNav = 0,
    webtoonNavInverted = 0,
    webtoonSidePadding = 0,
    imageScaleType = 1,
    zoomStart = 1,
    brightnessValue = 0,
    colorFilterValue = 0x00FFFFFFu,
    colorFilterMode = 0,
  )

/** The tap zones of the right-to-left pager's default layout: left and right thirds. */
internal val SideRegions =
  listOf(
    NavRegion(NavZone.LEFT, 0f, 0f, 0.33f, 1f),
    NavRegion(NavZone.RIGHT, 0.66f, 0f, 1f, 1f),
  )

/** A reader of [pages] ready pages (or the given ones) showing page [slider]. */
internal fun reading(
  pages: List<ReaderPage> = List(3) { readyPage(it) },
  slider: Int = 1,
  mode: ReaderMode = ReaderMode.RIGHT_TO_LEFT,
  bars: Boolean = false,
  overlay: Boolean = false,
  seekbar: Boolean = true,
  pageNumber: Boolean = true,
) =
  ReadingSnapshot(
    title = "Reader",
    mode = mode,
    pages = pages,
    patch = RowPatch(1uL, pages.size.toUInt(), null),
    slider = slider.toUInt(),
    reversed = mode == ReaderMode.RIGHT_TO_LEFT,
    bars = bars,
    overlay = overlay,
    regions = SideRegions,
    pageNumber = pageNumber && !bars,
    seekbar = seekbar,
    dimming = null,
    color = null,
    moves = 0uL,
  )

/** The screen with [body]. */
internal fun readerSnapshot(
  body: ReaderBody,
  dialog: ReaderDialog? = null,
  notice: String? = null,
  settings: ReaderSettingsView = settingsView(),
) = ReaderSnapshot(body, dialog, notice, settings)

/** The screen of an open reader. */
internal fun readerSnapshot(
  reading: ReadingSnapshot = reading(),
  dialog: ReaderDialog? = null,
  notice: String? = null,
  settings: ReaderSettingsView = settingsView(),
) = readerSnapshot(ReaderBody.Reading(reading), dialog, notice, settings)

/** [this] with the switch [flag] set to [on]. */
internal fun ReaderSettingsView.with(flag: ReaderFlag, on: Boolean) =
  when (flag) {
    ReaderFlag.SHOW_PAGE_NUMBER -> copy(showPageNumber = on)
    ReaderFlag.SHOW_SEEKBAR -> copy(showSeekbar = on)
    ReaderFlag.DOUBLE_TAP_TO_ZOOM -> copy(doubleTapToZoom = on)
    ReaderFlag.FULLSCREEN -> copy(fullscreen = on)
    ReaderFlag.CUTOUT_SHORT -> copy(cutoutShort = on)
    ReaderFlag.KEEP_SCREEN_ON -> copy(keepScreenOn = on)
    ReaderFlag.LONG_TAP_ACTION -> copy(longTapAction = on)
    ReaderFlag.PAGE_TRANSITIONS -> copy(pageTransitions = on)
    ReaderFlag.VOLUME_KEYS -> copy(volumeKeys = on)
    ReaderFlag.VOLUME_KEYS_INVERTED -> copy(volumeKeysInverted = on)
    ReaderFlag.NAVIGATE_TO_PAN -> copy(navigateToPan = on)
    ReaderFlag.LANDSCAPE_ZOOM -> copy(landscapeZoom = on)
    ReaderFlag.CROP_BORDERS -> copy(cropBorders = on)
    ReaderFlag.CUSTOM_BRIGHTNESS -> copy(customBrightness = on)
    ReaderFlag.COLOR_FILTER -> copy(colorFilter = on)
    ReaderFlag.GRAY_SCALE -> copy(grayScale = on)
    ReaderFlag.INVERTED_COLORS -> copy(invertedColors = on)
  }

/** [this] with the number [choice] set to [value]. */
internal fun ReaderSettingsView.with(choice: ReaderChoice, value: Int) =
  when (choice) {
    ReaderChoice.READER_THEME -> copy(readerTheme = value)
    ReaderChoice.READING_MODE -> copy(readingMode = value)
    ReaderChoice.ORIENTATION -> copy(orientation = value)
    ReaderChoice.PAGER_NAV -> copy(pagerNav = value)
    ReaderChoice.PAGER_NAV_INVERTED -> copy(pagerNavInverted = value)
    ReaderChoice.WEBTOON_NAV -> copy(webtoonNav = value)
    ReaderChoice.WEBTOON_NAV_INVERTED -> copy(webtoonNavInverted = value)
    ReaderChoice.WEBTOON_SIDE_PADDING -> copy(webtoonSidePadding = value)
    ReaderChoice.IMAGE_SCALE_TYPE -> copy(imageScaleType = value)
    ReaderChoice.ZOOM_START -> copy(zoomStart = value)
    ReaderChoice.BRIGHTNESS_VALUE -> copy(brightnessValue = value)
    ReaderChoice.COLOR_FILTER_VALUE -> copy(colorFilterValue = value.toUInt())
    ReaderChoice.COLOR_FILTER_MODE -> copy(colorFilterMode = value)
  }

/**
 * A reader whose screen a test sets and whose inputs it records in [calls]. It answers like Rust
 * for the inputs that change the screen: the slider, the bars, the sheets and the settings.
 */
internal class FakeReader(initial: ReaderSnapshot? = readerSnapshot()) : ReaderInterface {
  val state = MutableStateFlow(initial)
  val calls: MutableList<String> = CopyOnWriteArrayList()
  private val moves = ArrayDeque<ReaderMove>()
  val images = mutableMapOf<Int, SolidImage>()

  /** The pages the platform keeps, by the identity of their image. */
  val uploaded = mutableMapOf<ULong, PageBitmap>()
  var keyAnswer = false
  var doubleTapAnswer = ReaderDoubleTap.IGNORE
  var taps = mutableListOf<List<Float?>>()
  var fractions = mutableListOf<Float?>()
  var frameNullAfter: Int? = null
  private var frameCalls = 0

  /** The screen's view of this reader, which reads where its notices are collected. */
  val view = readerView(this, state, uploaded::get, EmptyCoroutineContext)

  override fun snapshot(held: ULong): ReaderSnapshot? = state.value

  override fun texts(): ReaderTexts = EnglishTexts

  override fun pagerLayout(rtl: Boolean, systemRtl: Boolean, vertical: Boolean) =
    PagerLayout(rtl = !vertical && rtl, reverseLayout = !vertical && rtl != systemRtl)

  /** Asks the viewer for [move], as Rust does: the screen changes in its count of moves only. */
  fun move(move: ReaderMove) {
    moves += move
    update { it.copy(moves = it.moves + 1uL) }
  }

  /** Applies [change] to the open reader of the screen. */
  fun update(change: (ReadingSnapshot) -> ReadingSnapshot) {
    val current = state.value ?: return
    val body = current.body as? ReaderBody.Reading ?: return
    state.value = current.copy(body = ReaderBody.Reading(change(body.reading)))
  }

  private fun screen(change: (ReaderSnapshot) -> ReaderSnapshot) {
    state.value = state.value?.let(change)
  }

  override fun pageVisible(index: UInt) {
    calls += "visible $index"
  }

  override fun pinImage(index: UInt, image: ULong): Boolean {
    calls += "pin $index $image"
    return true
  }

  override fun pagePixels(index: UInt, image: ULong, sink: PixelSink): Boolean {
    calls += "image $index"
    val at = index.toInt()
    (images[at] ?: solidImage(PageColors[at % PageColors.size])).lend(sink::pixels)
    return true
  }

  override fun pageFrame(index: UInt, image: ULong, frame: UInt, sink: PixelSink): Boolean {
    calls += "frame $index $image $frame"
    frameCalls++
    val limit = frameNullAfter
    if (limit != null && frameCalls > limit) return false
    solidImage(PageColors[(index + frame).toInt() % PageColors.size]).lend(sink::pixels)
    return true
  }

  override fun imageReleased(index: UInt, image: ULong) {
    calls += "image-released $index $image"
  }

  override fun pageReleased(index: UInt) {
    calls += "released $index"
  }

  override fun pageShown(index: UInt) {
    calls += "shown $index"
    update { if (it.slider == index + 1u) it else it.copy(slider = index + 1u) }
  }

  override fun sliderTo(value: UInt) {
    calls += "slider $value"
    moves += ReaderMove.To(value - 1u)
    update { it.copy(slider = value, moves = it.moves + 1uL) }
  }

  override fun touchReleased() {
    calls += "released-touch"
  }

  override fun takeMoves(): List<ReaderMove> = buildList {
    while (moves.isNotEmpty()) add(moves.removeFirst())
  }

  override fun tap(x: Float, y: Float, remainingLeft: Float?, remainingRight: Float?) {
    calls += "tap"
    taps += listOf(x, y, remainingLeft, remainingRight)
  }

  override fun key(key: ReaderKey, down: Boolean): Boolean {
    calls += "key $key $down"
    return keyAnswer
  }

  override fun wheel(down: Boolean) {
    calls += "wheel $down"
  }

  override fun doubleTap(zoomFraction: Float?): ReaderDoubleTap {
    calls += "double-tap"
    fractions += zoomFraction
    return doubleTapAnswer
  }

  override fun toggleBars() {
    calls += "toggle-bars"
    update { it.copy(bars = !it.bars) }
  }

  override fun retry(index: UInt, original: Boolean) {
    calls += "retry $index $original"
  }

  override fun passwordEntered(password: String) {
    calls += "password $password"
  }

  override fun passwordDismissed() {
    calls += "password-dismissed"
  }

  override fun setFlag(flag: ReaderFlag, on: Boolean) {
    calls += "flag $flag $on"
    screen { it.copy(settings = it.settings.with(flag, on)) }
  }

  override fun setChoice(choice: ReaderChoice, value: Int) {
    calls += "choice $choice $value"
    screen { it.copy(settings = it.settings.with(choice, value)) }
  }

  override fun openSettings() {
    calls += "open-settings"
    screen { it.copy(dialog = ReaderDialog.Settings(ReaderSettingsPage.MODE)) }
  }

  override fun settingsPage(page: ReaderSettingsPage) {
    calls += "settings-page $page"
    screen {
      if (it.dialog is ReaderDialog.Settings) it.copy(dialog = ReaderDialog.Settings(page)) else it
    }
    update { it.copy(bars = page != ReaderSettingsPage.COLOR_FILTER) }
  }

  override fun dismissDialog() {
    calls += "dismiss-dialog"
    screen { it.copy(dialog = null) }
  }

  override fun pagePressed(index: UInt) {
    calls += "press $index"
    screen { it.copy(dialog = ReaderDialog.Page(index)) }
  }

  override fun share(index: UInt) {
    calls += "share $index"
  }

  override fun copy(index: UInt) {
    calls += "copy $index"
  }

  override fun save(index: UInt) {
    calls += "save $index"
  }

  override fun saveTo(index: UInt) {
    calls += "save-to $index"
  }

  override fun dismissNotice() {
    calls += "dismiss-notice"
    screen { it.copy(notice = null) }
  }
}
