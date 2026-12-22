package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.material.icons.materialIcon
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.dp

/**
 * The icons the components use that Material's core icon set lacks; the extended set is not used
 * because it adds thousands of classes to the application.
 */
object EhIcons {
  val StarOutline: ImageVector by lazy {
    icon(
      "StarOutline",
      "M22,9.24l-7.19,-0.62L12,2L9.19,8.63L2,9.24l5.46,4.73L5.82,21L12,17.27L18.18,21l-1.63,-7.03L22,9.24z" +
        "M12,15.4l-3.76,2.27l1,-4.28l-3.32,-2.88l4.38,-0.38L12,6.1l1.71,4.04l4.38,0.38l-3.32,2.88l1,4.28L12,15.4z",
    )
  }

  val StarHalf: ImageVector by lazy {
    icon(
      "StarHalf",
      "M22,9.24l-7.19,-0.62L12,2L9.19,8.63L2,9.24l5.46,4.73L5.82,21L12,17.27L18.18,21l-1.63,-7.03L22,9.24z" +
        "M12,15.4V6.1l1.71,4.04l4.38,0.38l-3.32,2.88l1,4.28L12,15.4z",
      autoMirror = true,
    )
  }

  val Download: ImageVector by lazy {
    icon("Download", "M19,9h-4V3H9v6H5l7,7 7,-7zM5,18v2h14v-2H5z")
  }

  val Security: ImageVector by lazy {
    icon(
      "Security",
      "M12,1L3,5v6c0,5.55 3.84,10.74 9,12 5.16,-1.26 9,-6.45 9,-12L21,5l-9,-4z" +
        "m0,10.99h7c-0.53,4.12 -3.28,7.79 -7,8.94L12,12L5,12L5,6.3l7,-3.11v8.8z",
    )
  }

  val Adb: ImageVector by lazy {
    icon(
      "Adb",
      "M5,16c0,3.87 3.13,7 7,7s7,-3.13 7,-7v-4L5,12v4z" +
        "M16.12,4.37l2.1,-2.1 -0.82,-0.83 -2.3,2.31C14.16,3.28 13.12,3 12,3s-2.16,0.28 -3.09,0.75L6.6,1.44l-0.82,0.83 2.1,2.1C6.14,5.64 5,7.68 5,10v1h14v-1c0,-2.32 -1.14,-4.36 -2.88,-5.63z" +
        "M9,9c-0.55,0 -1,-0.45 -1,-1s0.45,-1 1,-1 1,0.45 1,1 -0.45,1 -1,1z" +
        "M15,9c-0.55,0 -1,-0.45 -1,-1s0.45,-1 1,-1 1,0.45 1,1 -0.45,1 -1,1z",
    )
  }

  val ContentCopy: ImageVector by lazy {
    icon(
      "ContentCopy",
      "M16,1L4,1c-1.1,0 -2,0.9 -2,2v14h2L4,3h12L16,1z" +
        "m3,4L8,5c-1.1,0 -2,0.9 -2,2v14c0,1.1 0.9,2 2,2h11c1.1,0 2,-0.9 2,-2L21,7c0,-1.1 -0.9,-2 -2,-2z" +
        "m0,16L8,21L8,7h11v14z",
    )
  }

  val FilterAlt: ImageVector by lazy {
    icon(
      "FilterAlt",
      "M4.25,5.61C6.27,8.2 10,13 10,13v6c0,0.55 0.45,1 1,1h2c0.55,0 1,-0.45 1,-1v-6c0,0 3.72,-4.8 5.74,-7.39C20.25,4.95 19.78,4 18.95,4H5.04C4.21,4 3.74,4.95 4.25,5.61z",
    )
  }

