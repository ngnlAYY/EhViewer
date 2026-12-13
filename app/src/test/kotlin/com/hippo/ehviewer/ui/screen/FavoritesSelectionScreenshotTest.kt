package com.hippo.ehviewer.ui.screen

import android.Manifest
import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.test.core.app.ApplicationProvider
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.client.data.FavListUrlBuilder.Companion.FAV_CAT_LOCAL
import com.hippo.ehviewer.download.DownloadService
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.FakeImageLoader
import com.hippo.ehviewer.ui.FakeSite
import com.hippo.ehviewer.ui.FixedTimeZone
import com.hippo.ehviewer.ui.RegisterHostActivity
import io.ktor.client.request.HttpRequestData
import io.ktor.client.request.forms.FormDataContent
import io.ktor.http.HttpMethod
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/favorites"

/** The action buttons while galleries are selected, from the top. */
private const val SELECT_ALL = 0
private const val DOWNLOAD = 1
private const val DELETE = 2
private const val MOVE = 3

/**
 * Screenshot and interaction gate for [FavouritesScreen]'s selection and batch actions (ADR 0009:
 * render-only refactors keep pixels and interactions): selecting, select all, download, delete and
 * move, rendered by [ListScreenHost].
 *
 * The baselines were recorded before these steps move to Rust. Local favourites live in the host
 * build's `eh.db`; cloud favourites load from [FakeSite]'s favourites page, which also takes the
 * site's favourite changes, and each test checks what a step stores or sends. [KeepFavorites] puts
 * back the favourites and settings the screen reads and writes.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class FavoritesSelectionScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  /** Whether the site takes a gallery added to a cloud category. */
  private var uploads = true

  private val site = FakeSite { request ->
    when {
      request.isFavorites() -> favoritesPage()
      request.isPopup() -> "<html><body></body></html>".takeIf { uploads }
      else -> null
    }
  }

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext())
      .around(RegisterHostActivity())
      .around(FakeImageLoader())
      .around(FixedTimeZone())
      .around(KeepFavorites())
      .around(site)
      .around(composeRule)

  private val host = ListScreenHost(composeRule, SCREENSHOTS)

  private val navigator = RecordingNavigator()

  private val first = LOCAL_FAVORITES.first().title!!
  private val second = LOCAL_FAVORITES.last().title!!

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSelected() {
    showLocal()
    longPress(first)
    host.capture("compact_selected")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactAllSelected() {
    showLocal()
    longPress(first)
    host.tapFab(SELECT_ALL)
    host.capture("compact_all_selected")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactDeleteConfirm() {
    showLocal()
    longPress(first)
    host.tapFab(DELETE)
    host.awaitText(host.string(R.string.delete_favorites_dialog_title))
    host.capture("compact_delete_confirm")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactMoveSignedOut() {
    showLocal()
    longPress(first)
    host.tapFab(MOVE)
    host.awaitText(host.string(R.string.move_favorites_dialog_title))
    host.capture("compact_move_signed_out")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactMoveSignedIn() {
    showLocal(signedIn = true)
    longPress(first)
    host.tapFab(MOVE)
    host.awaitText(host.string(R.string.move_favorites_dialog_title))
    host.capture("compact_move_signed_in")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSelectionClosed() {
    showLocal()
    longPress(first)
    host.tapMainFab()
    host.capture("compact_selection_closed")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSearchBarClearsTheSelection() {
    showLocal()
    longPress(first)
    composeRule.onNode(hasSetTextAction()).performClick()
    host.awaitIdle()
    composeRule.runOnUiThread { composeRule.activity.onBackPressedDispatcher.onBackPressed() }
    host.awaitIdle()
    host.capture("compact_search_bar_closed")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aTapWhileSelectingTogglesTheGallery() {
    showLocal()
    longPress(first)
    tap(second)
    host.tapFab(DELETE)
    host.awaitText(host.string(R.string.delete_favorites_dialog_message, 2))
    host.cancel()
    longPress(first)
    tap(second)
    tap(first)
    host.tapFab(DELETE)
    host.awaitText(host.string(R.string.delete_favorites_dialog_message, 1))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aTapOpensTheGallery() {
    showLocal()
    tap(first)
    host.awaitUntil { navigator.routes.isNotEmpty() }
    assertEquals(1, navigator.routes.size, navigator.routes.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun selectAllSelectsTheLoadedGalleries() {
    showLocal()
    longPress(first)
    host.tapFab(SELECT_ALL)
    host.tapFab(DELETE)
    host.awaitText(host.string(R.string.delete_favorites_dialog_message, LOCAL_FAVORITES.size))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun deletingLocalFavoritesRemovesThem() {
    showLocal()
    longPress(first)
    host.tapFab(DELETE)
    host.confirm()
    host.awaitUntil { composeRule.onAllNodesWithText(first).fetchSemanticsNodes().isEmpty() }
    assertFalse(contains(LOCAL_FAVORITES.first().gid))
    assertTrue(contains(LOCAL_FAVORITES.last().gid))
    assertEquals(emptyList(), site.requests)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun deletingCloudFavoritesSendsTheirRemoval() {
    showCloud(2)
    longPress(FIRST_GALLERY)
    site.requests.clear()
    host.tapFab(DELETE)
    host.confirm()
    host.awaitUntil { site.requests.size >= 2 }
    val (change, reload) = site.requests
    assertEquals(HttpMethod.Post, change.method)
    assertEquals("2", change.url.parameters["favcat"], change.url.toString())
    assertEquals("delete", change.form()["ddact"])
    assertEquals(listOf(CLOUD_GIDS.first().toString()), change.form().getAll("modifygids[]"))
    assertEquals(HttpMethod.Get, reload.method)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun movingLocalFavoritesToACategoryAddsThemThenRemovesThem() {
    showLocal(signedIn = true)
    longPress(first)
    host.tapFab(MOVE)
    pick(FAVORITE_CATEGORIES[2])
    host.awaitUntil { !contains(LOCAL_FAVORITES.first().gid) }
    val add = site.requests.single { it.isPopup() }
    assertEquals(HttpMethod.Post, add.method)
    assertEquals(LOCAL_FAVORITES.first().gid.toString(), add.url.parameters["gid"])
    assertEquals("2", add.form()["favcat"])
    assertTrue(contains(LOCAL_FAVORITES.last().gid))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aFailedAddKeepsTheLocalFavorites() {
    uploads = false
    showLocal(signedIn = true)
    longPress(first)
    host.tapFab(MOVE)
    pick(FAVORITE_CATEGORIES[2])
    host.awaitUntil { site.requests.any { it.isPopup() } }
    host.awaitIdle()
    assertTrue(contains(LOCAL_FAVORITES.first().gid))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun movingCloudFavoritesToLocalSavesThem() {
    showCloud(2)
    longPress(FIRST_GALLERY)
    site.requests.clear()
    host.tapFab(MOVE)
    pick(host.string(R.string.local_favorites))
    host.awaitUntil { contains(CLOUD_GIDS.first()) }
    host.awaitUntil { site.requests.isNotEmpty() }
    assertEquals(listOf(HttpMethod.Get), site.requests.map { it.method })
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun movingCloudFavoritesBetweenCategoriesSendsTheMove() {
    showCloud(2)
    longPress(FIRST_GALLERY)
    site.requests.clear()
    host.tapFab(MOVE)
    pick(FAVORITE_CATEGORIES[3])
    host.awaitUntil { site.requests.size >= 2 }
    val (change, reload) = site.requests
    assertEquals(HttpMethod.Post, change.method)
    assertEquals("fav3", change.form()["ddact"])
    assertEquals(listOf(CLOUD_GIDS.first().toString()), change.form().getAll("modifygids[]"))
    assertEquals(HttpMethod.Get, reload.method)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun movingToTheSameCategoryChangesNothing() {
    showCloud(2)
    longPress(FIRST_GALLERY)
    site.requests.clear()
    host.tapFab(MOVE)
    pick(FAVORITE_CATEGORIES[2])
    host.awaitIdle()
    assertEquals(emptyList(), site.requests)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun downloadStartsTheSelectedGalleries() {
    shadowOf(ApplicationProvider.getApplicationContext<Application>())
      .grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
    showLocal()
    longPress(first)
    host.tapFab(DOWNLOAD)
    val application = shadowOf(composeRule.activity.application)
    host.awaitUntil { application.peekNextStartedService() != null }
    val started = application.nextStartedService
    assertEquals(DownloadService.ACTION_START, started.action)
    assertEquals(null, application.peekNextStartedService())
  }

  private fun showLocal(signedIn: Boolean = false) {
    Settings.hasSignedIn.value = signedIn
    Settings.recentFavCat = FAV_CAT_LOCAL
    host.show(first) { FavouritesScreen(navigator) }
  }

  private fun showCloud(category: Int) {
    Settings.hasSignedIn.value = true
    Settings.recentFavCat = category
    host.show { FavouritesScreen(navigator) }
  }

  private fun longPress(title: String) {
    composeRule.onNodeWithText(title).performTouchInput { longClick() }
    host.awaitIdle()
  }

  private fun tap(title: String) {
    composeRule.onNodeWithText(title).performTouchInput { click() }
    host.awaitIdle()
  }

  /** Picks [item] in the move dialog. */
  private fun pick(item: String) {
    host.awaitText(host.string(R.string.move_favorites_dialog_title))
    composeRule
      .onNode(hasText(item) and hasClickAction() and hasAnyAncestor(isDialog()))
      .performClick()
    host.awaitIdle()
  }

  private fun contains(gid: Long) = runBlocking { EhDB.containLocalFavorites(gid) }

  private fun HttpRequestData.isFavorites() =
    url.host == "e-hentai.org" && url.encodedPath == "/favorites.php"

  private fun HttpRequestData.isPopup() =
    url.host == "e-hentai.org" && url.encodedPath == "/gallerypopups.php"

  private fun HttpRequestData.form() = (body as FormDataContent).formData
}
