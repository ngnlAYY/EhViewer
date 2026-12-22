package moe.tarsin.ehviewer.rust.ui

import uniffi.ehviewer.Destination
import uniffi.ehviewer.ListQuery
import uniffi.ehviewer.SavedEntry
import uniffi.ehviewer.SavedStack

/**
 * The back stack as values the platform's saved state keeps: a version and, per entry, the name of
 * the destination followed by its arguments, the text of what the screen kept and the entry's
 * identity. Rust decides whether a stack is usable and reads the texts; this only carries them.
 */
object StackSaver {
  /** Encodes [stack] into lists and primitives that the platform's saved state stores. */
  fun encode(stack: SavedStack): ArrayList<Any?> =
    arrayListOf(
      stack.version.toLong(),
      ArrayList(
        stack.entries.map { arrayListOf(encode(it.destination), it.state, it.id?.toLong()) }
      ),
    )

  /** The stack [saved] holds; null when it is not one this encoder wrote. */
  fun decode(saved: Any?): SavedStack? {
    val list = saved as? List<*> ?: return null
    val version = (list.getOrNull(0) as? Long)?.toUInt() ?: return null
    val entries = list.getOrNull(1) as? List<*> ?: return null
    return try {
      SavedStack(
        version,
        entries.map { entry ->
          val parts = entry as? List<*> ?: return null
          val destination = decode(parts.getOrNull(0) as? List<*> ?: return null) ?: return null
          SavedEntry(
            destination,
            parts.getOrNull(1) as? String,
            (parts.getOrNull(2) as? Long)?.toULong(),
          )
        },
      )
    } catch (_: IndexOutOfBoundsException) {
      null
    }
  }

  private fun encode(destination: Destination): ArrayList<Any?> =
    when (destination) {
      Destination.SignIn -> arrayListOf("SignIn")
      Destination.WebViewSignIn -> arrayListOf("WebViewSignIn")
      Destination.HomePage -> arrayListOf("HomePage")
      Destination.Subscription -> arrayListOf("Subscription")
      Destination.Whatshot -> arrayListOf("Whatshot")
      Destination.Toplist -> arrayListOf("Toplist")
      Destination.Favourites -> arrayListOf("Favourites")
      Destination.History -> arrayListOf("History")
      Destination.Downloads -> arrayListOf("Downloads")
      Destination.Settings -> arrayListOf("Settings")
      Destination.DownloadSettings -> arrayListOf("DownloadSettings")
      Destination.EhSettings -> arrayListOf("EhSettings")
      Destination.PrivacySettings -> arrayListOf("PrivacySettings")
      Destination.AdvancedSettings -> arrayListOf("AdvancedSettings")
      Destination.AboutSettings -> arrayListOf("AboutSettings")
      Destination.Filter -> arrayListOf("Filter")
      Destination.MyTags -> arrayListOf("MyTags")
      Destination.UserConfig -> arrayListOf("UserConfig")
      Destination.Licenses -> arrayListOf("Licenses")
      Destination.ImageSearch -> arrayListOf("ImageSearch")
      is Destination.GalleryList ->
        with(destination.query) {
          arrayListOf(
            "GalleryList",
            mode,
            previous,
            next,
            seek,
            range,
            category,
            keyword,
            imageHash,
            language,
            advancedSearch,
            minimumRating,
            pageFrom,
            pageTo,
          )
        }
      is Destination.GalleryDetail ->
        arrayListOf("GalleryDetail", destination.gid, destination.token, destination.page)
      is Destination.GalleryComments -> arrayListOf("GalleryComments", destination.gid)
      is Destination.Progress ->
        arrayListOf("Progress", destination.gid, destination.pageToken, destination.pageIndex)
      is Destination.Reader ->
        arrayListOf("Reader", destination.gid, destination.token, destination.page)
      is Destination.ReaderArchive -> arrayListOf("ReaderArchive", destination.source)
    }

  private fun decode(list: List<*>): Destination? {
    val arguments = list.drop(1)
    return when (list.firstOrNull()) {
      "SignIn" -> Destination.SignIn
      "WebViewSignIn" -> Destination.WebViewSignIn
      "HomePage" -> Destination.HomePage
      "Subscription" -> Destination.Subscription
      "Whatshot" -> Destination.Whatshot
      "Toplist" -> Destination.Toplist
      "Favourites" -> Destination.Favourites
      "History" -> Destination.History
      "Downloads" -> Destination.Downloads
      "Settings" -> Destination.Settings
      "DownloadSettings" -> Destination.DownloadSettings
      "EhSettings" -> Destination.EhSettings
      "PrivacySettings" -> Destination.PrivacySettings
      "AdvancedSettings" -> Destination.AdvancedSettings
      "AboutSettings" -> Destination.AboutSettings
      "Filter" -> Destination.Filter
      "MyTags" -> Destination.MyTags
      "UserConfig" -> Destination.UserConfig
      "Licenses" -> Destination.Licenses
      "ImageSearch" -> Destination.ImageSearch
      "GalleryList" ->
        Destination.GalleryList(
          ListQuery(
            mode = arguments[0] as? Int ?: return null,
            previous = arguments[1] as? String,
            next = arguments[2] as? String,
            seek = arguments[3] as? String,
            range = arguments[4] as? Int ?: return null,
            category = arguments[5] as? Int ?: return null,
            keyword = arguments[6] as? String,
            imageHash = arguments[7] as? String,
            language = arguments[8] as? Int ?: return null,
            advancedSearch = arguments[9] as? Int ?: return null,
            minimumRating = arguments[10] as? Int ?: return null,
            pageFrom = arguments[11] as? Int ?: return null,
            pageTo = arguments[12] as? Int ?: return null,
          )
        )
      "GalleryDetail" ->
        Destination.GalleryDetail(
          arguments[0] as? Long ?: return null,
          arguments[1] as? String ?: return null,
          arguments[2] as? Int ?: return null,
        )
      "GalleryComments" -> Destination.GalleryComments(arguments[0] as? Long ?: return null)
      "Progress" ->
        Destination.Progress(
          arguments[0] as? Long ?: return null,
          arguments[1] as? String ?: return null,
          arguments[2] as? Int ?: return null,
        )
      "Reader" ->
        Destination.Reader(
          arguments[0] as? Long ?: return null,
          arguments[1] as? String ?: return null,
          arguments[2] as? Int ?: return null,
        )
      "ReaderArchive" -> Destination.ReaderArchive(arguments[0] as? String ?: return null)
      else -> null
    }
  }
}
