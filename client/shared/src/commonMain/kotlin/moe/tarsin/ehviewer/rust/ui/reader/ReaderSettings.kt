package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.Crossfade
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import uniffi.ehviewer.ChoiceLabel
import uniffi.ehviewer.ReaderChoice
import uniffi.ehviewer.ReaderFlag
import uniffi.ehviewer.ReaderInterface
import uniffi.ehviewer.ReaderSettingsView
import uniffi.ehviewer.ReaderTexts

/** The test tag of the setting row named [name]. */
fun settingTag(name: String): String = "reader-setting-$name"

/**
 * The menu of [options] with the one of the value [selected] checked; picking one closes it and
 * calls [onSelect] with its value.
 */
@Composable
internal fun ChoiceMenu(
  expanded: Boolean,
  options: List<ChoiceLabel>,
  selected: Int,
  onDismiss: () -> Unit,
  onSelect: (Int) -> Unit,
  modifier: Modifier = Modifier,
  itemModifier: Modifier = Modifier,
) {
  DropdownMenu(expanded = expanded, onDismissRequest = onDismiss, modifier = modifier) {
    options.forEach { option ->
      DropdownMenuItem(
        text = { Text(option.label) },
        onClick = {
          onDismiss()
          onSelect(option.value)
        },
        modifier = itemModifier,
        leadingIcon = {
          if (option.value == selected) Icon(Icons.Default.Check, contentDescription = null)
        },
      )
    }
  }
}

/**
 * The row of the setting [name]: [title] on the left half and on the right half the choice of
 * [options].
 */
