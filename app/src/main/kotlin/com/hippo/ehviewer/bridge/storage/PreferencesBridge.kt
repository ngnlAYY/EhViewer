@file:OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)

package com.hippo.ehviewer.bridge.storage

import androidx.datastore.core.CorruptionException
import androidx.datastore.core.DataMigration
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.SharedPreferencesMigration
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.byteArrayPreferencesKey
import androidx.datastore.preferences.core.doublePreferencesKey
import androidx.datastore.preferences.core.emptyPreferences
import androidx.datastore.preferences.core.floatPreferencesKey
import androidx.datastore.preferences.core.intPreferencesKey
import androidx.datastore.preferences.core.longPreferencesKey
import androidx.datastore.preferences.core.mutablePreferencesOf
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.core.stringSetPreferencesKey
import androidx.datastore.preferences.preferencesDataStoreFile
import com.hippo.ehviewer.bridge.rustCbor
import java.io.File
import java.io.IOException
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.dropWhile
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.updateAndGet
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.cbor.ByteString
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray
import splitties.init.appCtx

/**
 * The app's `DataStore` preference files, owned by `ehviewer-preferences` through `eh_ffi` (ADR
 * 0009 §7). Rust reads, compares, writes and migrates them as DataStore 1.2.1 does, byte for byte;
 * [RustPreferencesDataStore] keeps `DataStoreImpl`'s locks, state and data flow.
 */
object AppPreferences {
  private val settingsName = "${appCtx.packageName}_preferences"

  /** `Settings`, migrated once from the `SharedPreferences` file of the same name. */
  val settings: DataStore<Preferences> =
    RustPreferencesDataStore(
      produceFile = { appCtx.preferencesDataStoreFile(settingsName) },
      files = RustPreferencesFiles,
      migration = SharedPreferencesMigration(appCtx, settingsName),
    )

  /** `Remembered`, the state screens keep across launches. */
  val remembered: DataStore<Preferences> =
    RustPreferencesDataStore(
      produceFile = { appCtx.preferencesDataStoreFile("Remembered") },
      files = RustPreferencesFiles,
      migration = null,
    )
}

/** `readDataAndUpdateCache` holding the lock: Rust's cache, else the file, which Rust caches. */
internal const val READ_CACHED = 0

/** A read without the lock (`tryLock` failed): the file, nothing kept. */
internal const val READ_UNLOCKED = 1

/** The read before a write, under the lock: the file, which the next write starts from. */
internal const val READ_FOR_WRITE = 2

/** One preference, typed by its `PreferencesProto.Value` field number. */
@Serializable
internal class PreferenceEntryWire(
  val key: String,
  /** 1 boolean, 2 float, 3 int, 4 long, 5 string, 6 string set, 7 double, 8 bytes. */
  val kind: Int,
  /** A boolean as 0 or 1, an int or long value, float or double raw bits. */
  val number: Long,
  val text: String,
  @ByteString val bytes: ByteArray,
  val members: List<String>,
)

/** What a Rust call did; see eh_ffi's `jvm/preferences.rs`. */
@Serializable
internal class PreferencesOutcomeWire(
  /** 0 done, 1 corrupt file, 2 I/O failure. */
  val status: Int,
  val message: String,
  /** The file's version afterwards; a write that began moved it. */
  val version: Int,
  /** A read: what it read. A write: Rust's cache afterwards, null when it must reread. */
  val entries: List<PreferenceEntryWire>?,
)

/** The Rust calls on one file path; a seam for tests. */
internal interface PreferencesFiles {
  fun read(path: String, mode: Int): PreferencesOutcomeWire

  fun update(path: String, entries: List<PreferenceEntryWire>): PreferencesOutcomeWire

  fun initialize(path: String, legacy: List<PreferenceEntryWire>): PreferencesOutcomeWire
}

internal object RustPreferencesFiles : PreferencesFiles {
  // Settings are first read before `EhApplication` loads the library.
  init {
    System.loadLibrary("ehviewer")
  }

