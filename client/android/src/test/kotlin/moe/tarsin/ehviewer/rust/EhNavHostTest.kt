package moe.tarsin.ehviewer.rust

import android.app.Application
import android.content.ComponentName
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.StateRestorationTester
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.swipeRight
import androidx.compose.ui.test.v2.runAndroidComposeUiTest
import androidx.test.core.app.ApplicationProvider
import kotlin.math.max
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DRAWER_HEADER_TAG
import moe.tarsin.ehviewer.rust.ui.DefaultThemeSnapshot
import moe.tarsin.ehviewer.rust.ui.EhApp
import moe.tarsin.ehviewer.rust.ui.EhNavHost
import moe.tarsin.ehviewer.rust.ui.EhTheme
import moe.tarsin.ehviewer.rust.ui.FAILURE_TAG
import moe.tarsin.ehviewer.rust.ui.FakePlatform
import moe.tarsin.ehviewer.rust.ui.FakeSession
import moe.tarsin.ehviewer.rust.ui.LOCK_TAG
import moe.tarsin.ehviewer.rust.ui.MENU_TAG
import moe.tarsin.ehviewer.rust.ui.PROMPT_CONFIRM_TAG
import moe.tarsin.ehviewer.rust.ui.PROMPT_FIELD_TAG
import moe.tarsin.ehviewer.rust.ui.StackSaver
import moe.tarsin.ehviewer.rust.ui.TITLE_TAG
import moe.tarsin.ehviewer.rust.ui.UP_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.LIST_TAG
import moe.tarsin.ehviewer.rust.ui.dialogLabels
import moe.tarsin.ehviewer.rust.ui.drawerEntryTag
import moe.tarsin.ehviewer.rust.ui.labels
import moe.tarsin.ehviewer.rust.ui.login.USERNAME_TAG
import moe.tarsin.ehviewer.rust.ui.reader.READER_TAG
import moe.tarsin.ehviewer.rust.ui.screen.comments.FakeCommentsScreen
import moe.tarsin.ehviewer.rust.ui.screen.detail.FakeDetailScreen
import moe.tarsin.ehviewer.rust.ui.screen.detail.commentsSnapshot
import moe.tarsin.ehviewer.rust.ui.screen.detail.detail
import moe.tarsin.ehviewer.rust.ui.screen.downloads.downloadTag
import moe.tarsin.ehviewer.rust.ui.screen.favorites.favoriteTag
import moe.tarsin.ehviewer.rust.ui.screen.history.historyTag
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeSurface
import moe.tarsin.ehviewer.rust.ui.screen.list.MENU_BUTTON_TAG
import moe.tarsin.ehviewer.rust.ui.screen.list.fakeList
import moe.tarsin.ehviewer.rust.ui.screen.list.galleryTag
import moe.tarsin.ehviewer.rust.ui.screen.progress.PROGRESS_TAG
import moe.tarsin.ehviewer.rust.ui.snapshot
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.rules.TestRule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import uniffi.ehviewer.ActionsSnapshot
import uniffi.ehviewer.DarkMode
import uniffi.ehviewer.Destination
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.ListQuery
import uniffi.ehviewer.PageArea
import uniffi.ehviewer.Phase
import uniffi.ehviewer.SavedEntry
import uniffi.ehviewer.SavedStack
import uniffi.ehviewer.StackEntry
import uniffi.ehviewer.UrlPrompt