@Composable
private fun SpinnerChoice(
  title: String,
  options: List<ChoiceLabel>,
  value: Int,
  name: String,
  onSelect: (Int) -> Unit,
) {
  var expanded by remember { mutableStateOf(false) }
  Row(
    modifier =
      Modifier.fillMaxWidth()
        .height(48.dp)
        .clickable { expanded = true }
        .padding(horizontal = 16.dp)
        .testTag(settingTag(name)),
    verticalAlignment = Alignment.CenterVertically,
  ) {
    Text(
      text = title,
      modifier = Modifier.weight(0.5f),
      color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    Row(modifier = Modifier.weight(0.5f)) {
      Text(
        text = options.firstOrNull { it.value == value }?.label.orEmpty(),
        modifier = Modifier.weight(1f),
      )
      Icon(
        Icons.Default.KeyboardArrowDown,
        contentDescription = null,
        modifier = Modifier.size(24.dp),
      )
      ChoiceMenu(
        expanded = expanded,
        options = options,
        selected = value,
        onDismiss = { expanded = false },
        onSelect = onSelect,
        itemModifier = Modifier.width(192.dp),
      )
    }
  }
}

/** The row of the setting [name] with a label and a switch. */
@Composable
private fun SwitchChoice(
  title: String,
  checked: Boolean,
  name: String,
  onChange: (Boolean) -> Unit,
) {
  Row(
    modifier =
      Modifier.fillMaxWidth()
        .height(48.dp)
        .clickable { onChange(!checked) }
        .padding(horizontal = 16.dp)
        .testTag(settingTag(name)),
    verticalAlignment = Alignment.CenterVertically,
  ) {
    Text(
      text = title,
      modifier = Modifier.weight(1f),
      color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    Switch(checked = checked, onCheckedChange = onChange)
  }
}

/** A slider with a [start] and an [end] slot, over the whole numbers of [range]. */
@Composable
private fun SliderChoice(
  start: @Composable () -> Unit,
  end: @Composable () -> Unit,
  range: IntRange,
  value: Int,
  tag: String,
  onChangeFinished: (() -> Unit)? = null,
  onChange: (Int) -> Unit,
) {
  Row(
    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
    verticalAlignment = Alignment.CenterVertically,
  ) {
    start()
    Slider(
      value = value.toFloat(),
      onValueChange = { onChange(it.roundToInt()) },
      modifier = Modifier.weight(1f).padding(8.dp).testTag(tag),
      valueRange = range.first.toFloat()..range.last.toFloat(),
      onValueChangeFinished = onChangeFinished,
    )
    end()
  }
}

/** The scrolling column of one page of the settings sheet. */
@Composable
private fun sheetModifier(): Modifier =
  Modifier.verticalScroll(rememberScrollState()).navigationBarsPadding()

/**
 * The first page of the settings sheet: the reading mode, the orientation and the viewer's options.
 */
@Composable
internal fun ReaderModeSettings(
  reader: ReaderInterface,
  settings: ReaderSettingsView,
  texts: ReaderTexts,
  webtoon: Boolean,
) {
  val options = texts.options
  Column(sheetModifier()) {
    SpinnerChoice(
      texts.settingReadingMode,
      options.readingMode,
      settings.readingMode,
      "reading-mode",
    ) {
      reader.setChoice(ReaderChoice.READING_MODE, it)
    }
    SpinnerChoice(
      texts.settingOrientation,
      options.orientation,
      settings.orientation,
      "orientation",
    ) {
      reader.setChoice(ReaderChoice.ORIENTATION, it)
    }
    Spacer(Modifier.size(16.dp))
    Crossfade(targetState = webtoon, label = "Setting") { isWebtoon ->
      if (isWebtoon) WebtoonSettings(reader, settings, texts)
      else PagerSettings(reader, settings, texts)
    }
  }
}

@Composable
private fun PagerSettings(
  reader: ReaderInterface,
  settings: ReaderSettingsView,
  texts: ReaderTexts,
) {
  val options = texts.options
  Column {
    Heading(texts.pagerViewer)
    SpinnerChoice(texts.settingNavigation, options.pagerNav, settings.pagerNav, "pager-nav") {
      reader.setChoice(ReaderChoice.PAGER_NAV, it)
    }
    AnimatedVisibility(visible = settings.pagerNav != NAVIGATION_DISABLED) {
      Column {
        SpinnerChoice(
          texts.settingTappingInverted,
          options.tappingInverted,
          settings.pagerNavInverted,
          "pager-nav-inverted",
        ) {
          reader.setChoice(ReaderChoice.PAGER_NAV_INVERTED, it)
        }
        SwitchChoice(texts.settingNavigatePan, settings.navigateToPan, "navigate-pan") {
          reader.setFlag(ReaderFlag.NAVIGATE_TO_PAN, it)
        }
      }
    }
    SpinnerChoice(
      texts.settingScaleType,
      options.scaleType,
      settings.imageScaleType,
      "scale-type",
    ) {
      reader.setChoice(ReaderChoice.IMAGE_SCALE_TYPE, it)
    }
    AnimatedVisibility(visible = settings.imageScaleType == SCALE_FIT) {
      SwitchChoice(texts.settingLandscapeZoom, settings.landscapeZoom, "landscape-zoom") {
        reader.setFlag(ReaderFlag.LANDSCAPE_ZOOM, it)
      }
    }
    SpinnerChoice(texts.settingZoomStart, options.zoomStart, settings.zoomStart, "zoom-start") {
      reader.setChoice(ReaderChoice.ZOOM_START, it)
    }
    SwitchChoice(texts.settingCropBorders, settings.cropBorders, "crop-borders") {
      reader.setFlag(ReaderFlag.CROP_BORDERS, it)
    }
  }
}

@Composable
private fun WebtoonSettings(
  reader: ReaderInterface,
  settings: ReaderSettingsView,
  texts: ReaderTexts,
) {
  val options = texts.options
  Column {
    Heading(texts.webtoonViewer)
    SpinnerChoice(texts.settingNavigation, options.webtoonNav, settings.webtoonNav, "webtoon-nav") {
      reader.setChoice(ReaderChoice.WEBTOON_NAV, it)
    }
    AnimatedVisibility(visible = settings.webtoonNav != NAVIGATION_DISABLED) {
      SpinnerChoice(
        texts.settingTappingInverted,
        options.tappingInverted,
        settings.webtoonNavInverted,
        "webtoon-nav-inverted",
      ) {
        reader.setChoice(ReaderChoice.WEBTOON_NAV_INVERTED, it)
      }
    }
    SpinnerChoice(
      texts.settingSidePadding,
      options.sidePadding,
      settings.webtoonSidePadding,
      "side-padding",
    ) {
      reader.setChoice(ReaderChoice.WEBTOON_SIDE_PADDING, it)
    }
    SwitchChoice(texts.settingCropBorders, settings.cropBorders, "crop-borders") {
      reader.setFlag(ReaderFlag.CROP_BORDERS, it)
    }
  }
}

/** The navigation layout that turns the tap zones off. */
private const val NAVIGATION_DISABLED = 5

/** The scale type that fits the page to the screen. */
private const val SCALE_FIT = 1

@Composable
private fun Heading(text: String) {
  Text(
    text = text,
    modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
    color = MaterialTheme.colorScheme.onSurfaceVariant,
  )
}

/** The second page of the settings sheet: the general options. */
@Composable
internal fun ReaderGeneralSettings(
  reader: ReaderInterface,
  settings: ReaderSettingsView,
  texts: ReaderTexts,
) {
  val cutout = WindowInsets.displayCutout
  val density = LocalDensity.current
  val direction = LocalLayoutDirection.current
  val hasCutout =
    cutout.getTop(density) +
      cutout.getBottom(density) +
      cutout.getLeft(density, direction) +
      cutout.getRight(density, direction) > 0
  Column(sheetModifier()) {
    SpinnerChoice(
      texts.settingReaderTheme,
      texts.options.readerTheme,
      settings.readerTheme,
      "reader-theme",
    ) {
      reader.setChoice(ReaderChoice.READER_THEME, it)
    }
    SwitchChoice(texts.settingPageNumber, settings.showPageNumber, "page-number") {
      reader.setFlag(ReaderFlag.SHOW_PAGE_NUMBER, it)
    }
    SwitchChoice(texts.settingSeekbar, settings.showSeekbar, "seekbar") {
      reader.setFlag(ReaderFlag.SHOW_SEEKBAR, it)
    }
    SwitchChoice(texts.settingDoubleTap, settings.doubleTapToZoom, "double-tap") {
      reader.setFlag(ReaderFlag.DOUBLE_TAP_TO_ZOOM, it)
    }
    SwitchChoice(texts.settingFullscreen, settings.fullscreen, "fullscreen") {
      reader.setFlag(ReaderFlag.FULLSCREEN, it)
    }
    if (hasCutout) {
      AnimatedVisibility(visible = settings.fullscreen) {
        SwitchChoice(texts.settingCutout, settings.cutoutShort, "cutout") {
          reader.setFlag(ReaderFlag.CUTOUT_SHORT, it)
        }
      }
    }
    SwitchChoice(texts.settingKeepScreenOn, settings.keepScreenOn, "keep-screen-on") {
      reader.setFlag(ReaderFlag.KEEP_SCREEN_ON, it)
    }
    SwitchChoice(texts.settingLongTap, settings.longTapAction, "long-tap") {
      reader.setFlag(ReaderFlag.LONG_TAP_ACTION, it)
    }
    SwitchChoice(texts.settingPageTransitions, settings.pageTransitions, "page-transitions") {
      reader.setFlag(ReaderFlag.PAGE_TRANSITIONS, it)
    }
    SwitchChoice(texts.settingVolumeKeys, settings.volumeKeys, "volume-keys") {
      reader.setFlag(ReaderFlag.VOLUME_KEYS, it)
    }
    AnimatedVisibility(visible = settings.volumeKeys) {
      SwitchChoice(
        texts.settingVolumeKeysInverted,
        settings.volumeKeysInverted,
        "volume-keys-inverted",
      ) {
        reader.setFlag(ReaderFlag.VOLUME_KEYS_INVERTED, it)
      }
    }
  }
}

/** The third page of the settings sheet: the brightness, the color filter and the page colors. */
@Composable
internal fun ReaderColorSettings(
  reader: ReaderInterface,
  settings: ReaderSettingsView,
  texts: ReaderTexts,
) {
  Column(sheetModifier()) {
    SwitchChoice(texts.settingCustomBrightness, settings.customBrightness, "custom-brightness") {
      reader.setFlag(ReaderFlag.CUSTOM_BRIGHTNESS, it)
    }
    AnimatedVisibility(visible = settings.customBrightness) {
      SliderChoice(
        start = { Icon(ReaderIcons.Brightness5, contentDescription = null) },
        end = { Text("${settings.brightnessValue}") },
        range = -75..100,
        value = settings.brightnessValue,
        tag = settingTag("brightness"),
      ) {
        reader.setChoice(ReaderChoice.BRIGHTNESS_VALUE, it)
      }
    }
    SwitchChoice(texts.settingColorFilter, settings.colorFilter, "color-filter") {
      reader.setFlag(ReaderFlag.COLOR_FILTER, it)
    }
    AnimatedVisibility(visible = settings.colorFilter) {
      ColorSliders(reader, settings.colorFilterValue)
    }
    SpinnerChoice(
      texts.settingColorFilterMode,
      texts.options.colorFilterMode,
      settings.colorFilterMode,
      "color-filter-mode",
    ) {
      reader.setChoice(ReaderChoice.COLOR_FILTER_MODE, it)
    }
    SwitchChoice(texts.settingGrayScale, settings.grayScale, "gray-scale") {
      reader.setFlag(ReaderFlag.GRAY_SCALE, it)
    }
    SwitchChoice(texts.settingInvertedColors, settings.invertedColors, "inverted-colors") {
      reader.setFlag(ReaderFlag.INVERTED_COLORS, it)
    }
  }
}

/**
 * The four sliders of the overlay's color, each 0 to 255; drags update locally and flush on
 * release.
 */
@Composable
private fun ColorSliders(reader: ReaderInterface, argb: UInt) {
  val color = argb.toInt()
  var alpha by remember(argb) { mutableIntStateOf((color ushr 24) and 0xFF) }
  var red by remember(argb) { mutableIntStateOf((color shr 16) and 0xFF) }
  var green by remember(argb) { mutableIntStateOf((color shr 8) and 0xFF) }
  var blue by remember(argb) { mutableIntStateOf(color and 0xFF) }
  fun store() =
    reader.setChoice(
      ReaderChoice.COLOR_FILTER_VALUE,
      (alpha shl 24) or (red shl 16) or (green shl 8) or blue,
    )
  Column {
    ColorSlider("R", red, settingTag("red"), onChange = { red = it }, onFinished = ::store)
    ColorSlider("G", green, settingTag("green"), onChange = { green = it }, onFinished = ::store)
    ColorSlider("B", blue, settingTag("blue"), onChange = { blue = it }, onFinished = ::store)
    ColorSlider("A", alpha, settingTag("alpha"), onChange = { alpha = it }, onFinished = ::store)
  }
}

@Composable
private fun ColorSlider(
  name: String,
  value: Int,
  tag: String,
  onChange: (Int) -> Unit,
  onFinished: () -> Unit,
) {
  SliderChoice(
    start = { Text(name) },
    end = { Text("$value") },
    range = 0..255,
    value = value,
    tag = tag,
    onChange = onChange,
    onChangeFinished = onFinished,
  )
}