  override fun read(path: String, mode: Int) = decodeOutcome(nativeReadPreferencesV1(path, mode))

  override fun update(path: String, entries: List<PreferenceEntryWire>) =
    decodeOutcome(nativeUpdatePreferencesV1(path, encodeEntries(entries)))

  override fun initialize(path: String, legacy: List<PreferenceEntryWire>) =
    decodeOutcome(nativeInitializePreferencesV1(path, encodeEntries(legacy)))
}

internal fun encodeEntries(entries: List<PreferenceEntryWire>): ByteArray =
  rustCbor.encodeToByteArray(entries)

internal fun decodeOutcome(bytes: ByteArray): PreferencesOutcomeWire =
  rustCbor.decodeFromByteArray(bytes)

/** What protobuf's writer stores for [text]: a lone surrogate becomes `?`. */
private fun encoded(text: String) = String(text.toByteArray(Charsets.UTF_8), Charsets.UTF_8)

private fun entry(
  key: String,
  kind: Int,
  number: Long = 0,
  text: String = "",
  bytes: ByteArray = ByteArray(0),
  members: List<String> = emptyList(),
) = PreferenceEntryWire(encoded(key), kind, number, encoded(text), bytes, members.map(::encoded))

/** `PreferencesFileSerializer.writeTo`'s view of each preference, in map order. */
internal fun Preferences.toWire(): List<PreferenceEntryWire> =
  asMap().map { (key, value) ->
    when (value) {
      is Boolean -> entry(key.name, 1, number = if (value) 1 else 0)
      is Float -> entry(key.name, 2, number = value.toRawBits().toLong() and 0xffff_ffffL)
      is Int -> entry(key.name, 3, number = value.toLong())
      is Long -> entry(key.name, 4, number = value)
      is String -> entry(key.name, 5, text = value)
      is Set<*> -> entry(key.name, 6, members = value.map { it as String })
      is Double -> entry(key.name, 7, number = value.toRawBits())
      is ByteArray -> entry(key.name, 8, bytes = value)
      else ->
        throw IllegalStateException(
          "PreferencesSerializer does not support type: ${value.javaClass.name}"
        )
    }
  }

/** `PreferencesFileSerializer.readFrom`: a frozen [Preferences] in file order. */
internal fun List<PreferenceEntryWire>.toPreferences(): Preferences {
  val preferences = mutablePreferencesOf()
  for (entry in this) {
    when (entry.kind) {
      1 -> preferences[booleanPreferencesKey(entry.key)] = entry.number != 0L
      2 -> preferences[floatPreferencesKey(entry.key)] = Float.fromBits(entry.number.toInt())
      3 -> preferences[intPreferencesKey(entry.key)] = entry.number.toInt()
      4 -> preferences[longPreferencesKey(entry.key)] = entry.number
      5 -> preferences[stringPreferencesKey(entry.key)] = entry.text
      6 -> preferences[stringSetPreferencesKey(entry.key)] = entry.members.toSet()
      7 -> preferences[doublePreferencesKey(entry.key)] = Double.fromBits(entry.number)
      8 -> preferences[byteArrayPreferencesKey(entry.key)] = entry.bytes
      else -> error("Unknown preference kind ${entry.kind}")
    }
  }
  return preferences.toPreferences()
}

/** Throws the exception `DataStoreImpl` would for a failed call. */
internal fun PreferencesOutcomeWire.throwIfFailed() {
  when (status) {
    0 -> Unit
    1 -> throw CorruptionException(message)
    2 -> throw IOException(message)
    else -> error("Unknown preferences status $status")
  }
}

private const val BUG_MESSAGE =
  "This is a bug in DataStore. Please file a bug at: " +
    "https://issuetracker.google.com/issues/new?component=907884&template=1466542"

