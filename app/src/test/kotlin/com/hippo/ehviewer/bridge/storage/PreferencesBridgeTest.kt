package com.hippo.ehviewer.bridge.storage

import androidx.datastore.core.CorruptionException
import androidx.datastore.core.DataMigration
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.byteArrayPreferencesKey
import androidx.datastore.preferences.core.doublePreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.emptyPreferences
import androidx.datastore.preferences.core.floatPreferencesKey
import androidx.datastore.preferences.core.intPreferencesKey
import androidx.datastore.preferences.core.longPreferencesKey
import androidx.datastore.preferences.core.preferencesOf
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.core.stringSetPreferencesKey
import java.io.File
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking

/** The goldens of eh_ffi's `jvm/preferences/tests.rs`, and `DataStoreImpl`'s contract. */
class PreferencesBridgeTest {
  @Test
  fun everyKindEncodesToTheRustGoldens() {
    assertEquals(ENTRIES, hex(encodeEntries(everyKind().toWire())))
    val outcome = decodeOutcome(unhex(OUTCOME))
    assertEquals(listOf(0, 1), listOf(outcome.status, outcome.version))
    assertEquals("", outcome.message)
    val firstTwo = everyKind().toWire().take(2).toPreferences()
    assertEquals(firstTwo, checkNotNull(outcome.entries).toPreferences())
    assertEquals(everyKind(), everyKind().toWire().toPreferences())
    val bits = everyKind()[floatPreferencesKey("f")]!!.toRawBits()
    assertEquals(0xffc0_0001.toInt(), bits)
  }

  @Test
  fun stringsAreStoredAsProtobufWritesThem() {
    val wire = preferencesOf(stringPreferencesKey("k\uD800") to "v\uDC00").toWire().single()
    assertEquals(listOf("k?", "v?"), listOf(wire.key, wire.text))
    assertFailsWith<IllegalStateException> { listOf(wire(kind = 9)).toPreferences() }
    val failed = PreferencesOutcomeWire(3, "", 0, null)
    assertFailsWith<IllegalStateException> { failed.throwIfFailed() }
  }

  @Test
  fun initializationMigratesOnceAndRetriesAFailedCleanUp() = runBlocking {
    val files = FakeFiles().apply { disk = listOf(wire("a", 3, 1)) }
    val migration =
      FakeMigration(preferencesOf(intPreferencesKey("a") to 9, intPreferencesKey("b") to 2))
    migration.cleanUpFailures = 1
    val store = store(files, migration)
    assertFailsWith<IOException> { store.data.first() }
    val expected = preferencesOf(intPreferencesKey("a") to 1, intPreferencesKey("b") to 2)
    assertEquals(expected, store.data.first())
    assertEquals(listOf(true, true), migration.cleanedUp)
    assertEquals(listOf("read 2", "initialize 2", "read 2", "initialize 2"), files.calls)
    assertEquals(expected, store.data.first())
    assertEquals(4, files.calls.size)
    assertEquals(1, files.version)
  }

  @Test
  fun updatesPublishOnlyWhatTheyWrite() = runBlocking {
    val files = FakeFiles()
    val store = store(files, migration = null)
    assertEquals(emptyPreferences(), store.data.first())
    val key = intPreferencesKey("n")
    val next = async(start = CoroutineStart.UNDISPATCHED) { store.data.drop(1).first() }
    store.edit { it[key] = 0 }
    store.edit { it[key] = 0 }
    assertEquals(preferencesOf(key to 0), next.await())
    assertEquals(1, files.version)
    val returned = store.updateData { it }
    assertEquals(preferencesOf(key to 0), returned)
    assertFailsWith<IllegalStateException> { store.edit { store.edit {} } }
    assertEquals(
      listOf("read 0", "read 2", "update 1", "read 2", "update 1", "read 2", "update 1", "read 2"),
      files.calls,
    )
  }

  @Test
  fun aWriteFailingBeforeTheRenameLeavesTheCacheStale() = runBlocking {
    val files = FakeFiles()
    val store = store(files, migration = null)
    assertEquals(emptyPreferences(), store.data.first())
    files.failure = Failure.SCRATCH
    assertFailsWith<IOException> { store.edit { it[intPreferencesKey("n")] = 1 } }
    files.disk = listOf(wire("m", 3, 2))
    assertEquals(preferencesOf(intPreferencesKey("m") to 2), store.data.first())
    assertEquals("read 0", files.calls.last())
  }

  @Test
  fun aFailedRenameStillPublishesTheNewValue() = runBlocking {
    val files = FakeFiles()
    val store = store(files, migration = null)
    assertEquals(emptyPreferences(), store.data.first())
    files.failure = Failure.RENAME
    assertFailsWith<IOException> { store.edit { it[intPreferencesKey("n")] = 1 } }
    assertEquals(preferencesOf(intPreferencesKey("n") to 1), store.data.first())
    assertEquals("update 1", files.calls.last())
  }

  @Test
  fun corruptFilesFailReadsAndUpdates() = runBlocking {
    val files = FakeFiles().apply { corrupt = true }
    val store = store(files, migration = null)
    val error = assertFailsWith<CorruptionException> { store.data.first() }
    assertEquals("Value not set.", error.message)
    assertFailsWith<CorruptionException> { store.edit {} }
    files.corrupt = false
    assertEquals(emptyPreferences(), store.data.first())
  }

