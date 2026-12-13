package com.hippo.ehviewer.ui.screen

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.DrawerState
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.filterToOne
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onChildren
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextInput
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.rustCbor
import com.hippo.ehviewer.bridge.storage.SearchHistory
import com.hippo.ehviewer.bridge.tags.TagIndexNativeApi
import com.hippo.ehviewer.bridge.tags.TagSuggestion
import com.hippo.ehviewer.bridge.tags.TagSuggestionRequest
import com.hippo.ehviewer.bridge.tags.TagTranslationIndex
import com.hippo.ehviewer.client.EhTagDatabase
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.LocalNavDrawerState
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.hippo.ehviewer.ui.tools.LocalGlobalDialogState
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import kotlin.test.assertEquals
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/search_bar"

/** How long a test waits for the search database's thread. */
private const val WAIT_MILLIS = 5_000L

/** The time between two recorded searches. */
private const val SEARCH_GAP_MILLIS = 5L

/** More searches than any test records. */
private const val SUGGESTION_LIMIT = 128

/**
 * Screenshot gate for [SearchBarScreen] (ADR 0009: render-only refactors keep pixels and
 * interactions), rendered by [ScreenshotHost] around a plain list, as the history, favourites,
 * downloads and gallery list screens embed it.
 *
 * The baselines were recorded before the search bar's state moved to Rust. Searches live in the
 * host build's `search_database.db` and are cleared after each test. The tag index is a fake behind
 * the real `TagTranslationIndex`, installed in [EhTagDatabase], which otherwise downloads its data.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class SearchBarScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext()).around(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  /** The keywords the search bar looked tags up for, in order. */
  private val tagTerms = mutableListOf<String>()

  /** What the search bar applied, in order. */
  private val applied = mutableListOf<String>()

  private var opened = 0

  private val indexField =
    EhTagDatabase::class.java.getDeclaredField("index").apply { isAccessible = true }

  @Before
  fun installTags() {
    runBlocking { SearchHistory.clear() }
    val api =
      TagIndexNativeApi(
        open = { _, _, _ -> 1L },
        suggest = { _, buffer, size ->
          val request =
            rustCbor.decodeFromByteArray<TagSuggestionRequest>(ByteArray(size).also(buffer::get))
          tagTerms += request.keyword
          val rows = TAGS.filter { tag ->
            if (tag.endsWith(':')) {
              tag.startsWith(request.keyword)
            } else {
              tag.substringAfter(':').startsWith(request.keyword)
            }
          }
          rustCbor.encodeToByteArray(
            ApiEnvelope(1, "tagTranslation", rows.map { TagSuggestion(it, null, 1F) })
          )
        },
        translate = { _, _, _ -> null },
        close = {},
      )
    indexField.set(EhTagDatabase, TagTranslationIndex.open(1, false, api))
  }

  @After
  fun clearSearches() {
    (indexField.get(EhTagDatabase) as TagTranslationIndex?)?.close()
    indexField.set(EhTagDatabase, null)
    runBlocking { SearchHistory.clear() }
  }

  /** A suggestion the embedding screen provides, as the gallery list does for a gallery's link. */
  private inner class OpenGallerySuggestion : Suggestion() {
    override val keyword = "Open gallery"
    override val canOpenDirectly = true

    override fun onClick() {
      opened++
    }
  }

  private fun showSearchBar(localSearch: Boolean = true) {
    host.show(LocalNavDrawerState provides DrawerState(DrawerValue.Closed)) {
      var expanded by rememberSaveable { mutableStateOf(false) }
      with(LocalGlobalDialogState.current) {
        with(EmptyDestinationsNavigator) {
          SearchBarScreen(
            onApplySearch = { applied += it },
            expanded = expanded,
            onExpandedChange = { expanded = it },
            title = "Sample list",
            searchFieldHint = "Search sample list",
            suggestionProvider = { query ->
              if (query.startsWith("https://")) listOf(OpenGallerySuggestion()) else emptyList()
            },
            localSearch = localSearch,
          ) { padding ->
            Text(text = "The list", modifier = Modifier.padding(padding))
          }
        }
      }
    }
  }

  /** Three searches, oldest first, so the newest shows on top. */
  private fun recordSearches() = runBlocking {
    for (query in listOf("alpha", "beta", "alpine")) {
      SearchHistory.record(query)
      // The store times each search in milliseconds; keep them apart.
      delay(SEARCH_GAP_MILLIS)
    }
  }

  private fun recentSearches() = runBlocking { SearchHistory.suggestions("", SUGGESTION_LIMIT) }

  private fun field() = composeRule.onNode(hasSetTextAction())

  private fun expand() {
    field().performClick()
    composeRule.waitForIdle()
  }

  private fun type(text: String) {
    field().performTextInput(text)
    composeRule.waitForIdle()
  }

  private fun waitForText(text: String) =
    composeRule.waitUntil(WAIT_MILLIS) {
      composeRule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()
    }

  private fun row(text: String) = composeRule.onNode(hasText(text) and hasClickAction())

  /** A recent search's delete button, inside its row. */
  private fun deleteButton(text: String) =
    row(text)
      .onChildren()
      .filterToOne(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button))

  @Test
  @Config(qualifiers = COMPACT)
  fun compactRecentSearches() {
    recordSearches()
    showSearchBar()
    expand()
    waitForText("alpha")
    host.capture("compact_recent_searches")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedRecentSearches() {
    recordSearches()
    showSearchBar()
    expand()
    waitForText("alpha")
    host.capture("expanded_recent_searches")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactPrefixMatches() {
    recordSearches()
    showSearchBar()
    expand()
    type("al")
    waitForText("artist:alan")
    assertEquals("al", tagTerms.last())
    host.capture("compact_prefix_matches")
  }

  /** A local search completes the last word with the tag's name. */
  @Test
  @Config(qualifiers = COMPACT)
  fun compactLocalTagPicked() {
    showSearchBar(localSearch = true)
    expand()
    type("one al")
    waitForText("artist:alan")
    assertEquals("al", tagTerms.last())
    row("artist:alan").performClick()
    composeRule.waitForIdle()
    field().assert(hasText("one alan "))
    host.capture("compact_local_tag_picked")
  }

  /** An online search completes what follows the last tag with the wrapped tag. */
  @Test
  @Config(qualifiers = COMPACT)
  fun compactOnlineTagPicked() {
    showSearchBar(localSearch = false)
    expand()
    type("artist:\"one$\" al")
    waitForText("artist:alan")
    assertEquals("al", tagTerms.last())
    row("artist:alan").performClick()
    composeRule.waitForIdle()
    field().assert(hasText("artist:\"one$\" artist:alan$ "))
    host.capture("compact_online_tag_picked")
  }

  /** Without a tag before it, an online search looks the whole text up and replaces it. */
  @Test
  @Config(qualifiers = COMPACT)
  fun anOnlineSearchWithoutATagReplacesTheText() {
    showSearchBar(localSearch = false)
    expand()
    type("one al")
    waitForText("parody:one alpha")
    assertEquals("one al", tagTerms.last())
    row("parody:one alpha").performClick()
    composeRule.waitForIdle()
    field().assert(hasText("parody:\"one alpha$\" "))
  }

  /** A namespace completes without a space, so the tag can follow. */
  @Test
  @Config(qualifiers = COMPACT)
  fun aPickedNamespaceLeavesNoSpace() {
    showSearchBar(localSearch = false)
    expand()
    type("art")
    waitForText("artist:")
    row("artist:").performClick()
    composeRule.waitForIdle()
    field().assert(hasText("artist:"))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactProvidedSuggestion() {
    showSearchBar()
    expand()
    type("https://e-hentai.org/g/1/abcdef/")
    waitForText("Open gallery")
    host.capture("compact_provided_suggestion")
    row("Open gallery").performClick()
    assertEquals(1, opened)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactKeywordPicked() {
    recordSearches()
    showSearchBar()
    expand()
    waitForText("beta")
    row("beta").performClick()
    composeRule.waitForIdle()
    field().assert(hasText("beta"))
    host.capture("compact_keyword_picked")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactDeleteConfirmation() {
    recordSearches()
    showSearchBar()
    expand()
    waitForText("beta")
    deleteButton("beta").performClick()
    waitForText("Delete")
    host.capture("compact_delete_confirmation")
    composeRule.onNodeWithText("Cancel").performClick()
    composeRule.waitForIdle()
    assertEquals(listOf("alpine", "beta", "alpha"), recentSearches())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactDeleted() {
    recordSearches()
    showSearchBar()
    expand()
    waitForText("beta")
    deleteButton("beta").performClick()
    waitForText("Delete")
    composeRule.onNodeWithText("Delete").performClick()
    composeRule.waitUntil(WAIT_MILLIS) {
      composeRule.onAllNodesWithText("beta").fetchSemanticsNodes().isEmpty()
    }
    assertEquals(listOf("alpine", "alpha"), recentSearches())
    host.capture("compact_deleted")
  }

  /** The bar applies the normalized text and records it; blank text applies but records nothing. */
  @Test
  @Config(qualifiers = COMPACT)
  fun aSearchAppliesAndRecordsTheNormalizedText() {
    showSearchBar()
    expand()
    type("   ")
    field().performImeAction()
    composeRule.waitForIdle()
    assertEquals(listOf(""), applied)
    assertEquals(emptyList(), recentSearches())
    expand()
    type("  gamma   delta ")
    field().performImeAction()
    composeRule.waitUntil(WAIT_MILLIS) { recentSearches().isNotEmpty() }
    assertEquals(listOf("", "gamma delta"), applied)
    assertEquals(listOf("gamma delta"), recentSearches())
  }

  private companion object {
    val TAGS = listOf("artist:alan", "female:alpha", "parody:one alpha", "artist:")
  }
}