private val NESTED_UPDATE_ERROR_MESSAGE =
  """
  Calling updateData inside updateData on the same DataStore instance is not supported
  since updates made in the parent updateData call will not be visible to the nested
  updateData call. See https://issuetracker.google.com/issues/241760537 for details.
  """
    .trimIndent()

/** `DataStoreImpl`'s cache states. */
private sealed class State(val version: Int)

private object Uninitialized : State(-1)

private class Data(val value: Preferences, version: Int) : State(version)

private class Failed(val error: Throwable, version: Int) : State(version)

/** `NoValueDataState`: an update enqueued while the cache held data. */
private class Enqueued(version: Int) : State(version)

/** `UpdatingDataContextElement`: the stores whose `updateData` encloses this coroutine. */
private class UpdatingElement(
  private val parent: UpdatingElement?,
  private val store: DataStore<*>,
) : CoroutineContext.Element {
  companion object Key : CoroutineContext.Key<UpdatingElement>

  override val key: CoroutineContext.Key<*>
    get() = Key

  fun checkNotUpdating(candidate: DataStore<*>) {
    check(store !== candidate) { NESTED_UPDATE_ERROR_MESSAGE }
    parent?.checkNotUpdating(candidate)
  }
}

/**
 * `DataStoreImpl` with a `SingleProcessCoordinator` and no corruption handler, over a file Rust
 * owns: the same locks, cache states, versions, update order and initialization, with the file work
 * in Rust. [migration] is the one `SharedPreferencesMigration` initialization runs, if any.
 */
