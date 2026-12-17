package moe.tarsin.ehviewer.rust.ui

import android.app.WallpaperColors
import android.app.WallpaperManager
import androidx.activity.ComponentActivity
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.expressiveLightColorScheme
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import com.materialkolor.dynamicColorScheme
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements
import uniffi.ehviewer.DarkMode

/**
 * Which colors the theme takes on each Android level: dynamic color from Android 12, the scheme
 * seeded by the wallpaper from Android 8.1 to 11, the baseline schemes otherwise, and black
 * surfaces in the dark scheme.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ThemeSchemeTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun schemeOf(mode: DarkMode, black: Boolean = false): ColorScheme {
    lateinit var scheme: ColorScheme
    composeRule.setContent {
      EhTheme(DefaultThemeSnapshot.copy(darkMode = mode, blackDarkTheme = black)) {
        scheme = MaterialTheme.colorScheme
      }
    }
    composeRule.waitForIdle()
    return scheme
  }

  @Test
  @Config(sdk = [26])
  fun beforeAndroid81TheBaselineLightSchemeApplies() {
    assertEquals(expressiveLightColorScheme().primary, schemeOf(DarkMode.LIGHT).primary)
  }

  @Test
  @Config(sdk = [26])
  fun beforeAndroid81TheBaselineDarkSchemeApplies() {
    assertEquals(darkColorScheme().primary, schemeOf(DarkMode.DARK).primary)
  }

  @Test
  @Config(sdk = [26])
  fun theBlackDarkThemeBlacksTheSurfacesOfTheBaselineDarkScheme() {
    val scheme = schemeOf(DarkMode.DARK, black = true)
    assertEquals(Color.Black, scheme.surface)
    assertEquals(Color.Black, scheme.background)
    assertEquals(Color.White, scheme.onSurface)
    assertEquals(darkColorScheme().primary, scheme.primary)
  }

  @Test
  @Config(sdk = [26])
  fun theBlackDarkThemeLeavesTheLightSchemeAlone() {
    assertEquals(
      expressiveLightColorScheme().surface,
      schemeOf(DarkMode.LIGHT, black = true).surface,
    )
  }

  @Test
  @Config(sdk = [28], shadows = [SeedColors::class])
  fun fromAndroid81TheWallpaperSeedsTheScheme() {
    val colors = SeedColors.colors
    val expected =
      dynamicColorScheme(
        primary = Color(colors.primaryColor.toArgb()),
        isDark = false,
        isAmoled = false,
        secondary = colors.secondaryColor?.toArgb()?.let(::Color),
        tertiary = colors.tertiaryColor?.toArgb()?.let(::Color),
      )
    val actual = schemeOf(DarkMode.LIGHT)
    assertEquals(expected.primary, actual.primary)
    assertEquals(expected.surfaceContainer, actual.surfaceContainer)
    assertNotEquals(expressiveLightColorScheme().primary, actual.primary)
  }

  @Test
  @Config(sdk = [36])
  fun fromAndroid12DynamicColorApplies() {
    assertNotEquals(expressiveLightColorScheme().primary, schemeOf(DarkMode.LIGHT).primary)
  }

  @Test
  @Config(sdk = [36])
  fun fromAndroid12TheBlackDarkThemeBlacksTheSurfaces() {
    val black = schemeOf(DarkMode.DARK, black = true)
    assertEquals(Color.Black, black.surface)
    assertEquals(Color.Black, black.background)
  }
}

/** The wallpaper colors the system extracted: a blue primary with a secondary and no tertiary. */
@Implements(WallpaperManager::class)
class SeedColors {
  @Implementation fun getWallpaperColors(which: Int): WallpaperColors = colors

  companion object {
    val colors: WallpaperColors =
      WallpaperColors(
        android.graphics.Color.valueOf(0xFF3366CCL.toInt()),
        android.graphics.Color.valueOf(0xFF66CC33L.toInt()),
        null,
      )
  }
}