  private fun store(files: FakeFiles, migration: DataMigration<Preferences>?) =
    RustPreferencesDataStore(
      produceFile = { File("build/fake/settings.preferences_pb") },
      files = files,
      migration = migration,
      scope = CoroutineScope(Dispatchers.Unconfined + SupervisorJob()),
      ioContext = Dispatchers.Unconfined,
    )

  private enum class Failure {
    SCRATCH,
    RENAME,
  }

  /** Rust's `PreferencesFile` in memory: the file, its cache, base and version. */
  private class FakeFiles : PreferencesFiles {
    var disk = emptyList<PreferenceEntryWire>()
    var corrupt = false
    var failure: Failure? = null
    var version = 0
    private var cache: List<PreferenceEntryWire>? = null
    private var base: List<PreferenceEntryWire>? = null
    val calls = mutableListOf<String>()

    private fun outcome(entries: List<PreferenceEntryWire>?, error: String? = null) =
      PreferencesOutcomeWire(if (error == null) 0 else 2, error.orEmpty(), version, entries)

    override fun read(path: String, mode: Int): PreferencesOutcomeWire {
      calls += "read $mode"
      if (mode == READ_FOR_WRITE) base = null
      if (corrupt) return PreferencesOutcomeWire(1, "Value not set.", version, null)
      val read = if (mode == READ_CACHED) cache ?: disk else disk
      if (mode == READ_CACHED) cache = read
      if (mode == READ_FOR_WRITE) base = read
      return outcome(read)
    }

    private fun write(next: List<PreferenceEntryWire>, cacheNext: Boolean): String? {
      version++
      when (failure.also { failure = null }) {
        Failure.SCRATCH -> return "scratch".also { cache = null }
        Failure.RENAME -> return "rename".also { if (cacheNext) cache = next }
        null -> Unit
      }
      disk = next
      if (cacheNext) cache = next
      return null
    }

    override fun update(path: String, entries: List<PreferenceEntryWire>): PreferencesOutcomeWire {
      calls += "update ${entries.size}"
      val current = checkNotNull(base).also { base = null }
      val error =
        if (current.toPreferences() != entries.toPreferences()) write(entries, true) else null
      return outcome(cache, error)
    }

    override fun initialize(
      path: String,
      legacy: List<PreferenceEntryWire>,
    ): PreferencesOutcomeWire {
      calls += "initialize ${legacy.size}"
      val current = checkNotNull(base).also { base = null }
      val next = current + legacy.filter { entry -> current.none { it.key == entry.key } }
      val error = if (next.size != current.size) write(next, false) else null
      cache = if (error == null) next else null
      return outcome(cache, error)
    }
  }

  /** `SharedPreferencesMigration` for all keys over [legacy]. */
  private class FakeMigration(private val legacy: Preferences) : DataMigration<Preferences> {
    var cleanUpFailures = 0
    val cleanedUp = mutableListOf<Boolean>()

    override suspend fun shouldMigrate(currentData: Preferences) = legacy.asMap().isNotEmpty()

    // The bridge passes empty preferences to collect every legacy entry.
    override suspend fun migrate(currentData: Preferences): Preferences =
      currentData.toMutablePreferences().apply { this += legacy }.toPreferences()

    override suspend fun cleanUp() {
      cleanedUp += true
      if (cleanUpFailures-- > 0)
        throw IOException("Unable to delete migrated keys from SharedPreferences.")
    }
  }

  private companion object {
    const val ENTRIES =
      "88a6636b65796162646b696e6401666e756d6265720164746578746065627974657340676d656d6265727380a6636b65796166646b696e6402666e756d6265721affc0000164746578746065627974657340676d656d6265727380a6636b65796169646b696e6403666e756d6265722064746578746065627974657340676d656d6265727380a6636b6579616c646b696e6404666e756d6265721b000001000000000064746578746065627974657340676d656d6265727380a6636b65796173646b696e6405666e756d62657200647465787463e99baa65627974657340676d656d6265727380a6636b65796174646b696e6406666e756d6265720064746578746065627974657340676d656d626572738261786179a6636b65796164646b696e6407666e756d6265723b3fffffffffffffff64746578746065627974657340676d656d6265727380a6636b65796179646b696e6408666e756d626572006474657874606562797465734200ff676d656d6265727380"
    const val OUTCOME =
      "a46673746174757300676d657373616765606776657273696f6e0167656e747269657382a6636b65796162646b696e6401666e756d6265720164746578746065627974657340676d656d6265727380a6636b65796166646b696e6402666e756d6265721affc0000164746578746065627974657340676d656d6265727380"

    fun everyKind(): Preferences =
      preferencesOf(
        booleanPreferencesKey("b") to true,
        floatPreferencesKey("f") to Float.fromBits(0xffc0_0001.toInt()),
        intPreferencesKey("i") to -1,
        longPreferencesKey("l") to (1L shl 40),
        stringPreferencesKey("s") to "雪",
        stringSetPreferencesKey("t") to setOf("x", "y"),
        doublePreferencesKey("d") to Double.fromBits(-0x4000_0000_0000_0000L),
        byteArrayPreferencesKey("y") to byteArrayOf(0, -1),
      )

    fun wire(key: String = "k", kind: Int, number: Long = 0) =
      PreferenceEntryWire(key, kind, number, "", ByteArray(0), emptyList())

    fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }

    fun unhex(text: String) =
      ByteArray(text.length / 2) { text.substring(it * 2, it * 2 + 2).toInt(16).toByte() }
  }
}
