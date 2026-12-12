package com.hippo.ehviewer.ui.screen

import com.hippo.ehviewer.download.DownloadsFilterMode
import kotlinx.serialization.Serializable

@Serializable
data class DownloadsFilterState(
  val mode: DownloadsFilterMode,
  val label: String?,
  val state: Int = -1,
  val keyword: String = "",
)