  /** The sad panda of the EH settings. */
  val SadPanda: ImageVector by lazy {
    icon(
      "SadPanda",
      "M21.1,7.8C22.2,7.4 23,6.3 23,5C23,3.3 21.7,2 20,2C18.9,2 17.9,2.6 17.4,3.6L21.1,7.8" +
        "M6.6,3.6C6.1,2.6 5.1,2 4,2C2.3,2 1,3.3 1,5C1,6.3 1.8,7.4 2.9,7.8L6.6,3.6" +
        "M10.1,13L8,15.1C7.4,15.7 6.5,15.7 5.9,15.1L5.9,15.1C5.3,14.5 5.3,13.6 5.9,13L8,10.9C8.6,10.3 9.5,10.3 10.1,10.9L10.1,10.9C10.7,11.5 10.7,12.4 10.1,13" +
        "M16,15.1L13.9,13C13.3,12.4 13.3,11.5 13.9,10.9L13.9,10.9C14.5,10.3 15.4,10.3 16,10.9L18.1,13C18.7,13.6 18.7,14.5 18.1,15.1L18.1,15.1C17.5,15.7 16.6,15.7 16,15.1" +
        "M12,17C12.8,17 13.5,17.4 13.5,18S12.8,19 12,19S10.5,18.6 10.5,18S11.2,17 12,17z",
    )
  }

  val Help: ImageVector by lazy {
    icon(
      "Help",
      "M12,2C6.48,2 2,6.48 2,12s4.48,10 10,10 10,-4.48 10,-10S17.52,2 12,2z" +
        "M13,19h-2v-2h2v2z" +
        "M15.07,11.25l-0.9,0.92C13.45,12.9 13,13.5 13,15h-2v-0.5c0,-1.1 0.45,-2.1 1.17,-2.83l1.24,-1.26c0.37,-0.36 0.59,-0.86 0.59,-1.41 0,-1.1 -0.9,-2 -2,-2s-2,0.9 -2,2L8,9c0,-2.21 1.79,-4 4,-4s4,1.79 4,4c0,0.88 -0.36,1.68 -0.93,2.25z",
      autoMirror = true,
    )
  }

  val History: ImageVector by lazy {
    icon(
      "History",
      "M13,3c-4.97,0 -9,4.03 -9,9H1l3.89,3.89 0.07,0.14L9,12H6c0,-3.87 3.13,-7 7,-7s7,3.13 7,7 -3.13,7 -7,7" +
        "c-1.93,0 -3.68,-0.79 -4.94,-2.06l-1.42,1.42C8.27,19.99 10.51,21 13,21c4.97,0 9,-4.03 9,-9s-4.03,-9 -9,-9z" +
        "M12,8v5l4.28,2.54 0.72,-1.21 -3.5,-2.08V8H12z",
    )
  }

  /** The empty history's book with a clock, drawn in a 24 by 24 box. */
  val HistoryBook: ImageVector by lazy {
    icon(
      "HistoryBook",
      "M5.5,2H22V0H5C3.3,0 2,1.3 2,3V21C2,22.7 3.3,24 5,24H22V4H5.5C4.1,4 4.1,2 5.5,2Z" +
        "M20,6V22H6V6H20" +
        "M12.5,11.8V14.4L14.9,15.8L15.3,15.2L13.3,14V11.9" +
        "M13.3,9.3C11.5,9.3 10,10.3 9.2,11.7L8,10.5V13.8H11.3L9.9,12.4C10.5,11.1 11.8,10.3 13.3,10.3" +
        "C15.4,10.3 17.1,12 17.1,14.1S15.4,17.9 13.3,17.9C11.7,17.9 10.3,16.9 9.8,15.4H8.7" +
        "C9.3,17.4 11.1,18.9 13.3,18.9C15.9,18.9 18.1,16.8 18.1,14.1C18,11.4 15.9,9.3 13.3,9.3Z",
    )
  }

  val ClearAll: ImageVector by lazy {
    icon("ClearAll", "M5,13h14v-2H5v2zM3,17h14v-2H3v2zM7,7v2h14V7H7z")
  }

