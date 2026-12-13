package com.hippo.ehviewer.ui.screen

import com.hippo.ehviewer.bridge.screen.ListSelectionWire
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** [ListSelection] and [planSelectionLook] against Rust's recorded answers. */
class ListSelectionTest {
  private class Item(val id: Long)

  private val call = ListSelectionWire::nativeCall

  private val first = Item(1)
  private val second = Item(2)

  private val selection = ListSelection<Item>(key = Item::id, call = call)

  private val opened = mutableListOf<Long>()

  private fun tap(item: Item) = selection.tapped(item) { opened += item.id }

  @Test
  fun aTapOpensAnItemUntilALongPressSelectsOne() {
    tap(first)
    assertEquals(listOf(1L), opened)
    assertFalse(selection.selecting)
    selection.longPressed(first)
    assertTrue(selection.selecting)
    assertTrue(first in selection)
    tap(second)
    assertTrue(second in selection)
    tap(first)
    assertFalse(first in selection)
    assertEquals(listOf(1L), opened)
    assertEquals(listOf(2L), selection.take().map { it.id })
    assertFalse(selection.selecting)
  }

  @Test
  fun selectAllTakesTheLoadedItems() {
    selection.longPressed(first)
    selection.selectAllTapped(listOf(first, second, Item(3)))
    assertEquals(setOf(1L, 2L, 3L), selection.take().map { it.id }.toSet())
  }

  @Test
  fun theMainActionButtonClearsTheSelection() {
    val expanded = mutableListOf<Boolean>()
    selection.longPressed(first)
    selection.menuToggled(false) { expanded += it }
    assertFalse(selection.selecting)
    selection.longPressed(second)
    selection.menuToggled(true) { expanded += it }
    assertFalse(selection.selecting)
    assertEquals(listOf(false, true), expanded)
    selection.longPressed(first)
    selection.clear()
    assertFalse(selection.selecting)
  }

  @Test
  fun aSelectionPinsTheMenuAndLocksTheDrawer() {
    val selecting = planSelectionLook(selecting = true, call)
    assertEquals(
      listOf(true, true, true),
      listOf(selecting.pinMenu, selecting.selectionActions, selecting.lockDrawer),
    )
    val idle = planSelectionLook(selecting = false, call)
    assertEquals(
      listOf(false, false, false),
      listOf(idle.pinMenu, idle.selectionActions, idle.lockDrawer),
    )
  }
}
