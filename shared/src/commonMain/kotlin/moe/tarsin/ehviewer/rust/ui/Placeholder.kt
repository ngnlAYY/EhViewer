package moe.tarsin.ehviewer.rust.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import uniffi.ehviewer.Destination

/** The test tag of the placeholder of the entry [id]. */
fun placeholderTag(id: ULong): String = "placeholder-$id"

/** The name a placeholder shows for [destination], until its screen is built. */
fun destinationName(destination: Destination): String =
  when (destination) {
    Destination.SignIn -> "Sign in"
    Destination.WebViewSignIn -> "Sign in on the site"
    Destination.HomePage -> "Homepage"
    Destination.Subscription -> "Subscription"
    Destination.Whatshot -> "What's hot"
    Destination.Toplist -> "Toplist"
    Destination.Favourites -> "Favourites"
    Destination.History -> "History"
    Destination.Downloads -> "Downloads"
    Destination.Settings -> "Settings"
    Destination.DownloadSettings -> "Download settings"
    Destination.EhSettings -> "EH settings"
    Destination.PrivacySettings -> "Privacy settings"
    Destination.AdvancedSettings -> "Advanced settings"
    Destination.AboutSettings -> "About"
    Destination.Filter -> "Filter"
    Destination.MyTags -> "My tags"
    Destination.UserConfig -> "User config"
    Destination.Licenses -> "Open source licenses"
    Destination.ImageSearch -> "Image search"
    is Destination.GalleryList -> "Gallery list"
    is Destination.GalleryDetail -> "Gallery " + destination.gid
    is Destination.GalleryComments -> "Comments of gallery " + destination.gid
    is Destination.Progress -> "Opening page of gallery " + destination.gid
    is Destination.Reader -> "Reader of gallery " + destination.gid
    is Destination.ReaderArchive -> "Reader of an archive"
  }

/** A plain screen that names its destination; each screen step replaces it with its own screen. */
@Composable
fun Placeholder(id: ULong, destination: Destination, modifier: Modifier = Modifier) {
  Box(modifier.fillMaxSize().testTag(placeholderTag(id)), contentAlignment = Alignment.Center) {
    Text(
      destinationName(destination),
      Modifier.padding(16.dp),
      style = MaterialTheme.typography.titleMedium,
    )
  }
}