  val SentimentDissatisfied: ImageVector by lazy {
    icon(
      "SentimentDissatisfied",
      "M15.5,9.5m-1.5,0a1.5,1.5 0,1 1,3 0a1.5,1.5 0,1 1,-3 0",
      "M8.5,9.5m-1.5,0a1.5,1.5 0,1 1,3 0a1.5,1.5 0,1 1,-3 0",
      "M11.99,2C6.47,2 2,6.48 2,12s4.47,10 9.99,10C17.52,22 22,17.52 22,12S17.52,2 11.99,2z" +
        "M12,20c-4.42,0 -8,-3.58 -8,-8s3.58,-8 8,-8 8,3.58 8,8 -3.58,8 -8,8z" +
        "M12,16.5c0.73,0 1.39,0.19 1.97,0.53c0.12,-0.14 0.86,-0.98 1.01,-1.14c-0.85,-0.56 -1.87,-0.89 -2.98,-0.89" +
        "c-1.11,0 -2.13,0.33 -2.99,0.88c0.97,1.09 0.01,0.02 1.01,1.14c0.59,-0.33 1.25,-0.52 1.98,-0.52z",
    )
  }

  val Visibility: ImageVector by lazy {
    icon(
      "Visibility",
      "M12,4.5C7,4.5 2.73,7.61 1,12c1.73,4.39 6,7.5 11,7.5s9.27,-3.11 11,-7.5c-1.73,-4.39 -6,-7.5 -11,-7.5z" +
        "M12,17c-2.76,0 -5,-2.24 -5,-5s2.24,-5 5,-5 5,2.24 5,5 -2.24,5 -5,5z" +
        "M12,9c-1.66,0 -3,1.34 -3,3s1.34,3 3,3 3,-1.34 3,-3 -1.34,-3 -3,-3z",
    )
  }

  val VisibilityOff: ImageVector by lazy {
    icon(
      "VisibilityOff",
      "M12,7c2.76,0 5,2.24 5,5 0,0.65 -0.13,1.26 -0.36,1.83l2.92,2.92c1.51,-1.26 2.7,-2.89 3.43,-4.75" +
        " -1.73,-4.39 -6,-7.5 -11,-7.5 -1.4,0 -2.74,0.25 -3.98,0.7l2.16,2.16C10.74,7.13 11.35,7 12,7z" +
        "M2,4.27l2.28,2.28 0.46,0.46C3.08,8.3 1.78,10.02 1,12c1.73,4.39 6,7.5 11,7.5 1.55,0 3.03,-0.3 4.38,-0.84" +
        "l0.42,0.42L19.73,22 21,20.73 3.27,3 2,4.27z" +
        "M7.53,9.8l1.55,1.55c-0.05,0.21 -0.08,0.43 -0.08,0.65 0,1.66 1.34,3 3,3 0.22,0 0.44,-0.03 0.65,-0.08" +
        "l1.55,1.55c-0.67,0.33 -1.41,0.53 -2.2,0.53 -2.76,0 -5,-2.24 -5,-5 0,-0.79 0.2,-1.53 0.53,-2.2z" +
        "M11.84,9.02l3.15,3.15 0.02,-0.16c0,-1.66 -1.34,-3 -3,-3l-0.17,0.01z",
    )
  }

  /** The icon of a thumbnail that did not load. */
  val FileImage: ImageVector by lazy {
    icon(
      "FileImage",
      "M13,9H18.5L13,3.5V9M6,2H14L20,8V20A2,2 0 0,1 18,22H6C4.89,22 4,21.1 4,20V4C4,2.89 4.89,2 6,2" +
        "M6,20H15L18,20V12L14,16L12,14L6,20M8,9A2,2 0 0,0 6,11A2,2 0 0,0 8,13A2,2 0 0,0 10,11A2,2 0 0,0 8,9Z",
    )
  }

  /** The icon of the button that goes to a page or a date. */
  val GoTo: ImageVector by lazy {
    icon(
      "GoTo",
      "M13,13L17,17L21,13H18V10C18,6.1 14.9,3 11,3S4,6.1 4,10V17H6V10C6,7.2 8.2,5 11,5S16,7.2 16,10V13H13M16,19H18V21H16V19Z",
    )
  }

