package com.hippo.ehviewer.ui

import android.graphics.Bitmap
import android.graphics.Color
import androidx.test.core.app.ApplicationProvider
import coil3.ImageLoader
import coil3.SingletonImageLoader
import coil3.annotation.DelicateCoilApi
import coil3.asImage
import coil3.decode.DataSource
import coil3.fetch.FetchResult
import coil3.fetch.Fetcher
import coil3.fetch.ImageFetchResult
import org.junit.rules.TestWatcher
import org.junit.runner.Description

/** The size of every fake thumbnail: a portrait cover. */
private const val THUMB_WIDTH = 250
private const val THUMB_HEIGHT = 350

/**
 * Replaces Coil's loader with one that answers every request with the same gray cover, so screens
 * that show thumbnails render without the network and always the same pixels. The loader is reset
 * after each test: the sandbox outlives a test class, and a later class (the reader's pages) must
 * get the application's own loader, not gray covers.
 */
internal class FakeImageLoader : TestWatcher() {
  @OptIn(DelicateCoilApi::class)
  override fun starting(description: Description) {
    val app = ApplicationProvider.getApplicationContext<android.app.Application>()
    SingletonImageLoader.setUnsafe {
      ImageLoader.Builder(app)
        .components { add(Fetcher.Factory<Any> { _, _, _ -> Fetcher { cover() } }, Any::class) }
        .memoryCache(null)
        .diskCache(null)
        .build()
    }
  }

  @OptIn(DelicateCoilApi::class)
  override fun finished(description: Description) {
    SingletonImageLoader.reset()
  }

  private fun cover(): FetchResult {
    val bitmap = Bitmap.createBitmap(THUMB_WIDTH, THUMB_HEIGHT, Bitmap.Config.ARGB_8888)
    bitmap.eraseColor(Color.GRAY)
    return ImageFetchResult(bitmap.asImage(), isSampled = false, dataSource = DataSource.MEMORY)
  }
}
