package com.hippo.ehviewer.ui.screen

import com.hippo.ehviewer.bridge.gallery.QuickSearchNameError
import com.hippo.ehviewer.bridge.screen.QuickSearchesWire
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking

/**
 * The quick search sheet's steps without Android: every Rust answer comes from
 * `quick_searches_wire.tsv`, and the sheet is a fake that records each step. Quick searches are
 * their names.
 */
class QuickSearchesControllerTest {
  private val steps = mutableListOf<String>()
  private var duplicate: String? = null
  private var confirmed = true

  /** The inputs the name dialog gets, in order; it closes once one is accepted. */
  private var inputs = listOf("Saved")

  /** What [QuickSearchSheet.name] answers for each input. */
  private var problems = mapOf<String, QuickSearchNameError>()

  private val sheet =
    object : QuickSearchSheet<String> {
      override suspend fun load() {
        steps += "load"
      }

      override suspend fun showReadme() {
        steps += "readme"
      }

      override suspend fun showImageSearchRefused() {
        steps += "refused"
      }

      override fun findDuplicate() = duplicate.also { steps += "check" }

      override suspend fun showDuplicate(name: String) {
        steps += "duplicate $name"
      }

      override suspend fun askName(
        check: suspend (input: String, withProgress: Boolean) -> QuickSearchNameError?
      ) {
        steps += "ask"
        for (input in inputs) {
          val rejected = check(input, true)
          steps += "dialog $input: ${rejected ?: "closed"}"
          if (rejected == null) return
        }
        throw CancellationException("dismissed")
      }

      override fun name(input: String, withProgress: Boolean) =
        problems[input].also { steps += "name $input $withProgress" }

      override suspend fun insert() {
        steps += "insert"
      }

      override fun append() {
        steps += "append"
      }

      override fun rememberSaveProgress(withProgress: Boolean) {
        steps += "remember $withProgress"
      }

      override suspend fun confirmDelete(item: String) = confirmed.also { steps += "confirm $item" }

      override suspend fun delete(item: String) {
        steps += "delete $item"
      }

      override fun renumber(index: Int) {
        steps += "renumber $index"
      }

      override fun remove(index: Int) {
        steps += "remove $index"
      }

      override fun openList(item: String) {
        steps += "open $item"
      }

      override fun replaceList(item: String) {
        steps += "replace $item"
      }

      override fun refreshList() {
        steps += "refresh"
      }

      override fun showFab() {
        steps += "fab"
      }

      override fun closeSheet() {
        steps += "close"
      }

      override fun saveOrder(rows: List<String>) {
        steps += "save $rows"
      }
    }

  /** Runs [block] with a controller whose taps start in this blocking scope. */
  private fun withController(
    block: suspend CoroutineScope.(QuickSearchesController<String>) -> Unit
  ) =
    runBlocking(Dispatchers.Unconfined) {
      block(QuickSearchesController(sheet, this, QuickSearchesWire::nativeCall))
    }

  @Test
  fun theSheetLoadsAndExplainsItsQuickSearches() {
    withController {
      it.sheetShown()
      it.readmeTapped()
    }
    assertEquals(listOf("load", "readme"), steps)
  }

  @Test
  fun anImageSearchIsRefusedBeforeAnyCheck() {
    withController { it.addTapped(mode = 4) }
    assertEquals(listOf("refused"), steps)
  }

  @Test
  fun aDuplicateIsNamedInsteadOfAdded() {
    duplicate = "Home@3000002"
    withController { it.addTapped(mode = 0) }
    assertEquals(listOf("check", "duplicate Home@3000002"), steps)
  }

  @Test
  fun anAcceptedNameGoesToTheDatabaseBeforeTheSheet() {
    withController { it.addTapped(mode = 0) }
    assertEquals(
      listOf(
        "check",
        "ask",
        "name Saved true",
        "insert",
        "append",
        "remember true",
        "dialog Saved: closed",
      ),
      steps,
    )
  }

  @Test
  fun rejectedNamesKeepTheDialogOpen() {
    inputs = listOf("", "Alpha", "Beta")
    problems = mapOf("" to QuickSearchNameError.EMPTY, "Alpha" to QuickSearchNameError.DUPLICATE)
    withController { it.addTapped(mode = 0) }
    assertEquals(
      listOf(
        "check",
        "ask",
        "name  true",
        "dialog : EMPTY",
        "name Alpha true",
        "dialog Alpha: DUPLICATE",
        "name Beta true",
        "insert",
        "append",
        "remember true",
        "dialog Beta: closed",
      ),
      steps,
    )
  }

  @Test
  fun aDismissedDialogAddsNothing() {
    inputs = emptyList()
    withController { it.addTapped(mode = 0) }
    assertEquals(listOf("check", "ask"), steps)
  }

  @Test
  fun aConfirmedDeleteLeavesTheDatabaseThenTheSheet() {
    var index = 1
    withController { it.deleteSwiped("Beta", { index }, { steps += "reset" }) }
    index = 0
    confirmed = false
    withController { it.deleteSwiped("Alpha", { index }, { steps += "reset" }) }
    assertEquals(
      listOf(
        "confirm Beta",
        "delete Beta",
        "renumber 1",
        "remove 1",
        "confirm Alpha",
        "reset",
      ),
      steps,
    )
  }

  @Test
  fun aTapLoadsTheQuickSearchOrOpensAnotherListOnWhatsHot() {
    withController {
      it.quickSearchTapped("Alpha", mode = 0)
      it.quickSearchTapped("Beta", mode = 3)
    }
    assertEquals(
      listOf("replace Alpha", "refresh", "fab", "close", "open Beta", "close"),
      steps,
    )
  }

  @Test
  fun onlyADragThatMovedRowsSavesThem() {
    withController {
      it.dragStopped(emptyList())
      it.dragStopped(listOf("Beta", "Alpha"))
    }
    assertEquals(listOf("save [Beta, Alpha]"), steps)
  }

  @Test
  fun aFailingStepReachesTheCaller() {
    val failing =
      object : QuickSearchSheet<String> by sheet {
        override suspend fun load() = throw IllegalStateException("no database")
      }
    assertFailsWith<IllegalStateException> {
      runBlocking {
        QuickSearchesController(failing, this, QuickSearchesWire::nativeCall).sheetShown()
      }
    }
  }
}
