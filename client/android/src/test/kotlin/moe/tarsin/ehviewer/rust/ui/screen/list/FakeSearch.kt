package moe.tarsin.ehviewer.rust.ui.screen.list

import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextInput
import kotlin.test.assertTrue
import kotlinx.coroutines.flow.MutableStateFlow
import moe.tarsin.ehviewer.rust.ui.component.search.SEARCH_IMAGE_TAG
import moe.tarsin.ehviewer.rust.ui.component.search.suggestionDeleteTag
import moe.tarsin.ehviewer.rust.ui.component.search.suggestionTag
import moe.tarsin.ehviewer.rust.ui.viewOf
import uniffi.ehviewer.AccountSnapshot
import uniffi.ehviewer.AdvancedChoice
import uniffi.ehviewer.AdvancedOption
import uniffi.ehviewer.CategoryChoice
import uniffi.ehviewer.EntryAccountInterface
import uniffi.ehviewer.EntryActionsInterface
import uniffi.ehviewer.EntrySearchInterface
import uniffi.ehviewer.GalleryAction
import uniffi.ehviewer.ImageSearchScreenInterface
import uniffi.ehviewer.ImageSearchSnapshot
import uniffi.ehviewer.ListSearchInterface
import uniffi.ehviewer.ListSearchSnapshot
import uniffi.ehviewer.MenuChoice
import uniffi.ehviewer.QuickChoice
import uniffi.ehviewer.QuickSnapshot
import uniffi.ehviewer.SearchBarSnapshot
import uniffi.ehviewer.SearchDialog
import uniffi.ehviewer.SearchFilterSnapshot
import uniffi.ehviewer.SuggestionRow

/**
 * Drives the search field behind a screen's [title]: expands it, searches by image, picks and
 * deletes the first suggestion and submits [word]. [calls] records the inputs, [expandedRecord]
 * among them for the expansion, and [expand] shows the field expanded.
 */
internal fun searchFromTitle(
  composeRule: ComposeTestRule,
  title: String,
  expandedRecord: String,
  calls: List<String>,
  expand: () -> Unit,
  word: String,
) {
  composeRule.onNodeWithText(title).performClick()
  assertTrue(expandedRecord in calls)
  expand()
  composeRule.waitForIdle()
  composeRule.onNodeWithTag(SEARCH_IMAGE_TAG).performClick()
  assertTrue("image-search" in calls)
  composeRule.onNodeWithTag(suggestionTag(0)).performClick()
  composeRule.onNodeWithTag(suggestionDeleteTag(0)).performClick()
  assertTrue("suggestion:0" in calls)
  assertTrue("delete-suggestion:0" in calls)
  composeRule.onNode(hasSetTextAction()).performTextInput(word)
  composeRule.onNode(hasSetTextAction()).performImeAction()
  assertTrue("submit:$word" in calls)
}

/** The ten categories of the filter, with the names the fake gives them. */
private val Categories =
  listOf(
    2 to "DOUJINSHI",
    4 to "MANGA",
    8 to "ARTIST CG",
    16 to "GAME CG",
    512 to "WESTERN",
    256 to "NON-H",
    32 to "IMAGE SET",
    64 to "COSPLAY",
    128 to "ASIAN PORN",
    1 to "MISC",
  )

/** A search of a signed-in account with nothing typed, every part settled. */
fun fakeSearch(
  expanded: Boolean = false,
  text: String = "",
  suggestions: List<SuggestionRow> = emptyList(),
  quick: List<QuickChoice> = emptyList(),
  quickTip: Boolean = false,
  dialog: SearchDialog? = null,
  notice: String? = null,
  account: AccountSnapshot = AccountSnapshot(true, null, null, null),
  selected: Set<Int> = Categories.map { it.first }.toSet(),
  pages: String = "Pages",
) =
  ListSearchSnapshot(
    bar =
      SearchBarSnapshot(
        expanded = expanded,
        text = text,
        suggestions = suggestions,
        quickSearchText = "Quick search",
      ),
    filter =
      SearchFilterSnapshot(
        categories =
          Categories.map { (bit, label) -> CategoryChoice(bit, label, bit in selected) }
            .sortedBy { !it.selected },
        languages = MenuChoice("Language", listOf("Any", "english", "chinese", "japanese"), 0u),
        ratings = MenuChoice("Minimum Rating", listOf("Any", "2 stars", "3 stars"), 0u),
        pagesText = pages,
        pagesSelected = pages != "Pages",
        advanced =
          listOf(
            AdvancedChoice(AdvancedOption.SHOW_EXPUNGED, "Expunged", false),
            AdvancedChoice(AdvancedOption.ONLY_WITH_TORRENTS, "Has Torrent", false),
            AdvancedChoice(
              AdvancedOption.DISABLE_LANGUAGE_FILTER,
              "Disable default filters for:Language",
              false,
            ),
          ),
      ),
    quick =
      QuickSnapshot(
        title = "Quick search",
        helpText = "README",
        addText = "Add",
        addEnabled = true,
        rows = quick,
        emptyTip = if (quickTip) "Add quick searches here" else null,
      ),
    dialog = dialog,
    notice = notice,
    account = account,
  )

