package com.hippo.ehviewer.ui

import androidx.datastore.preferences.core.byteArrayPreferencesKey
import androidx.datastore.preferences.core.edit
import com.hippo.ehviewer.ui.tools.dataStateFlow
import com.hippo.ehviewer.ui.tools.dataStore
import com.hippo.ehviewer.ui.tools.dataStoreScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.job
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.rules.TestWatcher
import org.junit.runner.Description

/** Longer than any data store write a closing screen starts. */
private const val WRITE_MILLIS = 5_000L

/**
 * Puts back what screens remember in the app's data store under [keys] (the gallery list's search
 * category, say). A screen writes them as it pauses or leaves, after the test's own `@After`, so
 * this rule goes outside the compose rule: it waits for the writes started during the test, then
 * restores the values the test started with. The data store's own reader runs for the whole
 * process, so it is started first and never waited for.
 */
internal class KeepRemembered(private vararg val keys: String) : TestWatcher() {
  private val kept = mutableMapOf<String, ByteArray?>()
  private var running = emptySet<Job>()

  override fun starting(description: Description) {
    val preferences = dataStateFlow.value
    keys.forEach { kept[it] = preferences[byteArrayPreferencesKey(it)] }
    running = dataStoreScope.coroutineContext.job.children.toSet()
  }

  override fun finished(description: Description) = runBlocking {
    withTimeout(WRITE_MILLIS) {
      dataStoreScope.coroutineContext.job.children.filterNot { it in running }.forEach { it.join() }
    }
    dataStore.edit { preferences ->
      kept.forEach { (name, value) ->
        val key = byteArrayPreferencesKey(name)
        if (value == null) preferences.remove(key) else preferences[key] = value
      }
    }
    kept.clear()
  }
}
