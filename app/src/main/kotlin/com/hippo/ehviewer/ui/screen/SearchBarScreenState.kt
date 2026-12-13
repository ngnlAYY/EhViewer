package com.hippo.ehviewer.ui.screen

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.screen.LoadedTag
import com.hippo.ehviewer.bridge.screen.ProvidedSuggestion
import com.hippo.ehviewer.bridge.screen.SearchBarAction
import com.hippo.ehviewer.bridge.screen.SearchBarCall
import com.hippo.ehviewer.bridge.screen.SearchBarEffect
import com.hippo.ehviewer.bridge.screen.SearchBarEffectKind
import com.hippo.ehviewer.bridge.screen.SearchBarPlan
import com.hippo.ehviewer.bridge.screen.SearchBarRequest
import com.hippo.ehviewer.bridge.screen.nativeSearchBar
import com.hippo.ehviewer.bridge.screen.planSearchBar
import com.hippo.ehviewer.bridge.storage.SearchHistory
import com.hippo.ehviewer.client.EhTagDatabase
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch

/** The library call the search bar's state goes through; tests provide a wire table. */
internal val LocalSearchBarCall = staticCompositionLocalOf<SearchBarCall> { nativeSearchBar }

/** The stores the search bar reads and writes; tests provide fakes. */
internal interface SearchBarSources {
  /**
   * Up to [limit] recorded searches that start with [prefix], newest first; recent ones if blank.
   */
  suspend fun history(prefix: String, limit: Int): List<String>

  /** The tag index's suggestions for [term]. */
  suspend fun tags(term: String): List<LoadedTag>

  /** Records the search [query]. */
  suspend fun record(query: String)

  /** Deletes the recorded search [query]. */
  suspend fun delete(query: String)
}

/** The app's stores: [SearchHistory] and [EhTagDatabase], which reads [context]'s resources. */
internal class AppSearchBarSources(private val context: Context) : SearchBarSources {
  override suspend fun history(prefix: String, limit: Int) =
    SearchHistory.suggestions(prefix, limit)

  override suspend fun tags(term: String) =
    with(context) { EhTagDatabase.suggestion(term, Settings.showTagTranslations.value) }
      .map { LoadedTag(it.tag, it.hint) }

  override suspend fun record(query: String) = SearchHistory.record(query)

  override suspend fun delete(query: String) = SearchHistory.delete(query)
}

/**
 * The search bar's state, owned by Rust (`eh_domain::screen::search_bar`): the opaque bytes it
 * returned last and the view they render. Like the original's suggestions, it lives in `remember`.
 */
@Stable
internal class SearchBarModel
private constructor(
  private val call: SearchBarCall,
  plan: SearchBarPlan,
) {
  private var state = plan.state

  var view by mutableStateOf(plan.view)
    private set

  /**
   * Sends [action] with the fields it reads and returns the effects to run, in order. Loads run in
   * the screen's collector and deletions in its IO scope, so sends take turns.
   */
  @Synchronized
  fun send(
    action: SearchBarAction,
    text: String? = null,
    row: Int? = null,
    provided: List<ProvidedSuggestion> = emptyList(),
    history: List<String> = emptyList(),
    tags: List<LoadedTag> = emptyList(),
  ): List<SearchBarEffect> {
    val plan =
      planSearchBar(
        SearchBarRequest(
          state = state,
          action = action,
          text = text,
          row = row,
          provided = provided,
          history = history,
          tags = tags,
        ),
        call,
      )
    state = plan.state
    view = plan.view
    return plan.effects
  }

  companion object {
    fun start(call: SearchBarCall, localSearch: Boolean) =
      SearchBarModel(
        call,
        planSearchBar(
          SearchBarRequest(action = SearchBarAction.START, localSearch = localSearch),
          call,
        ),
      )
  }
}

/**
 * The search bar's state, kept for as long as the bar stays, as the original's suggestions were.
 */
@Composable
internal fun rememberSearchBarModel(localSearch: Boolean): SearchBarModel {
  val call = LocalSearchBarCall.current
  return remember { SearchBarModel.start(call, localSearch) }
}

