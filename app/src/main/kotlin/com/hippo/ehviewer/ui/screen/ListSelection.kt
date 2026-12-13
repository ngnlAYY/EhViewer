package com.hippo.ehviewer.ui.screen

import androidx.compose.runtime.mutableStateMapOf
import com.ehviewer.core.ui.util.takeAndClear
import com.hippo.ehviewer.bridge.screen.ListSelectionCall
import com.hippo.ehviewer.bridge.screen.SelectionAction
import com.hippo.ehviewer.bridge.screen.SelectionEffect
import com.hippo.ehviewer.bridge.screen.SelectionRequest
import com.hippo.ehviewer.bridge.screen.nativeListSelection
import com.hippo.ehviewer.bridge.screen.planListSelection

/**
 * How a list shows while items are selected, or not: the action button shows with its menu open and
 * stays open on a tap elsewhere ([pinMenu]), the menu offers what acts on the selection in place of
 * the list's own actions ([selectionActions]) and the drawer cannot be swiped open ([lockDrawer]).
 */
internal class SelectionLook(
  val pinMenu: Boolean,
  val selectionActions: Boolean,
  val lockDrawer: Boolean,
)

/**
 * How a list shows while [selecting] or not. Rust decides (`eh_domain::screen::list_selection`).
 */
internal fun planSelectionLook(
  selecting: Boolean,
  call: ListSelectionCall = nativeListSelection,
): SelectionLook {
  val request = SelectionRequest(action = SelectionAction.SELECTION_SHOWN, selecting = selecting)
  val effects = planListSelection(request, call)
  val selectionActions = SelectionEffect.OFFER_SELECTION_ACTIONS in effects
  require(selectionActions != (SelectionEffect.OFFER_LIST_ACTIONS in effects)) {
    "Expected one set of actions"
  }
  return SelectionLook(
    pinMenu = SelectionEffect.PIN_MENU in effects,
    selectionActions = selectionActions,
    lockDrawer = SelectionEffect.LOCK_DRAWER in effects,
  )
}

/**
 * The items selected on a list, by [key]. Rust decides what a tap, a long press, select all and the
 * main action button do to the selection (`eh_domain::screen::list_selection`); this class runs
 * each effect and decides nothing.
 */
internal class ListSelection<T : Any>(
  private val key: (T) -> Long,
  private val call: ListSelectionCall = nativeListSelection,
) {
  private val checked = mutableStateMapOf<Long, T>()

  /** Whether any item is selected. */
  val selecting: Boolean
    get() = checked.isNotEmpty()

  operator fun contains(item: T) = key(item) in checked

  /** [item] was tapped; [open] opens it. */
  fun tapped(item: T, open: () -> Unit) {
    val selecting = selecting
    val request =
      SelectionRequest(
        action = SelectionAction.ITEM_TAPPED,
        selecting = selecting,
        checked = selecting && item in this,
      )
    run(request, item = item, open = open)
  }

  /** [item] was long-pressed. */
  fun longPressed(item: T) =
    run(SelectionRequest(action = SelectionAction.ITEM_LONG_PRESSED), item = item)

  /** The select-all button; [loaded] are the items the list has loaded. */
  fun selectAllTapped(loaded: List<T>) =
    run(SelectionRequest(action = SelectionAction.SELECT_ALL_TAPPED), loaded = loaded)

  /**
   * The main action button opened its menu or closed it ([expanded]), which [setExpanded] keeps.
   */
  fun menuToggled(expanded: Boolean, setExpanded: (Boolean) -> Unit) =
    run(
      SelectionRequest(action = SelectionAction.MENU_TOGGLED, expanded = expanded),
      setExpanded = setExpanded,
    )

  /** Takes the selected items, leaving none selected. */
  fun take(): List<T> = checked.takeAndClear().toList()

  /** Clears the selection. */
  fun clear() = checked.clear()

  private fun run(
    request: SelectionRequest,
    item: T? = null,
    loaded: List<T> = emptyList(),
    open: () -> Unit = {},
    setExpanded: (Boolean) -> Unit = {},
  ) {
    for (effect in planListSelection(request, call)) {
      when (effect) {
        SelectionEffect.CHECK_ITEM -> checkNotNull(item).let { checked[key(it)] = it }
        SelectionEffect.UNCHECK_ITEM -> checked.remove(key(checkNotNull(item)))
        SelectionEffect.OPEN_ITEM -> open()
        SelectionEffect.CHECK_LOADED -> checked.putAll(loaded.associateBy(key))
        SelectionEffect.OPEN_MENU -> setExpanded(true)
        SelectionEffect.CLOSE_MENU -> setExpanded(false)
        SelectionEffect.CLEAR_SELECTION -> checked.clear()
        else -> error("$effect is not a step")
      }
    }
  }
}
