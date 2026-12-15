package moe.tarsin.ehviewer.rust

import android.app.Application
import android.content.ComponentName
import androidx.activity.ComponentActivity
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.StateRestorationTester
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.v2.runAndroidComposeUiTest
import androidx.test.core.app.ApplicationProvider
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlinx.coroutines.flow.MutableStateFlow
import moe.tarsin.ehviewer.rust.ui.DefaultThemeSnapshot
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.EhApp
import moe.tarsin.ehviewer.rust.ui.EhNavHost
import moe.tarsin.ehviewer.rust.ui.EhTheme
import moe.tarsin.ehviewer.rust.ui.FAILURE_TAG
import moe.tarsin.ehviewer.rust.ui.MENU_TAG
import moe.tarsin.ehviewer.rust.ui.PROMPT_CONFIRM_TAG
import moe.tarsin.ehviewer.rust.ui.PROMPT_FIELD_TAG
import moe.tarsin.ehviewer.rust.ui.ShellSession
import moe.tarsin.ehviewer.rust.ui.StackSaver
import moe.tarsin.ehviewer.rust.ui.TITLE_TAG
import moe.tarsin.ehviewer.rust.ui.UP_TAG
import moe.tarsin.ehviewer.rust.ui.drawerEntryTag
import moe.tarsin.ehviewer.rust.ui.login.FakeSignInSession
import moe.tarsin.ehviewer.rust.ui.login.FakeWebViewSession
import moe.tarsin.ehviewer.rust.ui.login.SignInSession
import moe.tarsin.ehviewer.rust.ui.login.USERNAME_TAG
import moe.tarsin.ehviewer.rust.ui.login.WebViewSignInSession
import moe.tarsin.ehviewer.rust.ui.placeholderTag
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.rules.TestRule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import uniffi.ehviewer.Destination
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.DrawerEntry
import uniffi.ehviewer.DrawerSnapshot
import uniffi.ehviewer.ListQuery
import uniffi.ehviewer.Notifications
import uniffi.ehviewer.Phase
import uniffi.ehviewer.RootSnapshot
import uniffi.ehviewer.SavedEntry
import uniffi.ehviewer.SavedStack
import uniffi.ehviewer.ShellSnapshot
import uniffi.ehviewer.StackEntry
import uniffi.ehviewer.ThemeSnapshot
import uniffi.ehviewer.UrlPrompt

/** A session whose snapshot a test sets and whose inputs it records. */
private class FakeSession(initial: ShellSnapshot) : ShellSession {
  override val snapshot: MutableStateFlow<ShellSnapshot> = MutableStateFlow(initial)
  val selected = mutableListOf<DrawerDestination>()
  val settled = mutableListOf<Boolean>()
  val confirmed = mutableListOf<String>()
  var dismissed = 0
  var backs = 0

  override fun select(destination: DrawerDestination) {
    selected += destination
  }

  override fun drawerSettled(open: Boolean) {
    settled += open
  }

  /** Pops like the navigator: the top entry leaves while another one is below it. */
  override fun back(): Boolean {
    backs++
    val current = snapshot.value
    if (current.stack.size < 2) return false
    snapshot.value = current.copy(stack = current.stack.dropLast(1))
    return true
  }

  override fun confirmUrlText(text: String) {
    confirmed += text
  }

  override fun dismissDialog() {
    dismissed++
  }

  val signIns = mutableMapOf<ULong, FakeSignInSession>()
  val webViews = mutableMapOf<ULong, FakeWebViewSession>()

  override fun signIn(entry: ULong): SignInSession = signIns.getOrPut(entry) { FakeSignInSession() }

  override fun webViewSignIn(entry: ULong): WebViewSignInSession =
    webViews.getOrPut(entry) { FakeWebViewSession() }

  override fun saveStack(): SavedStack =
    SavedStack(1u, snapshot.value.stack.map { SavedEntry(it.destination) })

  override val theme: MutableStateFlow<ThemeSnapshot> = MutableStateFlow(DefaultThemeSnapshot)
  var reloads = 0

  override fun reloadTheme() {
    reloads++
  }
}

private val labels =
  listOf(
    DrawerDestination.HOME_PAGE to "主页",
    DrawerDestination.SUBSCRIPTION to "订阅",
    DrawerDestination.WHATSHOT to "热门",
    DrawerDestination.TOPLIST to "排行榜",
    DrawerDestination.FAVOURITES to "收藏",
    DrawerDestination.HISTORY to "历史",
    DrawerDestination.DOWNLOADS to "下载",
    DrawerDestination.SETTINGS to "设置",
  )

