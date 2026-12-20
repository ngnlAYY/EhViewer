package moe.tarsin.ehviewer.rust.ui.reader

import kotlinx.coroutines.flow.Flow
import uniffi.ehviewer.DecodedImage
import uniffi.ehviewer.PagerLayout
import uniffi.ehviewer.ReaderChoice
import uniffi.ehviewer.ReaderDoubleTap
import uniffi.ehviewer.ReaderFlag
import uniffi.ehviewer.ReaderKey
import uniffi.ehviewer.ReaderMove
import uniffi.ehviewer.ReaderSettingsPage
import uniffi.ehviewer.ReaderSnapshot
import uniffi.ehviewer.ReaderTexts

/**
 * What the reader screen reads of the handle of its entry and the inputs it sends. The snapshot and
 * the texts are Rust's; a page loads from when it enters the viewer until it leaves. A still page
 * the platform keeps is drawn from [uploadedPage]; the pixels of any other page are handed over per
 * image and given back when the viewer stops drawing them.
 */
interface ReaderSession {
  /**
   * The screen now, then after the changes of the entry, where changes that come close together end
   * in one screen; null once the entry left the stack.
   */
  val snapshots: Flow<ReaderSnapshot?>

  /** The screen now. */
  fun read(): ReaderSnapshot?

  /** The texts of the screen in the device's locale. */
  val texts: ReaderTexts

  /** How the pager lays out its pages given the platform's layout direction. */
  fun pagerLayout(rtl: Boolean, systemRtl: Boolean, vertical: Boolean): PagerLayout

  /**
   * Page [index] entered the viewer, or lost its image while there: it and the pages around it
   * load.
   */
  fun pageVisible(index: Int)

  /**
   * The page of image [image] when the platform keeps its pixels: the viewer draws it as it is.
   * Null for an image whose pixels Rust keeps, which [pinImage] and [pagePixels] hand over.
   */
  fun uploadedPage(image: ULong): PageBitmap?

  /**
   * Pins the pixels of page [index]'s image [image] while the viewer draws or converts it; false
   * when the page no longer shows that image.
   */
  fun pinImage(index: Int, image: ULong): Boolean

  /**
   * The decoded pixels of page [index]'s image [image] while the viewer holds its pin. The viewer
   * calls this off the main thread; the answer is null once the session is closed.
   */
  fun pagePixels(index: Int, image: ULong): DecodedImage?

  /**
   * The pixels of frame [frame] of page [index]'s animation, or null once the page's image is no
   * longer [image] or the session is closed. The viewer calls this off the main thread.
   */
  fun pageFrame(index: Int, image: ULong, frame: Int): DecodedImage?

  /** The viewer stopped drawing image [image] of page [index], which stays in the viewer. */
  fun imageReleased(index: Int, image: ULong)

  /**
   * Page [index] left the viewer: its image is given back and the loader stops holding the page.
   */
  fun pageReleased(index: Int)

  /** The viewer shows page [index], from zero. */
  fun pageShown(index: Int)

  /** The slider was dragged to [value], from one. */
  fun sliderTo(value: Int)

  /** A touch ended. */
  fun touchReleased()

  /**
   * What the viewer is asked to do since the last call. The screen counts the moves, so the viewer
   * calls this when the count changes.
   */
  fun takeMoves(): List<ReaderMove>

  /**
   * A tap at the fractions ([x], [y]) of the viewer, with how far the page can still pan each way.
   */
  fun tap(x: Float, y: Float, remainingLeft: Float?, remainingRight: Float?)

  /** A key; true when the reader took it. */
  fun key(key: ReaderKey, down: Boolean): Boolean

  /** A turn of the mouse wheel over the pager, towards the last page when [down]. */
  fun wheel(down: Boolean)

  /** What a double tap does given how far the shown page is zoomed. */
  fun doubleTap(zoomFraction: Float?): ReaderDoubleTap

  /** Shows or hides the app bars. */
  fun toggleBars()

  /** Fetches page [index] again, the original image when [original] is set. */
  fun retry(index: Int, original: Boolean)

  /** The password dialog's button. */
  fun passwordEntered(password: String)

  /** The password dialog was dismissed. */
  fun passwordDismissed()

  /** Stores a switch of the settings. */
  fun setFlag(flag: ReaderFlag, on: Boolean)

  /** Stores a number of the settings. */
  fun setChoice(choice: ReaderChoice, value: Int)

  /** Opens the settings sheet. */
  fun openSettings()

  /** The settings sheet shows [page]. */
  fun settingsPage(page: ReaderSettingsPage)

  /** The sheet or dialog was dismissed. */
  fun dismissDialog()

  /** A long tap on page [index]. */
  fun pagePressed(index: Int)

  /** Shares page [index]. */
  fun share(index: Int)

  /** Copies page [index]. */
  fun copy(index: Int)

  /** Saves page [index] to the pictures. */
  fun save(index: Int)

  /** Saves page [index] to a document. */
  fun saveTo(index: Int)

  /** The message was shown. */
  fun dismissNotice()

  /** The back button of the top bar. */
  fun back()
}
