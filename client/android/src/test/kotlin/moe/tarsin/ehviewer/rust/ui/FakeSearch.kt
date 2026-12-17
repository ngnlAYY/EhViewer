package moe.tarsin.ehviewer.rust.ui

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import moe.tarsin.ehviewer.rust.ui.screen.ImageSearchSurface
import moe.tarsin.ehviewer.rust.ui.screen.ListSearchSurface
import uniffi.ehviewer.AccountSnapshot
import uniffi.ehviewer.AdvancedChoice
import uniffi.ehviewer.AdvancedOption
import uniffi.ehviewer.CategoryChoice
import uniffi.ehviewer.ImageSearchSnapshot
import uniffi.ehviewer.ListSearchSnapshot
import uniffi.ehviewer.MenuChoice
import uniffi.ehviewer.QuickChoice
import uniffi.ehviewer.QuickSnapshot
import uniffi.ehviewer.SearchBarSnapshot
import uniffi.ehviewer.SearchDialog
import uniffi.ehviewer.SearchFilterSnapshot
import uniffi.ehviewer.SuggestionRow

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
        imageSearchOffered = text.isEmpty(),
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

/** A surface whose snapshot a test sets and whose inputs it records. */
class FakeSearchSurface(initial: ListSearchSnapshot? = fakeSearch()) : ListSearchSurface {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()

  override val snapshot: Flow<ListSearchSnapshot?>
    get() = state

  override fun setExpanded(expanded: Boolean) {
    calls += "expanded:$expanded"
    state.value = state.value?.let { it.copy(bar = it.bar.copy(expanded = expanded)) }
  }

  override fun textChanged(text: String) {
    calls += "text:$text"
  }

  override fun submit(text: String) {
    calls += "submit:$text"
  }

  override fun tapSuggestion(row: Int) {
    calls += "suggestion:$row"
  }

  override fun deleteSuggestion(row: Int) {
    calls += "delete-suggestion:$row"
  }

  override fun answerSearchDelete(confirmed: Boolean) {
    calls += "search-delete:$confirmed"
  }

  override fun openImageSearch() {
    calls += "image-search"
  }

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

  override fun quickAdd(firstVisible: Int) {
    calls += "quick-add:$firstVisible"
  }

  override fun submitQuickName(input: String, saveProgress: Boolean) {
    calls += "quick-name:$input:$saveProgress"
  }

  override fun quickSwiped(index: Int) {
    calls += "quick-swiped:$index"
  }

  override fun answerQuickDelete(confirmed: Boolean) {
    calls += "quick-delete:$confirmed"
  }

  override fun quickTapped(index: Int) {
    calls += "quick-tapped:$index"
  }

  override fun quickMoved(from: Int, to: Int) {
    calls += "quick-moved:$from:$to"
  }

  override fun cancelDialog() {
    calls += "cancel"
  }

  override fun dismissNotice() {
    calls += "dismiss-notice"
  }

  override fun accountTapped() {
    calls += "account"
  }

  override fun signInConfirmed() {
    calls += "sign-in"
  }

  override fun resetLimits() {
    calls += "reset"
  }

  override fun dismissAccountDialog() {
    calls += "dismiss-account"
  }

  override fun dismissAccountNotice() {
    calls += "dismiss-account-notice"
  }
}

/** An image search surface whose snapshot a test sets and whose inputs it records. */
class FakeImageSearchSurface(
  initial: ImageSearchSnapshot? =
    ImageSearchSnapshot("Image Search", null, "Select image", false, null)
) : ImageSearchSurface {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()

  override val snapshot: Flow<ImageSearchSnapshot?>
    get() = state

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