private fun snapshot(
  stack: List<Destination> = listOf(Destination.HomePage),
  selected: DrawerDestination = DrawerDestination.HOME_PAGE,
  open: Boolean = false,
  gestures: Boolean = true,
  phase: Phase = Phase.Ready,
  prompt: UrlPrompt? = null,
  back: Boolean = stack.size > 1,
) =
  ShellSnapshot(
    revision = 0uL,
    locale = "zh-CN",
    phase = phase,
    stack = stack.mapIndexed { index, d -> StackEntry(index.toULong(), d, index == 0) },
    application =
      RootSnapshot(
        drawer =
          DrawerSnapshot(
            entries = labels.map { (d, label) -> DrawerEntry(d, label, d == selected) },
            open = open,
            gestures = gestures,
          ),
        signInRequired = false,
        notifications = Notifications.NOT_ASKED,
        urlPrompt = prompt,
        backEnabled = back,
      ),
  )

private val dialogLabels = DialogLabels("OK", "Cancel")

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
        EhNavHost(current, session, dialogLabels)
      }
    }
  }

  private fun pressBack() = rule.runOnUiThread {
    rule.activity.onBackPressedDispatcher.onBackPressed()
  }

  @Test
  fun theTopEntryShowsItsPlaceholderNamedAfterItsDestination() {
    host(FakeSession(snapshot(listOf(Destination.HomePage, Destination.GalleryDetail(7L, "t", 0)))))
    rule.onNodeWithTag(TITLE_TAG).assertTextEquals("Gallery 7")
    rule.onNodeWithTag(placeholderTag(1uL)).assertIsDisplayed()
  }

  @Test
  fun theSignInScreensFillTheWindowWithNoTopBar() {
    val session = FakeSession(snapshot(listOf(Destination.SignIn), gestures = false))
    host(session)
    rule.onNodeWithTag(USERNAME_TAG).assertIsDisplayed()
    rule.onNodeWithTag(TITLE_TAG).assertDoesNotExist()
    rule.onNodeWithTag(placeholderTag(0uL)).assertDoesNotExist()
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
  fun theOpenDrawerListsEveryDestinationInRustsLabels() {
    host(FakeSession(snapshot(open = true)))
    for ((destination, label) in labels) {
      rule.onNodeWithTag(drawerEntryTag(destination)).assertIsDisplayed()
      rule.onNodeWithTag(drawerEntryTag(destination)).assertTextEquals(label)
    }
  }

  @Test
  fun aTapOnAnEntrySendsItsDestination() {
    val session = FakeSession(snapshot(open = true))
    host(session)
    rule.onNodeWithTag(drawerEntryTag(DrawerDestination.SETTINGS)).performClick()
    assertEquals(listOf(DrawerDestination.SETTINGS), session.selected)
  }

  @Test
  fun theDrawerFollowsTheSnapshotAndReportsWhatTheUserDid() {
    val session = FakeSession(snapshot())
    host(session)
    rule.onNodeWithTag(MENU_TAG).performClick()
    rule.waitForIdle()
    rule.onNodeWithTag(drawerEntryTag(DrawerDestination.HISTORY)).assertIsDisplayed()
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
      FakeSession(snapshot(listOf(Destination.HomePage, Destination.Settings), gestures = false))
    host(session)
    rule.onNodeWithTag(TITLE_TAG).assertTextEquals("Settings")
    pressBack()
    rule.waitForIdle()
    assertEquals(1, session.backs)
    rule.onNodeWithTag(TITLE_TAG).assertTextEquals("Homepage")
  }

  @Test
  fun theUpButtonOfAnInnerScreenSendsBack() {
    val session =
      FakeSession(snapshot(listOf(Destination.HomePage, Destination.Settings), gestures = false))
    host(session)
    rule.onNodeWithTag(UP_TAG).performClick()
    assertEquals(1, session.backs)
    rule.onNodeWithTag(TITLE_TAG).assertTextEquals("Homepage")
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
    rule.setContent { EhApp(start = { session }, labels = dialogLabels) }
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
    val saved = SavedStack(1u, destinations.map { SavedEntry(it) })
    assertEquals(saved, StackSaver.decode(StackSaver.encode(saved)))
    assertNull(StackSaver.decode(null))
    assertNull(StackSaver.decode(listOf(1L)))
    assertNull(StackSaver.decode(listOf(1L, listOf(listOf("Unknown")))))
    assertNull(StackSaver.decode(listOf(1L, listOf(listOf("Reader", 1L)))))
  }
}
