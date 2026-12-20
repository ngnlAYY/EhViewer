package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsIgnoringVisibility
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.BottomAppBarDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FlexibleBottomAppBar
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import moe.tarsin.ehviewer.rust.ui.component.BackButton
import uniffi.ehviewer.ChoiceLabel
import uniffi.ehviewer.ReaderChoice
import uniffi.ehviewer.ReaderFlag
import uniffi.ehviewer.ReaderSettingsView
import uniffi.ehviewer.ReaderTexts
import uniffi.ehviewer.ReadingSnapshot

/** The test tag of the reader's top bar. */
const val READER_TOP_BAR_TAG = "reader-top-bar"

/** The test tag of the reader's bottom bar. */
const val READER_BOTTOM_BAR_TAG = "reader-bottom-bar"

/** The test tag of the reader's slider. */
const val READER_SLIDER_TAG = "reader-slider"

/** The test tag of the bottom bar's settings button. */
const val READER_SETTINGS_TAG = "reader-settings"

/** The test tag of the bottom bar's border cropping button. */
const val READER_CROP_TAG = "reader-crop"

/** The test tag of the top bar's back button. */
const val READER_BACK_TAG = "reader-back"

/** How long the bars slide in or out. */
private const val SLIDE_MILLIS = 200

/** The ticks the slider draws at most; more pages than that go without ticks. */
private const val MAX_TICKS = 60

/** The reading-mode values and their icons. */
private fun modeIcon(value: Int): ImageVector =
  when (value) {
    1 -> ReaderIcons.LeftToRight
    2 -> ReaderIcons.RightToLeft
    3 -> ReaderIcons.Vertical
    4 -> ReaderIcons.Webtoon
    5 -> ReaderIcons.ContinuousVertical
    else -> ReaderIcons.Default
  }

/** The orientation values and their icons. */
private fun orientationIcon(value: Int): ImageVector =
  when (value) {
    2,
    6 -> ReaderIcons.Portrait
    3 -> ReaderIcons.Landscape
    4 -> ReaderIcons.PortraitLocked
    5 -> ReaderIcons.LandscapeLocked
    else -> ReaderIcons.ScreenRotation
  }

/**
 * The reader's bars: the top bar with the title and back, and at the bottom the slider over the
 * [count] pages and the bar of the reading mode, the orientation, the border cropping and the
 * settings. They slide in from their edges and sit on a translucent container.
 */
@OptIn(
  ExperimentalMaterial3Api::class,
  ExperimentalMaterial3ExpressiveApi::class,
  ExperimentalLayoutApi::class,
)
@Composable
internal fun BoxScope.ReaderAppBars(
  session: ReaderSession,
  reading: ReadingSnapshot,
  count: Int,
  settings: ReaderSettingsView,
  texts: ReaderTexts,
  onBack: () -> Unit,
) {
  val container =
    BottomAppBarDefaults.containerColor.copy(alpha = if (isSystemInDarkTheme()) 0.9f else 0.95f)
  val sides = WindowInsets.systemBarsIgnoringVisibility.only(WindowInsetsSides.Horizontal)
  val spec = tween<androidx.compose.ui.unit.IntOffset>(SLIDE_MILLIS)
  AnimatedVisibility(
    visible = reading.bars,
    modifier =
      Modifier.windowInsetsPadding(sides).align(Alignment.TopStart).testTag(READER_TOP_BAR_TAG),
    enter = slideInVertically(initialOffsetY = { -it }, animationSpec = spec),
    exit = slideOutVertically(targetOffsetY = { -it }, animationSpec = spec),
  ) {
    TopAppBar(
      title = { Text(text = reading.title, maxLines = 2, overflow = TextOverflow.Ellipsis) },
      colors = TopAppBarDefaults.topAppBarColors(containerColor = container),
      navigationIcon = { Box(Modifier.testTag(READER_BACK_TAG)) { BackButton(onBack) } },
    )
  }
  AnimatedVisibility(
    visible = reading.bars,
    modifier =
      Modifier.windowInsetsPadding(sides)
        .align(Alignment.BottomStart)
        .testTag(READER_BOTTOM_BAR_TAG),
    enter = slideInVertically(initialOffsetY = { it }, animationSpec = spec),
    exit = slideOutVertically(targetOffsetY = { it }, animationSpec = spec),
  ) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
      if (reading.seekbar && count > 1) {
        PageSlider(session, reading, count, container)
      }
      BottomReaderBar(session, settings, texts, container)
    }
  }
}

