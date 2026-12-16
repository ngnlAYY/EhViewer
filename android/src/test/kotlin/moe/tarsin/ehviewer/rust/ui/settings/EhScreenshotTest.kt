package moe.tarsin.ehviewer.rust.ui.settings

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.EXPANDED
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.RowId
import uniffi.ehviewer.SettingsDialog
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.StyleSpan
import uniffi.ehviewer.StyledText
import uniffi.ehviewer.TextStyle

/** The EH page and its dialogs in the states of the original's baselines. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class EhScreenshotTest {
  private val rule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(rule)

  private val shots = SettingsShots(rule, "eh")

  private fun page(snapshot: uniffi.ehviewer.SettingsSnapshot) =
    shots.settings(snapshot, SettingsKind.EH, "EH")

  private val warningLine = "Identity cookies can be used to sign in to this account."

  private fun signOut(igneous: String?) =
    SettingsDialog.SignOut(
      StyledText(
        warningLine + "\nKEEP IT SAFE",
        listOf(
          StyleSpan(
            TextStyle.BOLD,
            warningLine.length.toUInt() + 1u,
            warningLine.length.toUInt() + 13u,
          )
        ),
      ),
      "ipb_member_id: 1234567\nipb_pass_hash: 0123456789abcdef0123456789abcdef\nigneous: ${igneous ?: "null"}",
      "Sign out",
      if (igneous != null) "Clear igneous" else null,
    )

  private fun favorites(slots: Int, selected: Int) =
    SettingsDialog.Choose(
      "Default favorites collection",
      listOf("Disabled", "Local Favorites") + List(slots) { "Favorites $it" },
      selected,
    )

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignedOut() {
    page(Fixtures.eh(signedIn = false))
    shots.capture("compact_signed_out")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignedIn() {
    page(Fixtures.eh())
    shots.capture("compact_signed_in")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignedInEnd() {
    page(Fixtures.eh(news = true))
    shots.scrollTo(RowId.HIDE_HV_EVENTS)
    shots.capture("compact_signed_in_end")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedSignedIn() {
    page(Fixtures.eh())
    shots.capture("expanded_signed_in")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignOutDialog() {
    page(Fixtures.with(Fixtures.eh(), signOut("fedcba987")))
    shots.capture("compact_sign_out_dialog")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSignOutDialogWithoutIgneous() {
    page(Fixtures.with(Fixtures.eh(), signOut(null)))
    shots.capture("compact_sign_out_dialog_without_igneous")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFavSlotSignedIn() {
    page(Fixtures.with(Fixtures.eh(), favorites(10, 0)))
    shots.capture("compact_fav_slot_signed_in")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFavSlotSignedOut() {
    page(
      Fixtures.with(Fixtures.eh(signedIn = false, favorites = "Local Favorites"), favorites(0, 1))
    )
    shots.capture("compact_fav_slot_signed_out")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFavSlotPicked() {
    page(Fixtures.eh(favorites = "Favorites 3"))
    shots.capture("compact_fav_slot_picked")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactNewsTimePicker() {
    val shell = page(Fixtures.eh(news = true))
    shots.scrollTo(RowId.REQUEST_NEWS_TIME)
    shots.update(
      shell,
      Fixtures.with(
        Fixtures.eh(news = true),
        SettingsDialog.Time("Set time to request news", 8, 30),
      ),
    )
    shots.capture("compact_news_time_picker")
  }
}
