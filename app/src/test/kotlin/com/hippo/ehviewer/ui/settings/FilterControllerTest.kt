package com.hippo.ehviewer.ui.settings

import com.ehviewer.core.database.model.Filter
import com.ehviewer.core.database.model.FilterMode
import com.hippo.ehviewer.bridge.screen.AddFilterError
import com.hippo.ehviewer.bridge.screen.FilterGroup
import com.hippo.ehviewer.bridge.screen.FilterScreenMode
import com.hippo.ehviewer.bridge.screen.FilterScreenWire
import com.hippo.ehviewer.bridge.screen.ShownFilter
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import moe.tarsin.coroutines.groupByToObserved

/**
 * The interactions the screenshots cannot show: the store's steps, the dialogs and their order.
 * Every Rust answer comes from `filter_screen_wire.tsv`, so a request the table lacks fails; the
 * screen's jobs run unconfined, so each step is handled before the next line unless a fake suspends
 * it.
 */
class FilterControllerTest {
  private val errors = mutableListOf<Throwable>()
  private val scope =
    CoroutineScope(
      SupervisorJob() + Dispatchers.Unconfined + CoroutineExceptionHandler { _, e -> errors += e }
    )
  private val log = mutableListOf<String>()
  private var calls = 0
  private val model = FilterScreenModel.start { buffer, size ->
    calls++
    FilterScreenWire.nativeCall(buffer, size)
  }

  private val stored = sample().toMutableList()
  private var loadGate: CompletableDeferred<Unit>? = null
  private var rememberGate: CompletableDeferred<Unit>? = null
  private val dismissal = CompletableDeferred<Nothing>()
  private var confirmation = CompletableDeferred<Unit>()
  private var submit: ((FilterMode, String) -> Unit)? = null

  private val store =
    object : FilterStore {
      override suspend fun load(): List<Filter> {
        // The list is read before anything this screen stores while it loads.
        val snapshot = stored.toList()
        loadGate?.await()
        log += "load"
        return snapshot
      }

      override suspend fun remember(filter: Filter): Boolean {
        rememberGate?.await()
        log += "remember ${filter.text}"
        if (stored.any { it.mode == filter.mode && it.text == filter.text }) return false
        filter.id = NEW_ID
        stored += filter
        return true
      }

      override suspend fun trigger(filter: Filter) {
        filter.enable = !filter.enable
        log += "trigger ${filter.id}"
      }

      override suspend fun forget(filter: Filter) {
        stored.remove(filter)
        log += "forget ${filter.id}"
      }
    }

  private val dialogs =
    object : FilterScreenDialogs {
      override suspend fun add(submit: (FilterMode, String) -> Unit): Nothing {
        log += "add dialog"
        this@FilterControllerTest.submit = submit
        try {
          dismissal.await()
        } finally {
          log += "add dialog gone"
          this@FilterControllerTest.submit = null
        }
      }

      override suspend fun confirmDelete(text: String) {
        log += "confirm $text"
        confirmation.await()
      }
    }

  private val controller = FilterController(model, store, dialogs, scope)

  private fun launch() = scope.launch { controller.launched() }

  private fun submit(mode: FilterMode, text: String) = checkNotNull(submit)(mode, text)

  private fun shownGroups() =
    model.view.groups.map { group -> group.mode to group.filters.map { it.id to it.enable } }

  @AfterTest
  fun stop() {
    scope.cancel()
    assertEquals(emptyList(), errors)
  }

  @Test
  fun theListLoadsGroupedByModeInTheStoreOrder() {
    assertFalse(model.view.loaded)
    launch()
    assertEquals(listOf("load"), log)
    assertTrue(model.view.loaded)
    assertFalse(model.view.showTip)
    assertEquals(
      listOf(
        FilterScreenMode.TITLE to listOf(1L to true, 3L to false),
        FilterScreenMode.UPLOADER to listOf(5L to true),
        FilterScreenMode.TAG to listOf(2L to true),
        FilterScreenMode.COMMENTER to listOf(4L to true),
      ),
      shownGroups(),
    )
  }