  /** The icon of the button that loads from a random place. */
  val Shuffle: ImageVector by lazy {
    icon(
      "Shuffle",
      "M10.59,9.17L5.41,4L4,5.41l5.17,5.17l1.42,-1.41zM14.5,4l2.04,2.04L4,18.59L5.41,20L17.96,7.46L20,9.5L20,4h-5.5zM14.83,13.41l-1.41,1.41l3.13,3.13L14.5,20L20,20v-5.5l-2.04,2.04l-3.13,-3.13z",
    )
  }

  /** The icon of the button that goes to the last page. */
  val LastPage: ImageVector by lazy {
    icon(
      "LastPage",
      "M5.59,7.41L10.18,12l-4.59,4.59L7,18l6,-6l-6,-6zM16,6h2v12h-2z",
      autoMirror = true,
    )
  }

  /** The icon of the action that reads a gallery. */
  val MenuBook: ImageVector by lazy {
    icon(
      "MenuBook",
      "M21,5c-1.11,-0.35,-2.33,-0.5,-3.5,-0.5c-1.95,0,-4.05,0.4,-5.5,1.5c-1.45,-1.1,-3.55,-1.5,-5.5,-1.5S2.45,4.9,1,6v14.65c0,0.25,0.25,0.5,0.5,0.5c0.1,0,0.15,-0.05,0.25,-0.05C3.1,20.45,5.05,20,6.5,20c1.95,0,4.05,0.4,5.5,1.5c1.35,-0.85,3.8,-1.5,5.5,-1.5c1.65,0,3.35,0.3,4.75,1.05c0.1,0.05,0.15,0.05,0.25,0.05c0.25,0,0.5,-0.25,0.5,-0.5V6C22.4,5.55,21.75,5.25,21,5zM21,18.5c-1.1,-0.35,-2.3,-0.5,-3.5,-0.5c-1.7,0,-4.15,0.65,-5.5,1.5V8c1.35,-0.85,3.8,-1.5,5.5,-1.5c1.2,0,2.4,0.15,3.5,0.5V18.5z",
      "M17.5,10.5c0.88,0,1.73,0.09,2.5,0.26V9.24C19.21,9.09,18.36,9,17.5,9c-1.7,0,-3.24,0.29,-4.5,0.83v1.66C14.13,10.85,15.7,10.5,17.5,10.5z",
      "M13,12.49v1.66c1.13,-0.64,2.7,-0.99,4.5,-0.99c0.88,0,1.73,0.09,2.5,0.26V11.9c-0.79,-0.15,-1.64,-0.24,-2.5,-0.24C15.8,11.66,14.26,11.96,13,12.49z",
      "M17.5,14.33c-1.7,0,-3.24,0.29,-4.5,0.83v1.66c1.13,-0.64,2.7,-0.99,4.5,-0.99c0.88,0,1.73,0.09,2.5,0.26v-1.52C19.21,14.41,18.36,14.33,17.5,14.33z",
      autoMirror = true,
    )
  }

  /** The icon of the action that removes a favorite. */
  val HeartBroken: ImageVector by lazy {
    icon(
      "HeartBroken",
      "M16.5,3c-0.96,0,-1.9,0.25,-2.73,0.69L12,9h3l-3,10l1,-9h-3l1.54,-5.39C10.47,3.61,9.01,3,7.5,3C4.42,3,2,5.42,2,8.5c0,4.13,4.16,7.18,10,12.5c5.47,-4.94,10,-8.26,10,-12.5C22,5.42,19.58,3,16.5,3z",
    )
  }