internal class RustPreferencesDataStore(
  private val produceFile: () -> File,
  private val files: PreferencesFiles,
  private val migration: DataMigration<Preferences>?,
  private val scope: CoroutineScope = CoroutineScope(Dispatchers.IO + SupervisorJob()),
  private val ioContext: CoroutineContext = Dispatchers.IO,
) : DataStore<Preferences> {
  /** `FileStorage.createConnection`: the checked file, made canonical once. */
  private val path by lazy {
    val file = produceFile()
    check(file.extension == "preferences_pb") {
      "File extension for file: $file does not match required extension for Preferences file: " +
        "preferences_pb"
    }
    file.absoluteFile.canonicalPath
  }
  private val cache = MutableStateFlow<State>(Uninitialized)

  /** `SingleProcessCoordinator`'s lock; its version is Rust's, as last reported. */
  private val coordinator = Mutex()
  @Volatile private var version = 0

  /** The write actor: one update at a time, in call order. */
  private val writes = Mutex()
  private val initialization = Mutex()
  @Volatile private var initialized = false

  override val data: Flow<Preferences> = flow {
    val start = readState()
    when (start) {
      is Data -> emit(start.value)
      is Failed -> throw start.error
      else -> error(BUG_MESSAGE)
    }
    emitAll(
      cache
        .dropWhile { it is Data && it.version <= start.version }
        .map {
          when (it) {
            is Data -> it.value
            is Failed -> throw it.error
            else -> error(BUG_MESSAGE)
          }
        }
    )
  }

  override suspend fun updateData(transform: suspend (t: Preferences) -> Preferences): Preferences {
    val parent = currentCoroutineContext()[UpdatingElement]
    parent?.checkNotUpdating(this)
    return withContext(UpdatingElement(parent, this)) {
      val current = cache.value
      val enqueued = if (current is Data) Enqueued(current.version) else current
      val callerContext = coroutineContext
      scope
        .async(start = CoroutineStart.UNDISPATCHED) {
          writes.withLock {
            withContext(callerContext + coroutineContext) {
              handleUpdate(transform, callerContext, enqueued)
            }
          }
        }
        .await()
    }
  }

  private suspend fun handleUpdate(
    transform: suspend (Preferences) -> Preferences,
    callerContext: CoroutineContext,
    enqueued: State,
  ): Preferences =
    when (val current = cache.value) {
      is Data -> transformAndWrite(transform, callerContext)
      is Failed,
      Uninitialized -> {
        if (current === enqueued) {
          initializeOrRecordFailure()
          transformAndWrite(transform, callerContext)
        } else {
          throw (current as Failed).error
        }
      }
      is Enqueued -> error(BUG_MESSAGE)
    }

  private fun tryUpdate(next: State) {
    cache.updateAndGet { cached ->
      when (cached) {
        is Failed,
        Uninitialized -> next
        is Data -> if (next.version > cached.version) next else cached
        is Enqueued -> error(BUG_MESSAGE)
      }
    }
  }

  private suspend fun readState(): State =
    withContext(scope.coroutineContext) {
      try {
        initializeOrRecordFailure()
      } catch (throwable: Throwable) {
        return@withContext Failed(throwable, -1)
      }
      readDataAndUpdateCache()
    }

  private suspend fun readDataAndUpdateCache(): State {
    val current = cache.value
    check(current !is Uninitialized) { BUG_MESSAGE }
    val latest = version
    val cachedVersion = if (current is Data) current.version else -1
    if (current is Data && latest == cachedVersion) return current
    val locked = coordinator.tryLock()
    try {
      val state =
        try {
          val before = version
          Data(read(if (locked) READ_CACHED else READ_UNLOCKED), if (locked) version else before)
        } catch (throwable: Throwable) {
          Failed(throwable, if (locked) version else cachedVersion)
        }
      if (locked) tryUpdate(state)
      return state
    } finally {
      if (locked) coordinator.unlock()
    }
  }

  private suspend fun read(mode: Int): Preferences {
    val outcome = withContext(ioContext) { files.read(path, mode) }
    outcome.throwIfFailed()
    return checkNotNull(outcome.entries).toPreferences()
  }

  private suspend fun transformAndWrite(
    transform: suspend (Preferences) -> Preferences,
    callerContext: CoroutineContext,
  ): Preferences = coordinator.withLock {
    val current = read(READ_FOR_WRITE)
    // `PreferenceDataStore` freezes the result; a frozen copy stands in for it.
    val next = withContext(callerContext) { transform(current) }.toPreferences()
    val wire = next.toWire()
    val outcome =
      withContext(ioContext) {
        files.update(path, wire).also {
          val began = it.version != version
          version = it.version
          // The cache takes the new value once the scratch file is synced, before the rename.
          if (began && it.entries != null) tryUpdate(Data(next, it.version))
        }
      }
    outcome.throwIfFailed()
    next
  }

  private suspend fun initializeOrRecordFailure() {
    val preReadVersion = version
    try {
      initialize()
    } catch (throwable: Throwable) {
      tryUpdate(Failed(throwable, preReadVersion))
      throw throwable
    }
  }

  /** `InitDataStore`, run until it succeeds once. */
  private suspend fun initialize() {
    if (initialized) return
    initialization.withLock {
      if (initialized) return
      val migration = migration
      val data =
        if (migration == null) {
          Data(read(READ_CACHED), version)
        } else {
          coordinator.withLock { migrate(migration) }
        }
      tryUpdate(data)
      initialized = true
    }
  }

  /** `DataMigrationInitializer` running [migration] through the `InitializerApi`. */
  private suspend fun migrate(migration: DataMigration<Preferences>): Data {
    val current = read(READ_FOR_WRITE)
    val migrating = migration.shouldMigrate(current)
    // All legacy entries in order; Rust adds those whose keys `current` lacks.
    val legacy = if (migrating) migration.migrate(emptyPreferences()).toWire() else emptyList()
    val outcome =
      withContext(ioContext) { files.initialize(path, legacy).also { version = it.version } }
    outcome.throwIfFailed()
    if (migrating) migration.cleanUp()
    return Data(checkNotNull(outcome.entries).toPreferences(), outcome.version)
  }
}

private external fun nativeReadPreferencesV1(path: String, mode: Int): ByteArray

private external fun nativeUpdatePreferencesV1(path: String, entries: ByteArray): ByteArray

private external fun nativeInitializePreferencesV1(path: String, legacy: ByteArray): ByteArray