  /** The grouping the original screen made with `groupByToObserved`, against Rust's. */
  @Test
  fun groupsMatchTheOriginalGrouping() {
    launch()
    val legacy =
      sample()
        .groupByToObserved { it.mode }
        .filterValues { it.isNotEmpty() }
        .map { (mode, filters) ->
          FilterGroup(
            FilterScreenMode.of(mode),
            filters.map { ShownFilter(it.id!!, it.text, it.enable) },
          )
        }
    assertEquals(legacy, model.view.groups)
  }

  @Test
  fun anEmptyStoreShowsTheTip() {
    stored.clear()
    launch()
    assertTrue(model.view.loaded)
    assertTrue(model.view.showTip)
    assertEquals(emptyList(), model.view.groups)
  }

  @Test
  fun addingRefusesBlankAndStoredTextsThenListsTheFilter() {
    launch()
    controller.addTapped()
    submit(FilterMode.TITLE, "  ")
    assertEquals(AddFilterError.EMPTY, model.view.addError)
    submit(FilterMode.TITLE, "sample title")
    assertEquals(AddFilterError.EXISTS, model.view.addError)
    submit(FilterMode.TAG, NEW_TEXT)
    assertNull(model.view.addError)
    assertEquals(
      listOf(
        "load",
        "add dialog",
        "remember sample title",
        "remember $NEW_TEXT",
        "add dialog gone",
      ),
      log,
    )
    assertEquals(listOf(2L to true, NEW_ID to true), shownGroups()[2].second)
  }

  @Test
  fun aDismissedDialogLeavesItsAddInFlight() {
    launch()
    controller.addTapped()
    rememberGate = CompletableDeferred()
    submit(FilterMode.TAG, NEW_TEXT)
    dismissal.completeExceptionally(CancellationException("dismissed"))
    checkNotNull(rememberGate).complete(Unit)
    assertEquals(listOf("load", "add dialog", "add dialog gone", "remember $NEW_TEXT"), log)
    assertEquals(listOf(2L to true, NEW_ID to true), shownGroups()[2].second)
  }

  @Test
  fun aToggleStoresTheFlippedFilter() {
    launch()
    controller.toggleTapped(3)
    assertEquals(listOf("load", "trigger 3"), log)
    assertEquals(listOf(1L to true, 3L to true), shownGroups()[0].second)
  }

  @Test
  fun aDeletionAsksFirst() {
    launch()
    controller.deleteTapped(1)
    confirmation.completeExceptionally(CancellationException("cancelled"))
    assertEquals(5, model.view.groups.sumOf { it.filters.size })
    confirmation = CompletableDeferred()
    controller.deleteTapped(1)
    confirmation.complete(Unit)
    assertEquals(
      listOf("load", "confirm sample title", "confirm sample title", "forget 1"),
      log,
    )
    assertEquals(listOf(3L to false), shownGroups()[0].second)
  }

  @Test
  fun aFilterStoredBeforeTheListLoadedJoinsIt() {
    loadGate = CompletableDeferred()
    launch()
    controller.addTapped()
    submit(FilterMode.TAG, NEW_TEXT)
    assertFalse(model.view.loaded)
    checkNotNull(loadGate).complete(Unit)
    assertEquals(
      listOf("add dialog", "remember $NEW_TEXT", "add dialog gone", "load"),
      log,
    )
    assertEquals(listOf(2L to true, NEW_ID to true), shownGroups()[2].second)
  }

  @Test
  fun aScreenThatLeavesWhileTheDialogShowsReportsNothingMore() {
    launch()
    controller.addTapped()
    val sent = calls
    scope.cancel()
    assertEquals(listOf("load", "add dialog", "add dialog gone"), log)
    assertEquals(sent, calls)
  }

  private companion object {
    const val NEW_ID = 6L
    const val NEW_TEXT = "new tag"

    /** The store's filters, in its order, which mixes the modes; as in the Rust tests. */
    fun sample() =
      listOf(
        Filter(FilterMode.TITLE, "sample title", true, 1),
        Filter(FilterMode.TAG, "female:example", true, 2),
        Filter(FilterMode.TITLE, "another title", false, 3),
        Filter(FilterMode.COMMENTER, "commenter", true, 4),
        Filter(FilterMode.UPLOADER, "uploader", true, 5),
      )
  }
}