/**
 * The navigation host over snapshots as Rust shows them: the top entry's placeholder, the modal
 * drawer with the labels of the snapshot's locale, system back sent to the navigator and the stack
 * restored from the saved state.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class EhNavHostTest {
  // The compose rule starts Compose's own host activity, which only debug builds of the test
  // manifest declare; the package manager of the test application learns it first.
  private val hostActivity = TestRule { base, _ ->
    val application = ApplicationProvider.getApplicationContext<Application>()
    shadowOf(application.packageManager)
      .addActivityIfNotPresent(
        ComponentName(application.packageName, ComponentActivity::class.java.name)
      )
    base
  }
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(hostActivity).around(composeRule)
  private val rule
    get() = composeRule

  private fun host(session: FakeSession) {
    rule.setContent {
      EhTheme {
        val current by session.snapshot.collectAsState()
        EhNavHost(current, session, dialogLabels, FakePlatform())
      }
    }
  }

  private fun pressBack() = rule.runOnUiThread {
    rule.activity.onBackPressedDispatcher.onBackPressed()
  }

  @Test
  fun aScreenWithoutItsOwnBarShowsTheTitleRustGivesInTheHostsBar() {
    val session = FakeSession(snapshot(listOf(Destination.HomePage, Destination.ImageSearch)))
    host(session)
    rule.onNodeWithTag(TITLE_TAG).assertTextEquals("图片搜索")
    assertEquals(listOf(1uL), session.imageSearches.keys.toList())
  }

  @Test
  fun theLockCoversTheShellTakesItsTouchesAndAsksOnFocus() {
    val session =
      FakeSession(snapshot(listOf(Destination.HomePage, Destination.ImageSearch), gestures = false))
    host(session)
    rule.onNodeWithTag(LOCK_TAG).assertDoesNotExist()
    assertEquals(0, session.lockFocuses)
    session.snapshot.value =
      snapshot(
        listOf(Destination.HomePage, Destination.ImageSearch),
        gestures = false,
        locked = true,
      )
    rule.waitForIdle()
    rule.onNodeWithTag(LOCK_TAG).assertIsDisplayed()
    assertEquals(1, session.lockFocuses)
    rule.onNodeWithTag(UP_TAG).performClick()
    assertEquals(0, session.backs)
    session.snapshot.value =
      snapshot(listOf(Destination.HomePage, Destination.ImageSearch), gestures = false)
    rule.waitForIdle()
    rule.onNodeWithTag(LOCK_TAG).assertDoesNotExist()
    rule.onNodeWithTag(UP_TAG).performClick()
    assertEquals(1, session.backs)
  }

  @OptIn(ExperimentalTestApi::class)
  private fun pressKeys(keys: List<Key>, rounds: Int = 1) {
    repeat(rounds) {
      for (key in keys) rule.onRoot().performKeyInput { pressKey(key) }
    }
    rule.waitForIdle()
  }

  @Test
  fun theKeysDoNotReachWhatTheLockCovers() {
    val stack = listOf(Destination.HomePage)
    val session = FakeSession(snapshot(stack, locked = true))
    val surface = FakeSurface(fakeList())
    session.surfaces[0uL] = surface
    host(session)
    rule.waitForIdle()
    val before = surface.calls.toList()
    pressKeys(listOf(Key.Tab, Key.Enter), rounds = TAB_ROUNDS)
    pressKeys(listOf(Key.DirectionDown, Key.DirectionCenter), rounds = TAB_ROUNDS)
    assertEquals(before, surface.calls)

    session.snapshot.value = snapshot(stack)
    rule.waitForIdle()
    pressKeys(listOf(Key.Tab, Key.Enter), rounds = TAB_ROUNDS)
    assertTrue(surface.calls.any { it.startsWith("open:") || it.startsWith("expanded:") })
  }

  @Test
  fun unlockingGivesNothingBehindTheLockTheFocus() {
    // A text field that takes the focus by itself would open the search bar.
    val stack = listOf(Destination.HomePage)
    val session = FakeSession(snapshot(stack, locked = true))
    host(session)
    session.snapshot.value = snapshot(stack)
    rule.waitForIdle()
    rule.onAllNodes(hasSetTextAction() and isFocused()).assertCountEquals(0)
  }

  @Test
  fun backAndTheVolumeKeysStillReachTheSystemWhileLocked() {
    val stack = listOf(Destination.HomePage, Destination.ImageSearch)
    val session = FakeSession(snapshot(stack, gestures = false, locked = true))
    host(session)
    rule.waitForIdle()
    fun press(code: Int): Boolean {
      var handled = false
      rule.runOnUiThread {
        val down = rule.activity.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        val up = rule.activity.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_UP, code))
        handled = down || up
      }
      rule.waitForIdle()
      return handled
    }
    assertFalse(press(KeyEvent.KEYCODE_VOLUME_UP))
    assertFalse(press(KeyEvent.KEYCODE_VOLUME_DOWN))
    // Android acts on these only when the window leaves them unhandled.
    assertFalse(press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE))
    assertFalse(press(KeyEvent.KEYCODE_HEADSETHOOK))
    assertFalse(press(KeyEvent.KEYCODE_MEDIA_NEXT))
    assertFalse(press(KeyEvent.KEYCODE_ESCAPE))
    assertFalse(press(KeyEvent.KEYCODE_BUTTON_B))
    press(KeyEvent.KEYCODE_BACK)
    assertEquals(1, session.backs)
  }

  @Test
  fun theLockTakesTheKeysFromTheReaderUntilItLifts() {
    val stack = listOf(Destination.HomePage, Destination.Reader(7L, "t", -1))
    val session = FakeSession(snapshot(stack, gestures = false))
    host(session)
    rule.waitForIdle()
    val reader = session.readers.getValue(1uL)
    session.snapshot.value = snapshot(stack, gestures = false, locked = true)
    rule.waitForIdle()
    pressKeys(listOf(Key.VolumeUp))
    assertTrue(reader.calls.none { it.startsWith("key ") })

    session.snapshot.value = snapshot(stack, gestures = false)
    rule.waitForIdle()
    pressKeys(listOf(Key.VolumeUp))
    assertTrue("key VOLUME_UP true" in reader.calls)
  }

  @Test
  fun aGalleryListDestinationShowsTheGalleryListScreenOfItsEntry() {
    val session = FakeSession(snapshot(listOf(Destination.HomePage)))
    host(session)
    rule.onNodeWithTag(galleryTag(0)).assertIsDisplayed()
    assertEquals(setOf(0uL), session.surfaces.keys)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun listVariantsDownloadsFavoritesAndHistoryShowTheirScreensAndOpenTheDrawer() {
    val session = FakeSession(snapshot(listOf(Destination.Subscription)))
    host(session)
    rule.onNodeWithTag(galleryTag(0)).assertIsDisplayed()
    rule.onNodeWithTag(MENU_BUTTON_TAG).performClick()
    rule.waitForIdle()
    rule.onNodeWithTag(drawerEntryTag(DrawerDestination.HOME_PAGE)).assertIsDisplayed()

    for (destination in
      listOf(
        Destination.Whatshot,
        Destination.Toplist,
        Destination.Downloads,
        Destination.Favourites,
        Destination.History,
      )) {
      session.snapshot.value = snapshot(listOf(destination))
      rule.waitForIdle()
    }
    rule.onNodeWithTag(historyTag(0)).assertIsDisplayed()
    assertEquals(setOf(0uL), session.downloadSurfaces.keys)
    assertEquals(setOf(0uL), session.favoriteSurfaces.keys)
    assertEquals(setOf(0uL), session.historySurfaces.keys)

    session.snapshot.value = snapshot(listOf(Destination.Downloads))
    rule.waitForIdle()
    rule.onNodeWithTag(downloadTag(0)).assertIsDisplayed()

    session.snapshot.value = snapshot(listOf(Destination.Favourites))
    rule.waitForIdle()
    rule.onNodeWithTag(favoriteTag(0)).assertIsDisplayed()
  }

  @Test
  fun keyEntryIdIsolatesUiStateAcrossEntriesWithTheSameDestination() {
    val session = FakeSession(snapshot(listOf(Destination.HomePage)))
    session.surfaces[0uL] =
      moe.tarsin.ehviewer.rust.ui.screen.list.FakeSurface(
        fakeList(count = 40).copy(actions = ActionsSnapshot(null, "Notice 0"))
      )
    host(session)
    rule.waitForIdle()
    assertEquals(listOf("Notice 0"), session.tips)
    rule.onNodeWithTag(LIST_TAG).performScrollToIndex(25)
    rule.onNodeWithTag(galleryTag(0)).assertDoesNotExist()

    session.surfaces[1uL] =
      moe.tarsin.ehviewer.rust.ui.screen.list.FakeSurface(fakeList(count = 40))
    val current = session.snapshot.value
    session.snapshot.value =
      current.copy(stack = listOf(StackEntry(1uL, Destination.HomePage, "主页", true)))
    rule.waitForIdle()
    rule.onNodeWithTag(galleryTag(0)).assertIsDisplayed()
  }

  @Test
  fun aReadyShellWithAnEmptyStackShowsNothing() {
    val session = FakeSession(snapshot(emptyList(), phase = Phase.Ready))
    host(session)
    rule.onNodeWithTag(TITLE_TAG).assertTextEquals("")
  }

  @Test
  fun theDetailCommentsAndProgressScreensDrawTheirOwnBar() {
    val session =
      FakeSession(
        snapshot(
          listOf(
            Destination.HomePage,
            Destination.GalleryDetail(7L, "t", 0),
            Destination.GalleryComments(7L),
            Destination.Progress(7L, "p", 1),
          )
        )
      )
    session.details[1uL] = FakeDetailScreen(detail())
    session.commentScreens[2uL] = FakeCommentsScreen(commentsSnapshot())
    host(session)
    rule.onNodeWithTag(TITLE_TAG).assertDoesNotExist()
    rule.onNodeWithTag(PROGRESS_TAG).assertIsDisplayed()
    session.snapshot.value =
      snapshot(
        listOf(
          Destination.HomePage,
          Destination.GalleryDetail(7L, "t", 0),
          Destination.GalleryComments(7L),
        )
      )
    rule.waitForIdle()
    rule.onNodeWithText("Reader one").assertIsDisplayed()
    session.snapshot.value =
      snapshot(listOf(Destination.HomePage, Destination.GalleryDetail(7L, "t", 0)))
    rule.waitForIdle()
    rule.onNodeWithText("Commented gallery").assertIsDisplayed()
    rule.onNodeWithTag(TITLE_TAG).assertDoesNotExist()
    assertEquals(
      setOf(1uL, 2uL, 3uL),
      (session.details.keys + session.commentScreens.keys + session.progresses.keys),
    )
  }

  @Test
  fun theReaderDestinationsShowTheReaderOfTheirEntryWithoutTheShellBar() {
    val session = FakeSession(snapshot(listOf(Destination.HomePage), gestures = false))
    host(session)
    for (reader in listOf(Destination.Reader(7L, "t", -1), Destination.ReaderArchive("/a/b.cbz"))) {
      session.snapshot.value = snapshot(listOf(Destination.HomePage, reader), gestures = false)
      rule.waitForIdle()
      rule.onNodeWithTag(READER_TAG).assertIsDisplayed()
      rule.onNodeWithTag(TITLE_TAG).assertDoesNotExist()
      assertEquals(setOf(1uL), session.readers.keys)
    }
  }

  @Test
  fun theSignInScreensFillTheWindowWithNoTopBar() {
    val session = FakeSession(snapshot(listOf(Destination.SignIn), gestures = false))
    host(session)
    rule.onNodeWithTag(USERNAME_TAG).assertIsDisplayed()
    rule.onNodeWithTag(TITLE_TAG).assertDoesNotExist()
    session.snapshot.value =
      snapshot(listOf(Destination.SignIn, Destination.WebViewSignIn), gestures = false)
    rule.waitForIdle()
    rule.onNodeWithTag(USERNAME_TAG).assertDoesNotExist()
    rule.onNodeWithTag(TITLE_TAG).assertDoesNotExist()
    rule.onNodeWithTag(UP_TAG).assertDoesNotExist()
    assertEquals(listOf(1uL), session.webViews.keys.toList())
    assert(session.webViews.getValue(1uL).areas.isNotEmpty())
  }

  @Test
  fun theLockAndALeftEntryHideThePlatformPage() {
    val stack = listOf(Destination.SignIn, Destination.WebViewSignIn)
    val session = FakeSession(snapshot(stack, gestures = false, locked = true))
    host(session)
    rule.waitForIdle()
    val areas = session.webViews.getValue(1uL).areas
    val hidden = PageArea(0, 0, 0, 0)
    assertEquals(listOf(hidden), areas.distinct())
    session.snapshot.value = snapshot(stack, gestures = false)
    rule.waitForIdle()
    val shown = areas.last()
    assert(shown.width > 0 && shown.height > 0)
    session.snapshot.value = snapshot(stack, gestures = false, locked = true)
    rule.waitForIdle()
    assertEquals(hidden, areas.last())
    session.snapshot.value = snapshot(stack, gestures = false)
    rule.waitForIdle()
    assertEquals(shown, areas.last())
    session.snapshot.value = snapshot(listOf(Destination.SignIn), gestures = false)
    rule.waitForIdle()
    assertEquals(hidden, areas.last())
  }

  @Test
  fun theSitePagesDrawTheirOwnBarAndFillTheWindowBelowIt() {
    val session = FakeSession(snapshot(listOf(Destination.HomePage, Destination.MyTags)))
    host(session)
    rule.onNodeWithTag(TITLE_TAG).assertDoesNotExist()
    assertEquals(listOf(1uL), session.sitePages.keys.toList())
    assert(session.sitePages.getValue(1uL).areas.isNotEmpty())
    session.snapshot.value =
      snapshot(listOf(Destination.HomePage, Destination.MyTags, Destination.UserConfig))
    rule.waitForIdle()
    assertEquals(listOf(1uL, 2uL), session.sitePages.keys.toList())
    assert(session.sitePages.getValue(2uL).areas.isNotEmpty())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theOpenDrawerListsEveryDestinationInRustsLabels() {
    host(FakeSession(snapshot(open = true)))
    for ((destination, label) in labels) {
      rule.onNodeWithTag(drawerEntryTag(destination)).assertIsDisplayed()
      rule.onNodeWithTag(drawerEntryTag(destination)).assertTextEquals(label)
    }
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theDrawerStartsWithTheHeaderImageAboveTheEntries() {
    host(FakeSession(snapshot(open = true)))
    rule.onNodeWithTag(DRAWER_HEADER_TAG).assertIsDisplayed()
    val header = rule.onNodeWithTag(DRAWER_HEADER_TAG).fetchSemanticsNode().boundsInRoot
    val first =
      rule
        .onNodeWithTag(drawerEntryTag(DrawerDestination.HOME_PAGE))
        .fetchSemanticsNode()
        .boundsInRoot
    assertEquals(0f, header.top)
    assert(header.bottom <= first.top)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aDrawerFlungOpenRestsWhereItOpensOnceRustShowsItOpen() {
    val session = FakeSession(snapshot())
    host(session)
    rule.mainClock.autoAdvance = false
    rule.onRoot().performTouchInput {
      swipeRight(startX = width * 0.2f, endX = width * 0.9f, durationMillis = 60)
    }
    var furthest = Float.NEGATIVE_INFINITY
    repeat(60) {
      rule.mainClock.advanceTimeByFrame()
      // Rust shows the drawer the way the host last said it settled.
      session.settled.lastOrNull()?.let { session.snapshot.value = snapshot(open = it) }
      rule.onAllNodesWithTag(DRAWER_HEADER_TAG).fetchSemanticsNodes().forEach {
        furthest = max(furthest, it.boundsInRoot.left)
      }
    }
    assertEquals(listOf(true), session.settled)
    assertEquals(0f, furthest)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aTapOnAnEntrySendsItsDestination() {
    val session = FakeSession(snapshot(open = true))
    host(session)
    rule.onNodeWithTag(drawerEntryTag(DrawerDestination.SETTINGS)).performClick()
    assertEquals(listOf(DrawerDestination.SETTINGS), session.selected)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theDrawerFollowsTheSnapshotAndReportsWhatTheUserDid() {
    val session =
      FakeSession(snapshot(listOf(Destination.ImageSearch), DrawerDestination.HOME_PAGE))
    host(session)
    rule.onNodeWithTag(MENU_TAG).performClick()
    rule.waitForIdle()
    rule.onNodeWithTag(drawerEntryTag(DrawerDestination.HOME_PAGE)).assertIsDisplayed()
    assertEquals(listOf(true), session.settled)

    session.snapshot.value = snapshot(open = true)
    rule.waitForIdle()
    assertEquals(listOf(true), session.settled)
    session.snapshot.value = snapshot(open = false)
    rule.waitForIdle()
    assertEquals(listOf(true), session.settled)
  }

  @Test
  fun systemBackGoesToTheNavigatorAndThePoppedEntryLeaves() {
    val session =
      FakeSession(snapshot(listOf(Destination.HomePage, Destination.ImageSearch), gestures = false))
    host(session)
    rule.onNodeWithTag(TITLE_TAG).assertTextEquals("图片搜索")
    pressBack()
    rule.waitForIdle()
    assertEquals(1, session.backs)
    rule.onNodeWithTag(TITLE_TAG).assertDoesNotExist()
    assertEquals(listOf(0uL), session.surfaces.keys.toList())
  }

  @Test
  fun theUpButtonOfAnInnerScreenSendsBack() {
    val session =
      FakeSession(snapshot(listOf(Destination.HomePage, Destination.ImageSearch), gestures = false))
    host(session)
    rule.onNodeWithTag(UP_TAG).performClick()
    rule.waitForIdle()
    assertEquals(1, session.backs)
    rule.onNodeWithTag(TITLE_TAG).assertDoesNotExist()
    assertEquals(listOf(0uL), session.surfaces.keys.toList())
  }

  @Test
  fun theUrlPromptEditsAndConfirmsOrDismisses() {
    val session = FakeSession(snapshot(prompt = UrlPrompt("Can't parse the URL", "nonsense")))
    host(session)
    rule.onNodeWithText("Can't parse the URL").assertIsDisplayed()
    rule.onNodeWithTag(PROMPT_FIELD_TAG).performTextReplacement("edited")
    rule.onNodeWithTag(PROMPT_CONFIRM_TAG).performClick()
    assertEquals(listOf("edited"), session.confirmed)
    rule.onNodeWithText("Cancel").performClick()
    assertEquals(1, session.dismissed)
  }

  @Test
  fun aFailedStartShowsItsMessage() {
    host(FakeSession(snapshot(listOf(), phase = Phase.Failed("no platform"))))
    rule.onNodeWithTag(FAILURE_TAG).assertTextEquals("no platform")
  }

  @Test
  fun theApplicationReadsTheThemeAgainWhenTheServicesStart() {
    val session = FakeSession(snapshot(phase = Phase.Starting))
    rule.setContent { EhApp(start = { session }, labels = dialogLabels, platform = FakePlatform()) }
    rule.waitForIdle()
    assertEquals(1, session.reloads)
    session.snapshot.value = snapshot()
    rule.waitForIdle()
    assertEquals(2, session.reloads)
  }

  @OptIn(ExperimentalTestApi::class)
  @Test
  fun theStackComesBackFromTheSavedState() =
    runAndroidComposeUiTest<ComponentActivity> {
      val application = ApplicationProvider.getApplicationContext<Application>()
      shadowOf(application.packageManager)
        .addActivityIfNotPresent(
          ComponentName(application.packageName, ComponentActivity::class.java.name)
        )
      val restoredStacks = mutableListOf<SavedStack?>()
      val stack = listOf(Destination.HomePage, Destination.GalleryDetail(9L, "token", 2))
      val session = FakeSession(snapshot(stack))
      val tester = StateRestorationTester(this)
      tester.setContent {
        EhApp(
          start = { restored ->
            restoredStacks += restored
            session
          },
          labels = dialogLabels,
          platform = FakePlatform(),
        )
      }
      assertNull(restoredStacks.single())
      tester.emulateSaveAndRestore()
      assertEquals(2, restoredStacks.size)
      val restored = assertNotNull(restoredStacks.last())
      assertEquals(stack, restored.entries.map { it.destination })
      assertEquals(1u, restored.version)
    }

  @Test
  fun everyDestinationSurvivesTheSavedState() {
    val query = ListQuery(1, "p", null, "s", 2, 3, "k", null, 4, 5, 6, 7, 8)
    val destinations =
      listOf(
        Destination.SignIn,
        Destination.WebViewSignIn,
        Destination.HomePage,
        Destination.Subscription,
        Destination.Whatshot,
        Destination.Toplist,
        Destination.Favourites,
        Destination.History,
        Destination.Downloads,
        Destination.Settings,
        Destination.DownloadSettings,
        Destination.EhSettings,
        Destination.PrivacySettings,
        Destination.AdvancedSettings,
        Destination.AboutSettings,
        Destination.Filter,
        Destination.MyTags,
        Destination.UserConfig,
        Destination.Licenses,
        Destination.ImageSearch,
        Destination.GalleryList(query),
        Destination.GalleryDetail(1L, "t", 2),
        Destination.GalleryComments(3L),
        Destination.Progress(4L, "p", 5),
        Destination.Reader(6L, "r", -1),
        Destination.ReaderArchive("/a.zip"),
      )
    val saved =
      SavedStack(
        1u,
        destinations.mapIndexed { index, destination ->
          SavedEntry(
            destination,
            if (index % 2 == 0) "{\"kept\":$index}" else null,
            if (index % 3 == 0) null else index.toULong(),
          )
        },
      )
    assertEquals(saved, StackSaver.decode(StackSaver.encode(saved)))
    assertNull(StackSaver.decode(null))
    assertNull(StackSaver.decode(listOf(1L)))
    assertNull(StackSaver.decode(listOf(1L, listOf(listOf("Unknown")))))
    assertNull(StackSaver.decode(listOf(1L, listOf(listOf("Reader", 1L)))))
    assertNull(StackSaver.decode(listOf(1L, listOf(listOf(listOf("Unknown"), null)))))
    assertNull(StackSaver.decode(listOf(1L, listOf(listOf(listOf("Reader", 1L), "s")))))
    assertEquals(
      SavedStack(1u, listOf(SavedEntry(Destination.History, null))),
      StackSaver.decode(listOf(1L, listOf(listOf(listOf("History"), 5)))),
    )
  }

  @Test
  fun aListKeepsItsPlaceWhileAnotherEntryCoversIt() {
    val session = FakeSession(snapshot(listOf(Destination.HomePage)))
    val surface = FakeSurface(fakeList(count = 80))
    session.surfaces[0uL] = surface
    host(session)
    rule.onNodeWithTag(LIST_TAG).performScrollToIndex(60)
    rule.onNodeWithTag(galleryTag(60)).assertIsDisplayed()
    session.snapshot.value = snapshot(listOf(Destination.HomePage, Destination.ImageSearch))
    rule.waitForIdle()
    session.snapshot.value = snapshot(listOf(Destination.HomePage))
    rule.waitForIdle()
    rule.onNodeWithTag(galleryTag(60)).assertIsDisplayed()
    // A new list starts at the top, also when it was reset while covered.
    session.snapshot.value = snapshot(listOf(Destination.HomePage, Destination.ImageSearch))
    rule.waitForIdle()
    surface.state.value = surface.state.value!!.copy(scrollResets = 7uL)
    session.snapshot.value = snapshot(listOf(Destination.HomePage))
    rule.waitForIdle()
    rule.onNodeWithTag(galleryTag(0)).assertIsDisplayed()
  }

  @Test
  fun anEntryPushedWhereOneLeftStartsAtTheTop() {
    val query = Destination.HomePage
    val session = FakeSession(snapshot(listOf(Destination.ImageSearch, query)))
    session.surfaces[1uL] = FakeSurface(fakeList(count = 80))
    host(session)
    rule.onNodeWithTag(LIST_TAG).performScrollToIndex(60)
    session.snapshot.value = snapshot(listOf(Destination.ImageSearch))
    rule.waitForIdle()
    session.snapshot.value = snapshot(listOf(Destination.ImageSearch, query))
    rule.waitForIdle()
    rule.onNodeWithTag(galleryTag(0)).assertIsDisplayed()
  }

  @Test
  fun theNightModeFollowsTheThemeOnceTheServicesRun() {
    val session = FakeSession(snapshot(phase = Phase.Starting))
    val platform = FakePlatform()
    rule.setContent { EhApp(start = { session }, labels = dialogLabels, platform = platform) }
    rule.waitForIdle()
    assertEquals(emptyList(), platform.darkModes)
    session.theme.value = DefaultThemeSnapshot.copy(darkMode = DarkMode.DARK)
    session.snapshot.value = snapshot()
    rule.waitForIdle()
    assertEquals(listOf(DarkMode.DARK), platform.darkModes)
    session.theme.value = session.theme.value.copy(animateItems = false)
    rule.waitForIdle()
    session.theme.value = session.theme.value.copy(darkMode = DarkMode.LIGHT)
    rule.waitForIdle()
    assertEquals(listOf(DarkMode.DARK, DarkMode.LIGHT), platform.darkModes)
  }

  @Test
  fun aPauseAndResumeWithinOneFrameReachRust() {
    val session = FakeSession(snapshot())
    val platform = FakePlatform()
    rule.setContent {
      EhTheme {
        val current by session.snapshot.collectAsState()
        EhNavHost(current, session, dialogLabels, platform)
      }
    }
    rule.waitForIdle()
    // Nothing is sent for a window that was never resumed.
    assertEquals(emptyList(), session.lifecycle)
    platform.resumed.value = true
    rule.waitForIdle()
    assertEquals(listOf("resumed"), session.lifecycle)
    rule.mainClock.autoAdvance = false
    rule.runOnUiThread { platform.resumed.value = false }
    rule.mainClock.scheduler.runCurrent()
    rule.runOnUiThread { platform.resumed.value = true }
    rule.mainClock.scheduler.runCurrent()
    rule.mainClock.autoAdvance = true
    rule.waitForIdle()
    assertEquals(listOf("resumed", "paused", "resumed"), session.lifecycle)
  }

  @OptIn(ExperimentalTestApi::class)
  @Test
  fun aListKeepsItsPlaceAcrossARecreationAndANewProcess() =
    runAndroidComposeUiTest<ComponentActivity> {
      fun session(id: ULong) =
        FakeSession(snapshot(listOf(Destination.HomePage))).apply {
          snapshot.value =
            snapshot.value.copy(stack = listOf(StackEntry(id, Destination.HomePage, "主页", true)))
          surfaces[id] = FakeSurface(fakeList(count = 80))
        }
      // A new process shows no entry until its services run.
      fun restart(next: FakeSession, replace: (FakeSession) -> Unit, restore: () -> Unit) {
        val ready = next.snapshot.value
        next.snapshot.value = snapshot(emptyList(), phase = Phase.Starting)
        replace(next)
        restore()
        waitForIdle()
        next.snapshot.value = ready
        waitForIdle()
      }
      var current = session(0uL)
      val tester = StateRestorationTester(this)
      tester.setContent {
        EhTheme {
          val session = remember { current }
          val shown by session.snapshot.collectAsState()
          EhNavHost(shown, session, dialogLabels, FakePlatform())
        }
      }
      onNodeWithTag(LIST_TAG).performScrollToIndex(60)
      tester.emulateSaveAndRestore()
      onNodeWithTag(galleryTag(60)).assertIsDisplayed()
      // The restored entry has the identity it had.
      restart(session(0uL), { current = it }, tester::emulateSaveAndRestore)
      onNodeWithTag(galleryTag(60)).assertIsDisplayed()
      // Another entry does not get what this one saved.
      restart(session(1uL), { current = it }, tester::emulateSaveAndRestore)
      onNodeWithTag(galleryTag(0)).assertIsDisplayed()
    }

  private companion object {
    /** Enough focus steps to pass the list's bar and reach its entries. */
    const val TAB_ROUNDS = 14
  }
}
