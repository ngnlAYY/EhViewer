package moe.tarsin.ehviewer.rust.ui

import kotlin.test.assertEquals
import org.junit.Test
import uniffi.ehviewer.Destination
import uniffi.ehviewer.ListQuery

/** Each destination's placeholder names it until the screen of its step replaces it. */
class PlaceholderTest {
  @Test
  fun everyDestinationHasItsName() {
    val query = ListQuery(0, null, null, null, 0, -1, null, null, -1, -1, -1, -1, -1)
    val names =
      mapOf(
        Destination.SignIn to "Sign in",
        Destination.WebViewSignIn to "Sign in on the site",
        Destination.HomePage to "Homepage",
        Destination.Subscription to "Subscription",
        Destination.Whatshot to "What's hot",
        Destination.Toplist to "Toplist",
        Destination.Favourites to "Favourites",
        Destination.History to "History",
        Destination.Downloads to "Downloads",
        Destination.Settings to "Settings",
        Destination.DownloadSettings to "Download settings",
        Destination.EhSettings to "EH settings",
        Destination.PrivacySettings to "Privacy settings",
        Destination.AdvancedSettings to "Advanced settings",
        Destination.AboutSettings to "About",
        Destination.Filter to "Filter",
        Destination.MyTags to "My tags",
        Destination.UserConfig to "User config",
        Destination.Licenses to "Open source licenses",
        Destination.ImageSearch to "Image search",
        Destination.GalleryList(query) to "Gallery list",
        Destination.GalleryDetail(7L, "t", 0) to "Gallery 7",
        Destination.GalleryComments(7L) to "Comments of gallery 7",
        Destination.Progress(7L, "p", 2) to "Opening page of gallery 7",
        Destination.Reader(7L, "t", -1) to "Reader of gallery 7",
        Destination.ReaderArchive("content://a") to "Reader of an archive",
      )
    for ((destination, name) in names) assertEquals(name, destinationName(destination))
  }
}