  /** The icon of the action that moves a download. */
  val DriveFileMove: ImageVector by lazy {
    icon(
      "DriveFileMove",
      "M20,6h-8l-2,-2L4,4c-1.1,0,-2,0.9,-2,2v12c0,1.1,0.9,2,2,2h16c1.1,0,2,-0.9,2,-2L22,8c0,-1.1,-0.9,-2,-2,-2zM14,18v-3h-4v-4h4L14,8l5,5l-5,5z",
      autoMirror = true,
    )
  }

  /** The icon of the button that opens a side sheet of the list. */
  val Bookmarks: ImageVector by lazy {
    icon(
      "Bookmarks",
      "M15,7v12.97l-4.21,-1.81l-0.79,-0.34l-0.79,0.34L5,19.97L5,7h10m4,-6L8.99,1C7.89,1,7,1.9,7,3h10c1.1,0,2,0.9,2,2v13l2,1L21,3c0,-1.1,-0.9,-2,-2,-2zM15,5L5,5c-1.1,0,-2,0.9,-2,2v16l7,-3l7,3L17,7c0,-1.1,-0.9,-2,-2,-2z",
    )
  }

  val ImageSearch: ImageVector by lazy {
    icon(
      "ImageSearch",
      "M18,13v7H4V6h5.02c0.05,-0.71 0.22,-1.38 0.48,-2H4c-1.1,0 -2,0.9 -2,2v14c0,1.1 0.9,2 2,2h14c1.1,0 2,-0.9 2,-2v-5l-2,-2z" +
        "M16.5,18h-11l2.75,-3.53 1.96,2.36 2.75,-3.54z" +
        "M19.3,8.89c0.44,-0.7 0.7,-1.51 0.7,-2.39C20,4.01 17.99,2 15.5,2S11,4.01 11,6.5s2.01,4.5 4.49,4.5c0.88,0 1.7,-0.26 2.39,-0.7L21,13.42 22.42,12 19.3,8.89z" +
        "M15.5,9C14.12,9 13,7.88 13,6.5S14.12,4 15.5,4 18,5.12 18,6.5 16.88,9 15.5,9z",
    )
  }

  val NoAccounts: ImageVector by lazy {
    icon(
      "NoAccounts",
      "M15.18,10.94c0.2,-0.44 0.32,-0.92 0.32,-1.44C15.5,7.57 13.93,6 12,6c-0.52,0 -1,0.12 -1.44,0.32L15.18,10.94z",
      "M12,2C6.48,2 2,6.48 2,12s4.48,10 10,10s10,-4.48 10,-10S17.52,2 12,2z" +
        "M12,15c-2.32,0 -4.45,0.8 -6.14,2.12C4.7,15.73 4,13.95 4,12c0,-1.85 0.63,-3.55 1.69,-4.9l2.86,2.86c0.21,1.56 1.43,2.79 2.99,2.99l2.2,2.2C13.17,15.05 12.59,15 12,15z" +
        "M18.31,16.9L7.1,5.69C8.45,4.63 10.15,4 12,4c4.42,0 8,3.58 8,8C20,13.85 19.37,15.54 18.31,16.9z",
    )
  }

  val RestartAlt: ImageVector by lazy {
    icon(
      "RestartAlt",
      "M12,5V2L8,6l4,4V7c3.31,0 6,2.69 6,6c0,2.97 -2.17,5.43 -5,5.91v2.02c3.95,-0.49 7,-3.85 7,-7.93C20,8.58 16.42,5 12,5z",
      "M6,13c0,-1.65 0.67,-3.15 1.76,-4.24L6.34,7.34C4.9,8.79 4,10.79 4,13c0,4.08 3.05,7.44 7,7.93v-2.02C8.17,18.43 6,15.97 6,13z",
    )
  }

  /** The icon of the button that opens the favorites' category sheet. */
  val FolderSpecial: ImageVector by lazy {
    icon(
      "FolderSpecial",
      "M20,6h-8l-2,-2H4C2.9,4 2,4.9 2,6v12c0,1.1 0.9,2 2,2h16c1.1,0 2,-0.9 2,-2V8C22,6.9 21.1,6 20,6z" +
        "M20,18H4V6h5.17l2,2H20V18z" +
        "M17.94,17L15,15.28L12.06,17l0.78,-3.33l-2.59,-2.24l3.41,-0.29L15,8l1.34,3.14l3.41,0.29l-2.59,2.24L17.94,17z",
    )
  }