/** The search field's inputs, recorded in [calls]; [prefix] starts the names of the field's own. */
class FakeEntrySearch(
  private val calls: MutableList<String>,
  private val prefix: String = "",
  private val expand: (Boolean) -> Unit = {},
) : EntrySearchInterface {
  override fun setExpanded(expanded: Boolean) {
    calls += "${prefix}expanded:$expanded"
    expand(expanded)
  }

  override fun setText(text: String) {
    calls += "${prefix}text:$text"
  }

  override fun submit(text: String) {
    calls += "submit:$text"
  }

  override fun tapSuggestion(row: UInt) {
    calls += "suggestion:$row"
  }

  override fun deleteSuggestion(row: UInt) {
    calls += "delete-suggestion:$row"
  }

  override fun answerDelete(confirmed: Boolean) {
    calls += "search-delete:$confirmed"
  }

  override fun openImageSearch() {
    calls += "image-search"
  }
}

/** The action sheet's inputs, recorded in [calls]; [notice] names the dismissal of its message. */
class FakeEntryActions(
  private val calls: MutableList<String>,
  private val notice: String = "dismiss-notice",
) : EntryActionsInterface {
  override fun pick(action: GalleryAction) {
    calls += "action:$action"
  }

  override fun pickDownloadLabel(row: UInt, remember: Boolean) {
    calls += "download-label:$row:$remember"
  }

  override fun pickFavoriteSlot(row: UInt, note: String) {
    calls += "favorite-slot:$row:$note"
  }

  override fun confirmRemove(files: Boolean) {
    calls += "remove:$files"
  }

  override fun pickMoveLabel(row: UInt) {
    calls += "move:$row"
  }

  override fun dismiss() {
    calls += "dismiss-sheet"
  }

  override fun dismissNotice() {
    calls += notice
  }
}

/** The account's inputs, recorded in [calls] under the given names. */
class FakeEntryAccount(
  private val calls: MutableList<String>,
  private val reset: String = "reset",
  private val dialog: String = "dismiss-account",
) : EntryAccountInterface {
  override fun tapped() {
    calls += "account"
  }

  override fun signInConfirmed() {
    calls += "sign-in"
  }

  override fun resetLimits() {
    calls += reset
  }

  override fun dismissDialog() {
    calls += dialog
  }

  override fun dismissNotice() {
    calls += "dismiss-account-notice"
  }
}

/** A list search whose snapshot a test sets and whose inputs it records, its field's too. */
class FakeSearchSurface(initial: ListSearchSnapshot? = fakeSearch()) : ListSearchInterface {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()
  val view = viewOf<ListSearchInterface, ListSearchSnapshot>(this, state)
  val bar =
    FakeEntrySearch(calls) { expanded ->
      state.value = state.value?.let { it.copy(bar = it.bar.copy(expanded = expanded)) }
    }
  val account = FakeEntryAccount(calls)

  override fun snapshot() = state.value

  override fun toggleCategory(category: Int) {
    calls += "category:$category"
  }

  override fun setLanguage(language: Int) {
    calls += "language:$language"
  }

  override fun setRating(index: Int) {
    calls += "rating:$index"
  }

  override fun toggleAdvanced(option: AdvancedOption) {
    calls += "advanced:$option"
  }

  override fun openPageRange() {
    calls += "page-range"
  }

  override fun editPageRange(from: Int, to: Int) {
    calls += "edit-range:$from:$to"
  }

  override fun submitPageRange() {
    calls += "submit-range"
  }

  override fun quickSheetShown() {
    calls += "quick-shown"
  }

  override fun quickHelp() {
    calls += "quick-help"
  }

  override fun quickAdd(firstVisible: UInt) {
    calls += "quick-add:$firstVisible"
  }

  override fun submitQuickName(input: String, saveProgress: Boolean) {
    calls += "quick-name:$input:$saveProgress"
  }

  override fun quickSwiped(index: UInt) {
    calls += "quick-swiped:$index"
  }

  override fun answerQuickDelete(confirmed: Boolean) {
    calls += "quick-delete:$confirmed"
  }

  override fun quickTapped(index: UInt) {
    calls += "quick-tapped:$index"
  }

  override fun quickMoved(from: UInt, to: UInt) {
    calls += "quick-moved:$from:$to"
  }

  override fun cancelDialog() {
    calls += "cancel"
  }

  override fun dismissNotice() {
    calls += "dismiss-notice"
  }
}

/** An image search whose snapshot a test sets and whose inputs it records. */
class FakeImageSearchSurface(
  initial: ImageSearchSnapshot? = ImageSearchSnapshot("Image Search", null, "Select image", null)
) : ImageSearchScreenInterface {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()
  val view = viewOf<ImageSearchScreenInterface, ImageSearchSnapshot>(this, state)

  override fun snapshot() = state.value

  override fun selectImage() {
    calls += "select"
  }

  override fun search() {
    calls += "search"
  }

  override fun dismissNotice() {
    calls += "dismiss-notice"
  }
}
