package com.hippo.ehviewer.ui.settings

import com.hippo.ehviewer.bridge.screen.AdvancedScreenEffectKind
import com.hippo.ehviewer.bridge.screen.AdvancedScreenWire
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.runBlocking

/**
 * The advanced screen's steps without documents, the database or the network: every Rust answer
 * comes from `advanced_screen_wire.tsv`, and the sources are fakes that record each step.
 */
class AdvancedControllerTest {
  private val steps = mutableListOf<String>()
  private var failing: String? = null
  private var pages =
    mutableListOf(
      FavoritesPage(2, listOf(3, 2), hasNext = true),
      FavoritesPage(3, listOf(3, 2), hasNext = false),
    )

  private fun step(name: String) {
    steps += name
    if (name.substringBefore(' ') == failing) throw IOException(name)
  }

  private val sources =
    object : AdvancedSources<String> {
      override suspend fun dumpLog(document: String) = step("dump $document")

      override suspend fun exportDatabase(document: String) = step("export $document")

      override suspend fun importDatabase(document: String) = step("import $document")

      override fun favoritesBackup() =
        object : FavoritesBackup {
          override suspend fun load(next: Boolean): FavoritesPage {
            step("load $next")
            return pages.removeAt(0)
          }

          override suspend fun store() = step("store")
        }

      override suspend fun downloadDelay() = step("delay")
    }

  private val controller =
    AdvancedController(
      call = AdvancedScreenWire::nativeCall,
      sources = sources,
      show = { effect, document ->
        steps +=
          when (effect.kind) {
            AdvancedScreenEffectKind.SHOW_BACKUP_PROGRESS ->
              "progress ${effect.received}/${effect.total}"
            else -> listOfNotNull(effect.kind.name, document).joinToString(" ")
          }
      },
      logFailure = { steps += "log ${it.message}" },
    )

  @Test
  fun aPickedDocumentGetsTheLogsAndSaysWhere() {
    runBlocking { controller.logPicked("log.zip") }
    assertEquals(listOf("dump log.zip", "SHOW_LOG_DUMPED log.zip"), steps)
  }

  @Test
  fun aDismissedPickerRunsNothing() {
    runBlocking { controller.logPicked(null) }
    assertEquals(emptyList(), steps)
  }

  @Test
  fun aFailedDumpIsLoggedAndShown() {
    failing = "dump"
    runBlocking { controller.logPicked("log.zip") }
    assertEquals(listOf("dump log.zip", "log dump log.zip", "SHOW_LOG_DUMP_FAILED log.zip"), steps)
  }

  @Test
  fun theDatabaseExportsAndImports() {
    runBlocking {
      controller.exportPicked("data.db")
      controller.importPicked("old.db")
    }
    assertEquals(
      listOf("export data.db", "SHOW_EXPORTED data.db", "import old.db", "SHOW_IMPORTED old.db"),
      steps,
    )
  }

  @Test
  fun aFailedExportOrImportIsLoggedAndShown() {
    runBlocking {
      failing = "export"
      controller.exportPicked("data.db")
      failing = "import"
      controller.importPicked("old.db")
    }
    assertEquals(
      listOf(
        "export data.db",
        "log export data.db",
        "SHOW_EXPORT_FAILED data.db",
        "import old.db",
        "log import old.db",
        "SHOW_IMPORT_FAILED old.db",
      ),
      steps,
    )
  }

  @Test
  fun theBackupStoresEachPageAndWaitsBeforeTheNext() {
    runBlocking { controller.backupTapped() }
    assertEquals(
      listOf(
        "load false",
        "store",
        "progress 2/5",
        "delay",
        "load true",
        "store",
        "progress 5/5",
        "SHOW_BACKUP_SUCCEEDED",
      ),
      steps,
    )
  }

  @Test
  fun anEmptyPageSaysThereWasNothingAndEndsTheBackup() {
    pages = mutableListOf(FavoritesPage(0, emptyList(), hasNext = false))
    runBlocking { controller.backupTapped() }
    assertEquals(listOf("load false", "SHOW_BACKUP_NOTHING", "SHOW_BACKUP_SUCCEEDED"), steps)
  }

  @Test
  fun aFailedBackupStepIsLoggedAndShown() {
    failing = "store"
    runBlocking { controller.backupTapped() }
    assertEquals(listOf("load false", "store", "log store", "SHOW_BACKUP_FAILED"), steps)
  }

  @Test
  fun aCancelledBackupEndsQuietly() {
    val cancelling =
      object : AdvancedSources<String> by sources {
        override suspend fun downloadDelay() {
          steps += "delay"
          throw CancellationException("left")
        }
      }
    val quiet =
      AdvancedController(
        call = AdvancedScreenWire::nativeCall,
        sources = cancelling,
        show = { effect, _ -> steps += effect.kind.name },
        logFailure = { steps += "log ${it.message}" },
      )
    assertFailsWith<CancellationException> { runBlocking { quiet.backupTapped() } }
    assertEquals(listOf("load false", "store", "SHOW_BACKUP_PROGRESS", "delay"), steps)
  }
}
