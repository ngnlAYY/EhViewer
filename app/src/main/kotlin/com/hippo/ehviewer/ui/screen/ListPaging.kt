package com.hippo.ehviewer.ui.screen

import androidx.paging.PagingSource.LoadParams
import com.hippo.ehviewer.bridge.screen.ListLoad
import com.hippo.ehviewer.bridge.screen.ListPagingCall
import com.hippo.ehviewer.bridge.screen.ListPagingEffect
import com.hippo.ehviewer.bridge.screen.ListPagingRequest
import com.hippo.ehviewer.bridge.screen.nativeListPaging
import com.hippo.ehviewer.bridge.screen.planListPaging

/** How a loaded page finds the pages around it. */
internal enum class PageLinks {
  /** By number: its neighbours. */
  NUMBERED,

  /** By the links the site gives with it. */
  LINKED,
}

/** What a page load does to the list's query before the page loads. */
internal interface ListPageSteps {
  /** Moves the query to [page]. */
  fun goToPage(page: Int)

  /** Moves the query to the galleries before [key]. */
  fun indexBefore(key: String)

  /** Moves the query to the galleries after [key]. */
  fun indexAfter(key: String)
}

/** The paging library's load as Rust names it. */
internal val LoadParams<*>.load
  get() =
    when (this) {
      is LoadParams.Refresh -> ListLoad.REFRESH
      is LoadParams.Prepend -> ListLoad.PREPEND
      is LoadParams.Append -> ListLoad.APPEND
    }

/**
 * Moves the query through [steps] for a [load] with [key], as Rust plans it
 * (`eh_domain::screen::list_paging`), and says how the page then loaded finds the pages around it.
 * A [numbered] list, such as a toplist, is paged by page number and its keys are numbers.
 */
internal fun moveForLoad(
  load: ListLoad,
  key: String?,
  numbered: Boolean,
  steps: ListPageSteps,
  call: ListPagingCall = nativeListPaging,
): PageLinks {
  var links: PageLinks? = null
  val request = ListPagingRequest(load = load, keyed = key != null, numbered = numbered)
  for (effect in planListPaging(request, call)) {
    when (effect) {
      ListPagingEffect.GO_TO_PAGE -> steps.goToPage(checkNotNull(key).toInt())
      ListPagingEffect.INDEX_BEFORE -> steps.indexBefore(checkNotNull(key))
      ListPagingEffect.INDEX_AFTER -> steps.indexAfter(checkNotNull(key))
      ListPagingEffect.LOAD_NUMBERED_PAGE -> links = PageLinks.NUMBERED
      ListPagingEffect.LOAD_LINKED_PAGE -> links = PageLinks.LINKED
    }
  }
  return checkNotNull(links) { "No page to load" }
}