  /** The icon of the button that selects every item. */
  val DoneAll: ImageVector by lazy {
    icon(
      "DoneAll",
      "M18,7l-1.41,-1.41l-6.34,6.34l1.41,1.41L18,7z" +
        "M22.24,5.59L11.66,16.17L7.48,12l-1.41,1.41L11.66,19l12,-12L22.24,5.59z" +
        "M0.41,13.41L6,19l1.41,-1.41L1.83,12L0.41,13.41z",
    )
  }

  val Reorder: ImageVector by lazy {
    icon(
      "Reorder",
      "M3,15h18v-2H3v2z" + "M3,19h18v-2H3v2z" + "M3,11h18L21,9L3,9v2z" + "M3,5v2h18L21,5L3,5z",
    )
  }

  /** The large icon of a failed screen: a sad android, 120dp. */
  val SadAndroid: ImageVector by lazy {
    ImageVector.Builder(
        name = "SadAndroid",
        defaultWidth = 120.dp,
        defaultHeight = 120.dp,
        viewportWidth = 24f,
        viewportHeight = 24f,
      )
      .addPath(
        pathData =
          PathParser()
            .parsePathString(
              "M16.5,10.8c-0.61,0 -1.1,0.49 -1.1,1.1c0,0.61 0.49,1.1 1.1,1.1s1.1,-0.49 1.1,-1.1C17.6,11.29 17.11,10.8 16.5,10.8z" +
                "M8.2,10.1c-0.61,0 -1.1,0.49 -1.1,1.1s0.49,1.1 1.1,1.1s1.1,-0.49 1.1,-1.1S8.81,10.1 8.2,10.1z" +
                "M22.1,16.4c-0.46,-3.33 -2.24,-5.93 -4.81,-7.45L19.5,6.3c0.1,-0.1 0.1,-0.3 0,-0.4c-0.1,-0.1 -0.3,-0.1 -0.4,0" +
                "l-2.27,2.79c-1.26,-0.66 -2.69,-1.07 -4.23,-1.19c-1.4,-0.15 -2.77,-0.01 -4.05,0.37L6.7,4.7C6.6,4.6 6.4,4.5 6.3,4.6" +
                "C6.2,4.7 6.1,4.9 6.2,5l1.79,3.05c-2.83,1.02 -5.12,3.3 -6.19,6.55l15.44,1.37c0,0.02 -0.01,0.04 -0.01,0.05" +
                "c0,0.59 0.48,1.07 1.07,1.07c0.54,0 0.97,-0.41 1.04,-0.93L22.1,16.4z" +
                "M2.63,14.07c1.51,-3.74 4.83,-6.03 8.84,-6.03c0.35,0 0.71,0.02 1.07,0.06c4.55,0.36 7.94,3.33 8.84,7.64" +
                "l-2.12,-0.19c-0.27,-0.68 -0.95,-1.46 -0.95,-1.46s-0.58,0.66 -0.89,1.29L2.63,14.07z"
            )
            .toNodes(),
        fill = SolidColor(Color.Black),
      )
      .build()
  }

  /** A reply arrow. */
  val Reply: ImageVector by lazy {
    icon(
      "Reply",
      "M10,9V5l-7,7 7,7v-4.1c5,0 8.5,1.6 11,5.1 -1,-5 -4,-10 -11,-11z",
      autoMirror = true,
    )
  }

  /** A tag, pointing right. */
  val Label: ImageVector by lazy {
    icon(
      "Label",
      "M17.63,5.84C17.27,5.33 16.67,5 16,5L5,5.01C3.9,5.01 3,5.9 3,7v10c0,1.1 0.9,1.99 2,1.99L16,19" +
        "c0.67,0 1.27,-0.33 1.63,-0.84L22,12l-4.37,-6.16z",
      autoMirror = true,
    )
  }