/**
 * The pill of the current page, the slider and the count of the [total] pages; it runs backwards
 * when [ReadingSnapshot.reversed].
 */
@Composable
private fun PageSlider(
  session: ReaderSession,
  reading: ReadingSnapshot,
  total: Int,
  container: Color,
) {
  val direction = if (reading.reversed) LayoutDirection.Rtl else LayoutDirection.Ltr
  CompositionLocalProvider(LocalLayoutDirection provides direction) {
    Row(
      modifier =
        Modifier.padding(horizontal = 16.dp)
          .clip(CircleShape)
          .background(container)
          .padding(horizontal = 16.dp),
      verticalAlignment = Alignment.CenterVertically,
    ) {
      Text(text = "${reading.slider}")
      val steps = total - 2
      val interactions = remember { MutableInteractionSource() }
      if (steps < MAX_TICKS) {
        val dragged by interactions.collectIsDraggedAsState()
        val haptics = LocalHapticFeedback.current
        LaunchedEffect(reading.slider) {
          if (dragged) haptics.performHapticFeedback(HapticFeedbackType.SegmentFrequentTick)
        }
      }
      Slider(
        value = reading.slider.toFloat(),
        onValueChange = { session.sliderTo(it.roundToInt()) },
        modifier = Modifier.weight(1f).padding(horizontal = 8.dp).testTag(READER_SLIDER_TAG),
        valueRange = 1f..total.toFloat(),
        steps = if (steps < MAX_TICKS) steps else 0,
        interactionSource = interactions,
      )
      Text(text = "$total")
    }
  }
}

/** The bar of the viewer and orientation menus, the border cropping switch and the settings. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun BottomReaderBar(
  session: ReaderSession,
  settings: ReaderSettingsView,
  texts: ReaderTexts,
  container: Color,
) {
  FlexibleBottomAppBar(
    containerColor = container,
    contentPadding = PaddingValues(),
    horizontalArrangement = Arrangement.SpaceEvenly,
  ) {
    DropdownIconButton(
      label = texts.barViewer,
      icon = modeIcon(settings.readingMode),
      options = texts.options.readingMode,
      selected = settings.readingMode,
      onSelect = { session.setChoice(ReaderChoice.READING_MODE, it) },
    )
    DropdownIconButton(
      label = texts.barRotation,
      icon = orientationIcon(settings.orientation),
      options = texts.options.orientation,
      selected = settings.orientation,
      onSelect = { session.setChoice(ReaderChoice.ORIENTATION, it) },
    )
    BarButton(
      onClick = { session.setFlag(ReaderFlag.CROP_BORDERS, !settings.cropBorders) },
      icon = if (settings.cropBorders) ReaderIcons.Crop else ReaderIcons.CropOff,
      description = texts.barCropBorders,
      modifier = Modifier.testTag(READER_CROP_TAG),
    )
    BarButton(
      onClick = session::openSettings,
      icon = Icons.Outlined.Settings,
      description = texts.barSettings,
      modifier = Modifier.testTag(READER_SETTINGS_TAG),
    )
  }
}

@Composable
private fun DropdownIconButton(
  label: String,
  icon: ImageVector,
  options: List<ChoiceLabel>,
  selected: Int,
  onSelect: (Int) -> Unit,
) {
  var expanded by remember { mutableStateOf(false) }
  androidx.compose.foundation.layout.Box {
    BarButton(onClick = { expanded = true }, icon = icon, description = label)
    DropdownMenu(
      expanded = expanded,
      onDismissRequest = { expanded = false },
      modifier = Modifier.widthIn(min = 192.dp),
    ) {
      options.forEach { option ->
        DropdownMenuItem(
          text = { Text(option.label) },
          onClick = {
            expanded = false
            onSelect(option.value)
          },
          leadingIcon = {
            if (option.value == selected) Icon(Icons.Default.Check, contentDescription = null)
          },
        )
      }
    }
  }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun BarButton(
  onClick: () -> Unit,
  icon: ImageVector,
  description: String,
  modifier: Modifier = Modifier,
) {
  IconButton(
    onClick = onClick,
    modifier =
      modifier.size(
        IconButtonDefaults.mediumContainerSize(IconButtonDefaults.IconButtonWidthOption.Wide)
      ),
    shapes =
      IconButtonDefaults.shapes(
        IconButtonDefaults.mediumRoundShape,
        IconButtonDefaults.mediumPressedShape,
      ),
  ) {
    Icon(
      icon,
      contentDescription = description,
      modifier = Modifier.size(IconButtonDefaults.mediumIconSize),
    )
  }
}
