package com.hippo.ehviewer.ui.screen

import androidx.compose.runtime.mutableStateOf
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.serialization.saved
import androidx.lifecycle.viewModelScope
import androidx.paging.Pager
import androidx.paging.PagingConfig
import androidx.paging.PagingSource
import androidx.paging.PagingState
import androidx.paging.cachedIn
import androidx.savedstate.compose.serialization.serializers.MutableStateSerializer
import com.ehviewer.core.model.BaseGalleryInfo
import com.ehviewer.core.util.withIOContext
import com.hippo.ehviewer.bridge.gallery.CatalogNumbers
import com.hippo.ehviewer.client.EhEngine
import com.hippo.ehviewer.client.data.ListUrlBuilder
import com.hippo.ehviewer.client.data.ListUrlBuilder.Companion.MODE_TOPLIST
import com.hippo.ehviewer.ui.tools.foldToLoadResult
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import moe.tarsin.coroutines.runSuspendCatching

class GalleryListViewModel(lub: ListUrlBuilder, savedStateHandle: SavedStateHandle) : ViewModel() {
  private val mutex = Mutex()

  val urlBuilder by
    savedStateHandle.saved(MutableStateSerializer()) {
      mutableStateOf(lub)
    }

  // Use a smaller prefetch distance to avoid prepending an additional page after jumping
  val data =
    Pager(PagingConfig(25, prefetchDistance = 20)) {
        object : PagingSource<String, BaseGalleryInfo>() {
          override fun getRefreshKey(state: PagingState<String, BaseGalleryInfo>): String? = null

          override suspend fun load(params: LoadParams<String>) = withIOContext {
            val urlBuilder = urlBuilder.value
            // TODO: Since we know total pages, let pager support jump
            var page = 0
            val (links, url) =
              mutex.withLock {
                with(urlBuilder) {
                  val links =
                    moveForLoad(params.load, params.key, mode == MODE_TOPLIST, pageSteps())
                  if (links == PageLinks.NUMBERED) page = this.page
                  links to build()
                }
              }
            val neighbors =
              if (links == PageLinks.NUMBERED) CatalogNumbers.neighbors(page) else null
            runSuspendCatching {
              EhEngine.getGalleryList(url)
            }
              .foldToLoadResult { result ->
                if (neighbors == null) {
                  LoadResult.Page(result.galleryInfoList, result.prev, result.next)
                } else {
                  val (prev, next) = neighbors
                  LoadResult.Page(result.galleryInfoList, prev?.toString(), next?.toString())
                }
              }
          }
        }
      }
      .flow
      .cachedIn(viewModelScope)
}

/** The page steps of a list's query. */
private fun ListUrlBuilder.pageSteps() =
  object : ListPageSteps {
    override fun goToPage(page: Int) {
      this@pageSteps.page = page
    }

    override fun indexBefore(key: String) = setIndex(key, isNext = false)

    override fun indexAfter(key: String) = setIndex(key, isNext = true)
  }
