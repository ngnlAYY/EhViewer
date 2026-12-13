package com.hippo.ehviewer.ui.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.rustCbor
import com.hippo.ehviewer.bridge.screen.GalleryListCall
import com.hippo.ehviewer.bridge.screen.GalleryListEffect
import com.hippo.ehviewer.bridge.screen.GalleryListPlan
import com.hippo.ehviewer.bridge.screen.GalleryListWire
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.encodeToByteArray

private const val HOME = 0
private const val UPLOADER = 1
private const val TAG = 2
private const val WHATS_HOT = 3
private const val SUBSCRIPTION = 5
private const val TOPLIST = 6
private const val NONE = -1
private const val DOUJINSHI = 0x2

/**
 * The gallery list's query steps without Android: every Rust answer comes from
 * `gallery_list_wire.tsv`, and the steps are a fake that records each one. Queries are strings.
 */
class GalleryListControllerTest {
  private val steps = mutableListOf<String>()

  /** The inputs the page dialog gets, in order; it closes once one is accepted. */
  private var inputs = listOf("5")

  private val fake =
    object : ListQuerySteps<String> {
      override fun rememberCategory(value: Int) {
        steps += "category $value"
      }

      override fun showKeyword(keyword: String) {
        steps += "keyword $keyword"
      }

      override fun showUploaderKeyword(keyword: String) {
        steps += "uploader $keyword"
      }

      override fun showTagKeyword(keyword: String) {
        steps += "tag $keyword"
      }

      override fun clearSearchField() {
        steps += "clear"
      }

      override fun rememberToplist(keyword: String) {
        steps += "remember $keyword"
      }

      override fun loadToplist(keyword: String) {
        steps += "toplist $keyword"
      }

      override fun refreshList() {
        steps += "refresh"
      }

      override fun showFab() {
        steps += "fab"
      }

      override fun newQuery(text: String, subscription: Boolean) =
        (if (subscription) "subscription:$text" else "home:$text").also { steps += "new $it" }

      override fun replaceQuery(query: String) {
        steps += "replace $query"
      }

      override suspend fun awaitSearchBarClosed() {
        steps += "await"
      }

      override suspend fun openList(query: String) {
        steps += "open $query"
      }

      override fun shuffleRange() {
        steps += "shuffle"
      }

      override fun resetRange() {
        steps += "reset"
      }

      override suspend fun askToplistPage(check: suspend (input: String) -> PageRejection?) {
        steps += "ask"
        for (input in inputs) {
          val rejected = check(input)
          steps += "dialog $input: ${rejected ?: "closed"}"
          if (rejected == null) return
        }
        throw CancellationException("dismissed")
      }

      override suspend fun pickDate() = "2020-01-02".also { steps += "pick" }

      override fun goToToplistPage(page: Int) {
        steps += "page $page"
      }

      override fun seekDate(date: String) {
        steps += "seek $date"
      }

      override fun jumpToLastToplistPage() {
        steps += "last toplist page"
      }

      override fun jumpToOldest() {
        steps += "oldest"
      }
    }

  /** Runs [block] with a controller whose taps start in this blocking scope. */
  private fun withController(
    block: suspend CoroutineScope.(GalleryListController<String>) -> Unit
  ) =
    runBlocking(Dispatchers.Unconfined) {
      block(GalleryListController(fake, this, GalleryListWire::nativeCall))
    }

  @Test
  fun theSearchFieldShowsEachQueryAndACategoryIsKept() {
    withController {
      it.queryShown(HOME, null, NONE)
      it.queryShown(HOME, "sample", NONE)
      it.queryShown(UPLOADER, "alice", NONE)
      it.queryShown(TAG, "female:glasses", NONE)
      it.queryShown(TOPLIST, "11", NONE)
      it.queryShown(HOME, null, DOUJINSHI)
    }
    assertEquals(
      listOf(
        "clear",
        "keyword sample",
        "uploader alice",
        "tag female:glasses",
        "clear",
        "category 2",
        "clear",
      ),
      steps,
    )
  }

