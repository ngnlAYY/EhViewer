package moe.tarsin.ehviewer.rust.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DrawerState
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.resources.Res
import moe.tarsin.ehviewer.rust.ui.resources.sadpanda_low_poly
import org.jetbrains.compose.resources.painterResource
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.DrawerSnapshot

/** The test tag of the drawer's entry for [destination]. */
fun drawerEntryTag(destination: DrawerDestination): String = "drawer-entry-" + destination.name

/** The test tag of the drawer's header image. */
const val DRAWER_HEADER_TAG = "drawer-header"

/** The drawer's sheet, at most [maxWidth] wide: the header image over the entries of [drawer]. */
@Composable
internal fun RootDrawerSheet(
  drawer: DrawerSnapshot,
  drawerState: DrawerState,
  maxWidth: Dp,
  onWidth: (Float) -> Unit,
  session: ShellSession,
) {
  ModalDrawerSheet(
    drawerState = drawerState,
    modifier = Modifier.widthIn(max = maxWidth).onSizeChanged { onWidth(it.width.toFloat()) },
    windowInsets = WindowInsets.systemBars.only(WindowInsetsSides.Start),
  ) {
    Column(
      Modifier.verticalScroll(rememberScrollState())
        .windowInsetsPadding(WindowInsets.systemBars.only(WindowInsetsSides.Bottom))
    ) {
      Image(
        painter = painterResource(Res.drawable.sadpanda_low_poly),
        contentDescription = null,
        modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp).testTag(DRAWER_HEADER_TAG),
        contentScale = ContentScale.FillWidth,
      )
      for (entry in drawer.entries) {
        NavigationDrawerItem(
          label = { Text(entry.label) },
          selected = entry.selected,
          onClick = { session.select(entry.destination) },
          modifier =
            Modifier.padding(horizontal = 12.dp).testTag(drawerEntryTag(entry.destination)),
          icon = { Icon(entry.destination.icon(), contentDescription = null) },
        )
      }
    }
  }
}

/** The icon of a drawer entry. */
internal fun DrawerDestination.icon(): ImageVector = icons.getValue(this)

private val icons: Map<DrawerDestination, ImageVector> =
  mapOf(
    DrawerDestination.HOME_PAGE to EhIcons.icon("home", "M10,20v-6h4v6h5v-8h3L12,3 2,12h3v8z"),
    DrawerDestination.SUBSCRIPTION to
      EhIcons.icon(
        "subscription",
        "M20,8H4V6h16V8zM18,2H6v2h12V2zM22,12v8c0,1.1 -0.9,2 -2,2H4c-1.1,0 -2,-0.9 -2,-2v-8c0,-1.1 0.9,-2 2,-2h16C21.1,10 22,10.9 22,12zM15,16l-5,-3v6L15,16z",
      ),
    DrawerDestination.WHATSHOT to
      EhIcons.icon(
        "whatshot",
        "M13.5,0.67s0.74,2.65 0.74,4.8c0,2.06 -1.35,3.73 -3.41,3.73 -2.07,0 -3.63,-1.67 -3.63,-3.73l0.03,-0.36C5.21,7.51 4,10.62 4,14c0,4.42 3.58,8 8,8s8,-3.58 8,-8C20,8.61 17.41,3.8 13.5,0.67zM11.71,19c-1.78,0 -3.22,-1.4 -3.22,-3.14 0,-1.62 1.05,-2.76 2.81,-3.12 1.77,-0.36 3.6,-1.21 4.62,-2.58 0.39,1.29 0.59,2.65 0.59,4.04 0,2.65 -2.15,4.8 -4.8,4.8z",
      ),
    DrawerDestination.TOPLIST to
      EhIcons.icon(
        "toplist",
        "M2,17h2v0.5H3v1h1v0.5H2v1h3v-4H2V17zM3,8h1V4H2v1h1V8zM2,11h1.8L2,13.1v0.9h3v-1H3.2L5,10.9V10H2V11zM7,5v2h14V5H7zM7,19h14v-2H7V19zM7,13h14v-2H7V13z",
      ),
    DrawerDestination.FAVOURITES to
      EhIcons.icon(
        "favourites",
        "M12,21.35l-1.45,-1.32C5.4,15.36 2,12.28 2,8.5 2,5.42 4.42,3 7.5,3c1.74,0 3.41,0.81 4.5,2.09C13.09,3.81 14.76,3 16.5,3 19.58,3 22,5.42 22,8.5c0,3.78 -3.4,6.86 -8.55,11.54L12,21.35z",
      ),
    DrawerDestination.HISTORY to
      EhIcons.icon(
        "history",
        "M13,3c-4.97,0 -9,4.03 -9,9L1,12l3.89,3.89 0.07,0.14L9,12L6,12c0,-3.87 3.13,-7 7,-7s7,3.13 7,7 -3.13,7 -7,7c-1.93,0 -3.68,-0.79 -4.94,-2.06l-1.42,1.42C8.27,19.99 10.51,21 13,21c4.97,0 9,-4.03 9,-9s-4.03,-9 -9,-9zM12,8v5l4.28,2.54 0.72,-1.21 -3.5,-2.08L13.5,8L12,8z",
      ),
    DrawerDestination.DOWNLOADS to EhIcons.Download,
    DrawerDestination.SETTINGS to
      EhIcons.icon(
        "settings",
        "M19.14,12.94c0.04,-0.3 0.06,-0.61 0.06,-0.94c0,-0.32 -0.02,-0.64 -0.07,-0.94l2.03,-1.58c0.18,-0.14 0.23,-0.41 0.12,-0.61l-1.92,-3.32c-0.12,-0.22 -0.37,-0.29 -0.59,-0.22l-2.39,0.96c-0.5,-0.38 -1.03,-0.7 -1.62,-0.94L14.4,2.81c-0.04,-0.24 -0.24,-0.41 -0.48,-0.41h-3.84c-0.24,0 -0.43,0.17 -0.47,0.41L9.25,5.35C8.66,5.59 8.12,5.92 7.63,6.29L5.24,5.33c-0.22,-0.08 -0.47,0 -0.59,0.22L2.74,8.87C2.62,9.08 2.66,9.34 2.86,9.48l2.03,1.58C4.84,11.36 4.8,11.69 4.8,12s0.02,0.64 0.07,0.94l-2.03,1.58c-0.18,0.14 -0.23,0.41 -0.12,0.61l1.92,3.32c0.12,0.22 0.37,0.29 0.59,0.22l2.39,-0.96c0.5,0.38 1.03,0.7 1.62,0.94l0.36,2.54c0.05,0.24 0.24,0.41 0.48,0.41h3.84c0.24,0 0.44,-0.17 0.47,-0.41l0.36,-2.54c0.59,-0.24 1.13,-0.56 1.62,-0.94l2.39,0.96c0.22,0.08 0.47,0 0.59,-0.22l1.92,-3.32c0.12,-0.22 0.07,-0.47 -0.12,-0.61L19.14,12.94zM12,15.6c-1.98,0 -3.6,-1.62 -3.6,-3.6s1.62,-3.6 3.6,-3.6s3.6,1.62 3.6,3.6S13.98,15.6 12,15.6z",
      ),
  )

/** The drawer's horizontal offset in pixels (0 open, negative while closed), null before layout. */
internal fun DrawerState.offset(): Float? =
  try {
    currentOffset.takeUnless { it.isNaN() }
  } catch (_: IllegalStateException) {
    null
  }
