package com.hippo.ehviewer.ui.screen

import com.hippo.ehviewer.bridge.screen.LoadedTag
import com.hippo.ehviewer.bridge.screen.SearchBarCall
import com.hippo.ehviewer.bridge.screen.SearchBarRow
import com.hippo.ehviewer.bridge.screen.SearchBarScreenWire
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/** A gallery's link, for which the gallery list provides "open gallery". */
private const val LINK = "https://e-hentai.org/g/1/abcdef/"

/**
 * The interactions the screenshots cannot show: the loads, what each tap and search runs, and the
 * deletion's steps. Every Rust answer comes from `search_bar_screen_wire.tsv`, so a request the
 * table lacks fails; the bar's jobs run unconfined, so each step is handled before the next line
 * unless a fake suspends it.
 */
class SearchBarControllerTest {
  private val errors = mutableListOf<Throwable>()
  private val scope =
    CoroutineScope(
      SupervisorJob() + Dispatchers.Unconfined + CoroutineExceptionHandler { _, e -> errors += e }
    )
  private val log = mutableListOf<String>()
  private var calls = 0
  private val call: SearchBarCall = { buffer, size ->
    calls++
    SearchBarScreenWire.nativeCall(buffer, size)
  }
  private val searches = mutableListOf("alpine", "alpha")
  private var tags = listOf("artist:alan", "female:alpha")
  private val confirmation = CompletableDeferred<Unit>()

  private val sources =
    object : SearchBarSources {
      override suspend fun history(prefix: String, limit: Int) =
        searches.filter { it.startsWith(prefix) }.take(limit)

      override suspend fun tags(term: String): List<LoadedTag> {
        log += "tags $term"
        return tags.filter { it.substringAfter(':').startsWith(term) }.map { LoadedTag(it) }
      }

      override suspend fun record(query: String) {
        log += "record $query"
      }

      override suspend fun delete(query: String) {
        searches.remove(query)
        log += "delete $query"
      }
    }

  /** The gallery list's suggestion for a gallery's link. */
  private inner class OpenGallery : Suggestion() {
    override val keyword = "Open gallery"
    override val canOpenDirectly = true

    override fun onClick() {
      log += "open gallery"
    }
  }

  private fun controller(localSearch: Boolean = true): Pair<SearchBarModel, SearchBarController> {
    val model = SearchBarModel.start(call, localSearch)
    return model to
      SearchBarController(
        model = model,
        sources = sources,
        io = scope,
        provider = {
          SuggestionProvider { text ->
            if (text.startsWith("https://")) listOf(OpenGallery()) else emptyList()
          }
        },
        setText = { log += "text $it" },
        collapse = { log += "collapse" },
        apply = { log += "apply $it" },
        confirmDelete = {
          log += "confirm $it"
          confirmation.await()
        },
      )
  }

  private fun SearchBarController.type(text: String) = scope.launch { textChanged(text) }

  @AfterTest
  fun stop() {
    scope.cancel()
    assertEquals(emptyList(), errors)
  }

  @Test
  fun aTextLoadsItsSuggestionsInTheOriginalOrder() {
    val (model, controller) = controller()
    controller.type("al")
    assertEquals(listOf("tags al"), log)
    assertEquals(
      listOf(
        SearchBarRow("alpine", canDelete = true),
        SearchBarRow("alpha", canDelete = true),
        SearchBarRow("artist:alan"),
        SearchBarRow("female:alpha"),
      ),
      model.view.rows,
    )
  }

  @Test
  fun aTappedTagOrSearchFillsTheField() {
    val (_, controller) = controller()
    controller.type("al")
    controller.suggestionTapped(2, "al")
    controller.suggestionTapped(0, "al")
    assertEquals(listOf("tags al", "text alan ", "text alpine"), log)
  }

  @Test
  fun deletingAsksThenDeletesAndReloads() {
    val (model, controller) = controller()
    controller.type("al")
    controller.deleteTapped(1)
    assertEquals(listOf("tags al", "confirm alpha"), log)
    confirmation.complete(Unit)
    assertEquals(listOf("tags al", "confirm alpha", "delete alpha", "tags al"), log)
    assertEquals(
      listOf("alpine", "artist:alan", "female:alpha"),
      model.view.rows.map { it.keyword },
    )
  }

  @Test
  fun aDismissedDeletionKeepsTheSearch() {
    val (model, controller) = controller()
    controller.type("al")
    controller.deleteTapped(1)
    confirmation.completeExceptionally(CancellationException("dismissed"))
    assertEquals(listOf("alpine", "alpha"), searches)
    assertEquals(4, model.view.rows.size)
    // start, the text, its load and the tap: Rust heard nothing after it.
    assertEquals(4, calls)
  }

  @Test
  fun aProvidedSuggestionRunsItsOwnClick() {
    val (model, controller) = controller()
    controller.type(LINK)
    assertEquals(listOf(SearchBarRow("Open gallery", canOpenDirectly = true)), model.view.rows)
    controller.suggestionTapped(0, LINK)
    assertEquals(listOf("tags $LINK", "open gallery"), log)
  }

  @Test
  fun aSearchCollapsesRecordsAndApplies() {
    val (_, controller) = controller()
    controller.searchSubmitted("  gamma   delta ")
    controller.searchSubmitted("   ")
    assertEquals(
      listOf("collapse", "record gamma delta", "apply gamma delta", "collapse", "apply "),
      log,
    )
  }

  @Test
  fun anOnlineTagCompletesWhatFollowsTheLastTag() {
    tags = listOf("artist:alan")
    val (_, controller) = controller(localSearch = false)
    val text = "artist:\"one$\" al"
    controller.type(text)
    controller.suggestionTapped(0, text)
    assertEquals(listOf("tags al", "text artist:\"one$\" artist:alan$ "), log)
  }
}
