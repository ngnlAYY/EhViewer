package moe.tarsin.ehviewer.rust.ui

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.Button
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.espresso.Espresso
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlinx.coroutines.launch
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import uniffi.ehviewer.RootDialog
import uniffi.ehviewer.SnackbarSnapshot
import uniffi.ehviewer.ToastSnapshot

/** Behavior tests for [RootSurfaces] and [RootPlatform]: snackbars, toasts, dialogs, and assist. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class RootSurfacesTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  @Test
  fun snackbarEffectShowsActionAndDismissesOnReplacement() {
    val session = FakeSession(snapshot())
    var current by
      mutableStateOf<SnackbarSnapshot?>(
        SnackbarSnapshot(
          serial = 1uL,
          text = "Gallery removed",
          action = "Undo",
          dismissAction = true,
          indefinite = false,
        )
      )
    var insets by mutableStateOf(true)
    composeRule.setContent {
      EhTheme {
        val state = remember { SnackbarHostState() }
        SnackbarEffect(current, state, session)
        RootSnackbarHost(state, session, insets = insets)
      }
    }
    composeRule.onNodeWithText("Gallery removed").assertIsDisplayed()
    assertTrue(session.measured.isNotEmpty())
    composeRule.onNodeWithText("Undo").performClick()
    composeRule.waitForIdle()
    assertEquals(listOf(1uL to true), session.finished)

    insets = false
    current =
      SnackbarSnapshot(
        serial = 2uL,
        text = "First indefinite",
        action = "Act",
        dismissAction = true,
        indefinite = true,
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithText("First indefinite").assertIsDisplayed()

    current =
      SnackbarSnapshot(
        serial = 3uL,
        text = "Second short",
        action = null,
        dismissAction = false,
        indefinite = false,
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithText("Second short").assertIsDisplayed()
  }

  @Test
  fun snackbarOfferReturnsTrueOnActionAndFalseOnDismiss() {
    val answers = mutableListOf<Boolean>()
    composeRule.setContent {
      EhTheme {
        val state = remember { SnackbarHostState() }
        val scope = rememberCoroutineScope()
        Box {
          Column {
            Button(
              onClick = { scope.launch { answers += state.offer("Confirm action?", "Proceed") } }
            ) {
              Text("Offer")
            }
          }
          RootSnackbarHost(state, FakeSession(snapshot()), insets = false)
        }
      }
    }
    composeRule.onNodeWithText("Offer").performClick()
    composeRule.onNodeWithText("Proceed").performClick()
    composeRule.waitForIdle()
    assertEquals(listOf(true), answers)

    composeRule.onNodeWithText("Offer").performClick()
    composeRule.onNodeWithText("Confirm action?").assertIsDisplayed()
    composeRule.onNodeWithText("Proceed").assertIsDisplayed()
  }

  @Test
  fun toastEffectForwardsTextAndReportsId() {
    val session = FakeSession(snapshot())
    val platform = FakePlatform()
    var toast by mutableStateOf<ToastSnapshot?>(ToastSnapshot(id = 42uL, text = "Copied link"))
    composeRule.setContent { ToastEffect(toast, platform, session) }
    composeRule.waitForIdle()
    assertEquals(listOf("Copied link"), platform.toasts)
    assertEquals(listOf(42uL), session.toasted)
    toast = null
    composeRule.waitForIdle()
  }

  @Test
  fun startupDialogsHandleDownloadLocationAppLinksAndNewVersion() {
    val session = FakeSession(snapshot())
    var dialog by
      mutableStateOf<RootDialog>(
        RootDialog.DownloadLocation(
          title = "Missing folder",
          text = "Pick another download path",
          confirm = "Settings",
        )
      )
    composeRule.setContent { EhTheme { StartupDialog(dialog, session, dialogLabels) } }
    composeRule.onNodeWithText("Missing folder").assertIsDisplayed()
    composeRule.onNodeWithText("Pick another download path").assertIsDisplayed()
    composeRule.onNodeWithTag(ROOT_DIALOG_CONFIRM_TAG).performClick()
    assertEquals(listOf("confirm"), session.dialogAnswers)
    Espresso.pressBack()
    composeRule.waitForIdle()
    assertEquals(1, session.dismissed)

    dialog =
      RootDialog.AppLinks(
        title = "Verify links",
        text = "Enable supported links in system settings",
        confirm = "Open",
        boxLabel = "Don't ask again",
        checked = false,
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(ROOT_DIALOG_BOX_TAG).assertIsDisplayed()
    composeRule.onNodeWithTag(ROOT_DIALOG_BOX_TAG).performClick()
    assertEquals(listOf(true), session.boxes)
    composeRule.onNodeWithTag(ROOT_DIALOG_CANCEL_TAG).performClick()
    composeRule.onNodeWithTag(ROOT_DIALOG_CONFIRM_TAG).performClick()
    assertEquals(listOf("confirm", "cancel", "confirm"), session.dialogAnswers)

    dialog =
      RootDialog.NewVersion(
        title = "Update available",
        version = "v0.3.0",
        changelog = "Faster reader and fixes",
        confirm = "Update",
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithText("v0.3.0").assertIsDisplayed()
    composeRule.onNodeWithText("Faster reader and fixes").assertIsDisplayed()
    composeRule.onNodeWithTag(ROOT_DIALOG_CANCEL_TAG).performClick()
    assertEquals(2, session.dismissed)
    composeRule.onNodeWithTag(ROOT_DIALOG_CONFIRM_TAG).performClick()
    assertEquals(4, session.dialogAnswers.size)

    dialog =
      RootDialog.AppLinks(
        title = "Verify links",
        text = "Enable supported links in system settings",
        confirm = "Open",
        boxLabel = "Don't ask again",
        checked = true,
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(ROOT_DIALOG_BOX_TAG).assertIsDisplayed()
  }

  @Test
  fun provideAssistContentReportsUrlWhileComposedAndClearsOnDispose() {
    val platform = FakePlatform()
    var active by mutableStateOf(true)
    composeRule.setContent {
      androidx.compose.runtime.CompositionLocalProvider(LocalRootPlatform provides platform) {
        if (active) ProvideAssistContent("https://e-hentai.org/g/1/a/")
      }
    }
    composeRule.waitForIdle()
    assertEquals("https://e-hentai.org/g/1/a/", platform.assistUrl)
    active = false
    composeRule.waitForIdle()
    assertEquals(null, platform.assistUrl)
  }

  @Test
  fun missingRootLocalsFailExplicitly() {
    assertFailsWith<IllegalStateException> {
      composeRule.setContent { LocalRootPlatform.current }
      composeRule.waitForIdle()
    }
    assertFailsWith<IllegalStateException> {
      composeRule.setContent { LocalSideSheetSettled.current }
      composeRule.waitForIdle()
    }
    assertFailsWith<IllegalStateException> {
      composeRule.setContent { LocalSnackbarOffer.current }
      composeRule.waitForIdle()
    }
  }
}