  @Test
  fun titlesComeFromRust() {
    fun title(mode: Int, keyword: String?, category: Int = NONE, appName: Boolean = false) =
      planListTitle(mode, keyword, category, -1, appName, GalleryListWire::nativeCall)
    assertEquals(ListTitle.HOMEPAGE, title(HOME, null))
    assertEquals(ListTitle.APP_NAME, title(HOME, null, appName = true))
    assertEquals(ListTitle.WHATS_HOT, title(WHATS_HOT, null))
    assertEquals(ListTitle.SUBSCRIPTION, title(SUBSCRIPTION, null))
    assertEquals(ListTitle.ALL_TIME, title(TOPLIST, "11"))
    assertEquals(ListTitle.PAST_YEAR, title(TOPLIST, "12"))
    assertEquals(ListTitle.PAST_MONTH, title(TOPLIST, "13"))
    assertEquals(ListTitle.YESTERDAY, title(TOPLIST, "15"))
    assertEquals(ListTitle.TAG, title(TAG, "female:glasses"))
    assertEquals(ListTitle.UPLOADER, title(UPLOADER, "alice"))
    assertEquals(ListTitle.KEYWORD, title(HOME, "sample"))
    assertEquals(ListTitle.CATEGORY, title(HOME, null, DOUJINSHI))
    assertEquals(ListTitle.NONE, title(UPLOADER, null))
  }

  @Test
  fun theActionButtonsComeFromRust() {
    val fabs = { mode: Int -> planListFabs(mode, GalleryListWire::nativeCall) }
    assertEquals(
      listOf(ListFab.SHUFFLE, ListFab.REFRESH, ListFab.GO_TO, ListFab.LAST_PAGE),
      fabs(HOME),
    )
    assertEquals(listOf(ListFab.REFRESH, ListFab.GO_TO, ListFab.LAST_PAGE), fabs(TOPLIST))
    assertEquals(listOf(ListFab.REFRESH), fabs(WHATS_HOT))
  }

  @Test
  fun aPickedToplistIsRememberedThenLoadedAndTheSheetCloses() {
    withController { it.toplistPicked("12") { steps += "close" } }
    assertEquals(listOf("remember 12", "toplist 12", "refresh", "fab", "close"), steps)
  }

  @Test
  fun aSearchReplacesTheQueryOrOpensAnotherList() {
    withController {
      it.searchApplied("alpha", HOME)
      it.searchApplied("beta", SUBSCRIPTION)
      it.searchApplied("gamma", TOPLIST)
    }
    assertEquals(
      listOf(
        "new home:alpha",
        "replace home:alpha",
        "refresh",
        "new subscription:beta",
        "replace subscription:beta",
        "refresh",
        "new home:gamma",
        "await",
        "open home:gamma",
      ),
      steps,
    )
  }

  @Test
  fun shuffleRefreshAndAPullReloadTheList() {
    withController {
      it.shuffleTapped()
      it.refreshTapped()
      it.listPulled()
    }
    assertEquals(listOf("shuffle", "refresh", "reset", "refresh", "reset", "refresh"), steps)
  }

  @Test
  fun aToplistPageIsCheckedUntilOneIsAccepted() {
    inputs = listOf("abc", "201", " 5 ")
    withController { it.goToTapped(TOPLIST) }
    assertEquals(
      listOf(
        "ask",
        "dialog abc: INVALID_NUMBER",
        "dialog 201: OUT_OF_RANGE",
        "dialog  5 : closed",
        "page 5",
        "refresh",
      ),
      steps,
    )
  }

  @Test
  fun aDismissedPageDialogLoadsNothing() {
    inputs = listOf("abc")
    assertFailsWith<CancellationException> { withController { it.goToTapped(TOPLIST) } }
    assertEquals(listOf("ask", "dialog abc: INVALID_NUMBER"), steps)
  }

  @Test
  fun otherListsGoToAPickedDateAndLastPageLoadsTheEnd() {
    withController {
      it.goToTapped(HOME)
      it.lastPageTapped(TOPLIST)
      it.lastPageTapped(HOME)
    }
    assertEquals(
      listOf(
        "pick",
        "seek 2020-01-02",
        "refresh",
        "last toplist page",
        "refresh",
        "oldest",
        "refresh",
      ),
      steps,
    )
  }

  @Test
  fun anEffectOfAnotherKindIsNotAStep() {
    val answer: GalleryListCall = { _, _ ->
      rustCbor.encodeToByteArray(
        ApiEnvelope(1, "galleryList", GalleryListPlan(listOf(GalleryListEffect.NO_TITLE)))
      )
    }
    assertFailsWith<IllegalStateException> {
      runBlocking { GalleryListController(fake, this, answer).shuffleTapped() }
    }
    assertFailsWith<IllegalStateException> { planListFabs(HOME, answer) }
    assertFailsWith<IllegalStateException> {
      planListTitle(HOME, null, NONE, -1, false) { _, _ ->
        rustCbor.encodeToByteArray(ApiEnvelope(1, "galleryList", GalleryListPlan(emptyList())))
      }
    }
  }
}
