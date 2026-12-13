package com.hippo.ehviewer.ui.settings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import com.ehviewer.core.database.model.Filter
import com.ehviewer.core.database.model.FilterMode
import com.hippo.ehviewer.bridge.screen.FilterScreenAction
import com.hippo.ehviewer.bridge.screen.FilterScreenCall
import com.hippo.ehviewer.bridge.screen.FilterScreenEffect
import com.hippo.ehviewer.bridge.screen.FilterScreenMode
import com.hippo.ehviewer.bridge.screen.FilterScreenPlan
import com.hippo.ehviewer.bridge.screen.FilterScreenRequest
import com.hippo.ehviewer.bridge.screen.StoredFilter
import com.hippo.ehviewer.bridge.screen.nativeFilterScreen
import com.hippo.ehviewer.bridge.screen.planFilterScreen
import com.hippo.ehviewer.client.EhFilter
import com.hippo.ehviewer.client.EhFilter.forget
import com.hippo.ehviewer.client.EhFilter.remember
import com.hippo.ehviewer.client.EhFilter.trigger
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The library call the screen's state goes through; tests provide a wire table. */
internal val LocalFilterScreenCall =
  staticCompositionLocalOf<FilterScreenCall> { nativeFilterScreen }

/** The filter store the screen runs; tests provide fakes. */
internal interface FilterStore {
  /** The store's filters, in its order. */
  suspend fun load(): List<Filter>

  /** Stores [filter] and gives it an id; `false` when the store already holds its mode and text. */
  suspend fun remember(filter: Filter): Boolean

  /** Flips [filter] and stores it. */
  suspend fun trigger(filter: Filter)

  /** Deletes [filter] from the store. */
  suspend fun forget(filter: Filter)
}

/**
 * The app's store: [EhFilter], which runs each step on its own thread and keeps the filters
 * galleries are filtered with. A step goes on when the screen leaves; only the wait for it stops.
 */
internal object AppFilterStore : FilterStore {
  override suspend fun load() =
    withContext(EhFilter.coroutineContext) { EhFilter.filters.await().toList() }

  override suspend fun remember(filter: Filter) =
    CompletableDeferred<Boolean>().also { done -> filter.remember { done.complete(it) } }.await()

  override suspend fun trigger(filter: Filter) =
    CompletableDeferred<Unit>().also { done -> filter.trigger { done.complete(it) } }.await()

  override suspend fun forget(filter: Filter) =
    CompletableDeferred<Unit>().also { done -> filter.forget { done.complete(it) } }.await()
}

/** The store the screen runs; tests provide fakes. */
internal val LocalFilterStore = staticCompositionLocalOf<FilterStore> { AppFilterStore }

/** The dialogs the screen shows. */
internal interface FilterScreenDialogs {
  /**
   * Shows the add dialog, which sends each submission to [submit], until the user dismisses it; it
   * then throws a cancellation. The caller cancels it to close it.
   */
  suspend fun add(submit: (FilterMode, String) -> Unit): Nothing

  /** Asks whether to delete the filter that matches [text]; throws a cancellation if not. */
  suspend fun confirmDelete(text: String)
}

/**
 * The screen's state, owned by Rust (`eh_domain::screen::filter`): the opaque bytes it returned
 * last and the view they render. Like the original's values, it lives in `remember`.
 */
@Stable
internal class FilterScreenModel
private constructor(
  private val call: FilterScreenCall,
  plan: FilterScreenPlan,
) {
  private var state = plan.state

  var view by mutableStateOf(plan.view)
    private set

  /** Sends [action] with the fields it reads and returns the effects to run, in order. */
  fun send(
    action: FilterScreenAction,
    filters: List<StoredFilter> = emptyList(),
    mode: FilterMode? = null,
    text: String? = null,
    id: Long? = null,
    enable: Boolean = false,
  ): List<FilterScreenEffect> {
    val plan =
      planFilterScreen(
        FilterScreenRequest(
          state = state,
          action = action,
          filters = filters,
          mode = mode?.let(FilterScreenMode::of),
          text = text,
          textBlank = text?.isBlank() == true,
          id = id,
          enable = enable,
        ),
        call,
      )
    state = plan.state
    view = plan.view
    return plan.effects
  }

  companion object {
    fun start(call: FilterScreenCall) =
      FilterScreenModel(
        call,
        planFilterScreen(FilterScreenRequest(action = FilterScreenAction.START), call),
      )
  }
}