/**
 * Runs the effects Rust returns for the search bar. It decides nothing: it reports what happened,
 * keeps the embedding screen's suggestion objects, which rows name by index, and runs each effect's
 * Android part.
 *
 * @param io The original's IO scope, where searches are recorded and deletions run.
 * @param provider The embedding screen's current suggestion provider.
 * @param setText Puts its text in the field, the cursor at the end.
 * @param collapse Collapses the bar.
 * @param apply Applies its search.
 * @param confirmDelete Asks whether to delete its recorded search; throws a cancellation if not.
 */
internal class SearchBarController(
  private val model: SearchBarModel,
  private val sources: SearchBarSources,
  private val io: CoroutineScope,
  private val provider: () -> SuggestionProvider?,
  private val setText: (String) -> Unit,
  private val collapse: () -> Unit,
  private val apply: (String) -> Unit,
  private val confirmDelete: suspend (String) -> Unit,
) {
  @Volatile private var provided: List<Suggestion> = emptyList()

  /** The expanded bar's text changed; a newer text cancels the load it starts. */
  suspend fun textChanged(text: String) = run(model.send(SearchBarAction.TEXT_CHANGED, text = text))

  /** The suggestion at [row] was tapped while the field held [text]. */
  fun suggestionTapped(row: Int, text: String) =
    dispatch(model.send(SearchBarAction.SUGGESTION_TAPPED, text = text, row = row))

  fun searchSubmitted(text: String) =
    dispatch(model.send(SearchBarAction.SEARCH_SUBMITTED, text = text))

  fun deleteTapped(row: Int) = dispatch(model.send(SearchBarAction.DELETE_TAPPED, row = row))

  /** Runs [effects] in [io], on this thread until one waits, as the original's taps did. */
  private fun dispatch(effects: List<SearchBarEffect>) {
    if (effects.isNotEmpty()) {
      io.launch(start = CoroutineStart.UNDISPATCHED) { run(effects) }
    }
  }

  private suspend fun run(effects: List<SearchBarEffect>, loaded: List<Suggestion>? = null) {
    for (effect in effects) {
      when (effect.kind) {
        SearchBarEffectKind.LOAD_SUGGESTIONS ->
          load(checkNotNull(effect.text), checkNotNull(effect.limit), effect.term)
        SearchBarEffectKind.KEEP_PROVIDED -> provided = checkNotNull(loaded)
        SearchBarEffectKind.RUN_PROVIDED -> provided[checkNotNull(effect.index)].onClick()
        SearchBarEffectKind.SET_TEXT -> setText(checkNotNull(effect.text))
        SearchBarEffectKind.COLLAPSE -> collapse()
        SearchBarEffectKind.RECORD_SEARCH -> {
          // The original recorded without waiting, and applied the search at once.
          val query = checkNotNull(effect.text)
          io.launch { sources.record(query) }
        }
        SearchBarEffectKind.APPLY_SEARCH -> apply(checkNotNull(effect.text))
        SearchBarEffectKind.CONFIRM_DELETE -> {
          val query = checkNotNull(effect.text)
          confirmDelete(query)
          run(model.send(SearchBarAction.DELETE_CONFIRMED, text = query))
        }
        SearchBarEffectKind.DELETE_KEYWORD -> sources.delete(checkNotNull(effect.text))
      }
    }
  }

  /** Loads in the original's order: the embedding screen's, the recorded searches, the tags. */
  private suspend fun load(text: String, limit: Int, term: String?) {
    val loaded = provider()?.providerSuggestions(text).orEmpty()
    val history = sources.history(text, limit)
    val tags = term?.let { sources.tags(it) }.orEmpty()
    run(
      model.send(
        SearchBarAction.SUGGESTIONS_LOADED,
        text = text,
        provided =
          loaded.map { ProvidedSuggestion(it.keyword, it.hint, it.canDelete, it.canOpenDirectly) },
        history = history,
        tags = tags,
      ),
      loaded,
    )
  }
}
