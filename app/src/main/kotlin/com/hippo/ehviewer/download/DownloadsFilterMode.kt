package com.hippo.ehviewer.download

enum class DownloadsFilterMode(val flag: Int) {
  CUSTOM(flag = 0),
  ARTIST(flag = 1);

  companion object {
    val Default = ARTIST

    fun from(flag: Int) = DownloadsFilterMode.entries[flag]
  }
}