/** The screen's state, kept for as long as the screen stays, as the original's was. */
@Composable
internal fun rememberFilterScreenModel(): FilterScreenModel {
  val call = LocalFilterScreenCall.current
  return remember { FilterScreenModel.start(call) }
}

/**
 * Runs the effects Rust returns for the filter screen. It decides nothing: it reports what
 * happened, keeps the store's filter objects by id, which the store's steps act on, and runs the
 * steps in [scope], the screen's.
 */
internal class FilterController(
  private val model: FilterScreenModel,
  private val store: FilterStore,
  private val dialogs: FilterScreenDialogs,
  private val scope: CoroutineScope,
) {
  private val filters = HashMap<Long, Filter>()
  private var addDialog: Job? = null

  /** The screen's `LaunchedEffect` started. */
  suspend fun launched() = run(model.send(FilterScreenAction.LAUNCHED))

  fun addTapped() = dispatch(model.send(FilterScreenAction.ADD_TAPPED))

  fun addSubmitted(mode: FilterMode, text: String) =
    dispatch(
      model.send(FilterScreenAction.ADD_SUBMITTED, mode = mode, text = text),
      draft = Filter(mode, text),
    )

  fun toggleTapped(id: Long) =
    dispatch(model.send(FilterScreenAction.TOGGLE_TAPPED, id = id), target = id)

  fun deleteTapped(id: Long) =
    dispatch(model.send(FilterScreenAction.DELETE_TAPPED, id = id), target = id)

  private fun dispatch(
    effects: List<FilterScreenEffect>,
    target: Long? = null,
    draft: Filter? = null,
  ) {
    if (effects.isNotEmpty()) {
      scope.launch(start = CoroutineStart.UNDISPATCHED) { run(effects, target, draft) }
    }
  }

  private suspend fun run(
    effects: List<FilterScreenEffect>,
    target: Long? = null,
    draft: Filter? = null,
  ) {
    for (effect in effects) {
      when (effect) {
        FilterScreenEffect.LOAD_FILTERS -> {
          val stored =
            store.load().map { filter ->
              val id = requireNotNull(filter.id)
              filters[id] = filter
              StoredFilter(id, FilterScreenMode.of(filter.mode), filter.text, filter.enable)
            }
          run(model.send(FilterScreenAction.FILTERS_LOADED, filters = stored))
        }
        FilterScreenEffect.OPEN_ADD_DIALOG -> openAddDialog()
        FilterScreenEffect.REMEMBER_FILTER -> {
          val filter = checkNotNull(draft)
          val id = if (store.remember(filter)) requireNotNull(filter.id) else null
          id?.let { filters[it] = filter }
          run(model.send(FilterScreenAction.FILTER_REMEMBERED, id = id))
        }
        FilterScreenEffect.CLOSE_ADD_DIALOG ->
          addDialog?.let {
            addDialog = null
            it.cancel()
          }
        FilterScreenEffect.TRIGGER_FILTER -> {
          val filter = filters.getValue(checkNotNull(target))
          store.trigger(filter)
          run(model.send(FilterScreenAction.FILTER_TRIGGERED, id = target, enable = filter.enable))
        }
        FilterScreenEffect.CONFIRM_DELETE -> {
          dialogs.confirmDelete(filters.getValue(checkNotNull(target)).text)
          run(model.send(FilterScreenAction.DELETE_CONFIRMED, id = target), target)
        }
        FilterScreenEffect.FORGET_FILTER -> {
          store.forget(filters.getValue(checkNotNull(target)))
          filters.remove(target)
          run(model.send(FilterScreenAction.FILTER_FORGOTTEN, id = target))
        }
      }
    }
  }

  private fun openAddDialog() {
    addDialog =
      scope.launch(start = CoroutineStart.UNDISPATCHED) {
        val dialog = coroutineContext[Job]
        try {
          dialogs.add(::addSubmitted)
        } finally {
          // Rust closed it, or the screen left; otherwise the user dismissed it.
          if (addDialog === dialog && isActive) {
            addDialog = null
            model.send(FilterScreenAction.ADD_DISMISSED)
          }
        }
      }
  }
}