  /** A tag with a plus. */
  val NewLabel: ImageVector by lazy {
    icon(
      "NewLabel",
      "M21,12l-4.37,6.16C16.26,18.68 15.65,19 15,19h-3l0,-6H9v-3H3V7c0,-1.1 0.9,-2 2,-2h10c0.65,0 1.26,0.31 1.63,0.84L21,12z" +
        "M10,15H7v-3H5v3H2v2h3v3h2v-3h3V15z",
    )
  }

  /** A folder with a zipper. */
  val FolderZip: ImageVector by lazy {
    icon(
      "FolderZip",
      "M20,6h-8l-2,-2L4,4c-1.1,0 -1.99,0.9 -1.99,2L2,18c0,1.1 0.9,2 2,2h16c1.1,0 2,-0.9 2,-2L22,8" +
        "c0,-1.1 -0.9,-2 -2,-2zM18,12h-2v2h2v2h-2v2h-2v-2h2v-2h-2v-2h2v-2h-2L14,8h2v2h2v2z",
    )
  }

  /** A horseshoe magnet. */
  val Magnet: ImageVector by lazy {
    icon(
      "Magnet",
      "M4,3h5v9c0,1.66 1.34,3 3,3s3,-1.34 3,-3V3h5v9c0,4.42 -3.58,8 -8,8s-8,-3.58 -8,-8V3z" +
        "M6,5v2h1V5H6zM17,5v2h1V5h-1z",
    )
  }

  val Pause: ImageVector by lazy { icon("Pause", "M6,19h4L10,5L6,5v14ZM14,5v14h4L18,5h-4Z") }

  val DownloadDone: ImageVector by lazy {
    icon(
      "DownloadDone",
      "M20.13,5.41l-1.41,-1.41l-9.19,9.19l-4.25,-4.24l-1.41,1.41l5.66,5.66Z",
      "M5,18h14v2h-14Z",
    )
  }

  val GridView: ImageVector by lazy {
    icon(
      "GridView",
      "M3,3v8h8L11,3L3,3ZM9,9L5,9L5,5h4v4ZM3,13v8h8v-8L3,13ZM9,19L5,19v-4h4v4ZM13,3v8h8L21,3h-8ZM19,9h-4L15,5h4v4ZM13,13v8h8v-8h-8ZM19,19h-4v-4h4v4Z",
      evenOdd = true,
    )
  }

  val Sort: ImageVector by lazy {
    icon("Sort", "M3,18h6v-2L3,16v2ZM3,6v2h18L21,6L3,6ZM3,13h12v-2L3,11v2Z", autoMirror = true)
  }

  val ViewList: ImageVector by lazy {
    icon(
      "ViewList",
      "M3,14h4v-4H3V14ZM3,19h4v-4H3V19ZM3,9h4V5H3V9ZM8,14h13v-4H8V14ZM8,19h13v-4H8V19ZM8,5v4h13V5H8Z",
      autoMirror = true,
    )
  }

  val FilterList: ImageVector by lazy {
    icon("FilterList", "M10,18h4v-2h-4v2ZM3,6v2h18L21,6L3,6ZM6,13h12v-2L6,11v2Z")
  }

  /**
   * An icon of one filled path per element of [paths], black before tinting; [evenOdd] fills by the
   * even-odd rule.
   */
  internal fun icon(
    name: String,
    vararg paths: String,
    autoMirror: Boolean = false,
    evenOdd: Boolean = false,
  ): ImageVector =
    materialIcon(name = name, autoMirror = autoMirror) {
      paths.fold(this) { builder, path ->
        builder.addPath(
          pathData = PathParser().parsePathString(path).toNodes(),
          pathFillType = if (evenOdd) PathFillType.EvenOdd else PathFillType.NonZero,
          fill = SolidColor(Color.Black),
        )
      }
    }
}
