package moe.tarsin.ehviewer.rust.ui

import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.unit.dp
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.DarkMode

/** The theme's colors, typography and shapes on Android 12 and later (dynamic color). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class ThemeScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun theme(mode: DarkMode, black: Boolean = false) =
    DefaultThemeSnapshot.copy(darkMode = mode, blackDarkTheme = black)

  @Test
  fun lightColors() {
    composeRule.show(theme(DarkMode.LIGHT)) { Swatches() }
    composeRule.capture("theme", "light_colors")
  }

  @Test
  fun darkColors() {
    composeRule.show(theme(DarkMode.DARK)) { Swatches() }
    composeRule.capture("theme", "dark_colors")
  }

  @Test
  fun blackDarkColors() {
    composeRule.show(theme(DarkMode.DARK, black = true)) { Swatches() }
    composeRule.capture("theme", "black_dark_colors")
  }

  @Test
  fun typographyAndShapes() {
    composeRule.show(theme(DarkMode.LIGHT)) { TypeAndShapes() }
    composeRule.capture("theme", "typography_and_shapes")
  }
}

@Composable
private fun Swatches() {
  val scheme = MaterialTheme.colorScheme
  val roles =
    listOf(
      "primary" to scheme.primary,
      "primaryContainer" to scheme.primaryContainer,
      "secondary" to scheme.secondary,
      "secondaryContainer" to scheme.secondaryContainer,
      "tertiary" to scheme.tertiary,
      "tertiaryContainer" to scheme.tertiaryContainer,
      "error" to scheme.error,
      "background" to scheme.background,
      "surface" to scheme.surface,
      "surfaceContainer" to scheme.surfaceContainer,
      "surfaceContainerHigh" to scheme.surfaceContainerHigh,
      "surfaceVariant" to scheme.surfaceVariant,
      "outline" to scheme.outline,
      "inverseSurface" to scheme.inverseSurface,
    )
  Column(modifier = Modifier.padding(16.dp)) {
    for ((name, color) in roles) {
      Row(modifier = Modifier.padding(vertical = 4.dp)) {
        Spacer(modifier = Modifier.size(48.dp, 32.dp).background(color))
        Text(text = name, modifier = Modifier.padding(start = 16.dp))
      }
    }
  }
}

@Composable
private fun TypeAndShapes() {
  val typography = MaterialTheme.typography
  val shapes = MaterialTheme.shapes
  Column(modifier = Modifier.padding(16.dp)) {
    Text("Display small", style = typography.displaySmall)
    Text("Headline medium", style = typography.headlineMedium)
    Text("Title large", style = typography.titleLarge)
    Text("Title small", style = typography.titleSmall)
    Text("Body large", style = typography.bodyLarge)
    Text("Body medium", style = typography.bodyMedium)
    Text("Label large", style = typography.labelLarge)
    Text("Label small", style = typography.labelSmall)
    Spacer(modifier = Modifier.height(16.dp))
    for (shape in
      listOf(shapes.extraSmall, shapes.small, shapes.medium, shapes.large, shapes.extraLarge)) {
      Spacer(
        modifier =
          Modifier.padding(vertical = 4.dp)
            .fillMaxWidth()
            .height(48.dp)
            .background(MaterialTheme.colorScheme.primaryContainer, shape)
      )
    }
  }
}
