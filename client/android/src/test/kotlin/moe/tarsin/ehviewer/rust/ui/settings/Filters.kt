package moe.tarsin.ehviewer.rust.ui.settings

import uniffi.ehviewer.AddFilterDialog
import uniffi.ehviewer.DeleteFilterDialog
import uniffi.ehviewer.FilterEntry
import uniffi.ehviewer.FilterGroup
import uniffi.ehviewer.FilterMode
import uniffi.ehviewer.FilterModeEntry
import uniffi.ehviewer.FilterSnapshot
import uniffi.ehviewer.HelpDialog
import uniffi.ehviewer.LibraryEntry
import uniffi.ehviewer.LicensesSnapshot

/** The snapshots of the filter and licenses pages, in English. */
internal object FilterFixtures {
  val modes =
    listOf(
      FilterModeEntry(FilterMode.TITLE, "Title"),
      FilterModeEntry(FilterMode.UPLOADER, "Uploader"),
      FilterModeEntry(FilterMode.TAG, "Tag"),
      FilterModeEntry(FilterMode.TAG_NAMESPACE, "Tag namespace"),
      FilterModeEntry(FilterMode.COMMENTER, "Commenter"),
      FilterModeEntry(FilterMode.COMMENT, "Comment Regex"),
    )

  fun filters(animate: Boolean = true) =
    FilterSnapshot(
      loaded = true,
      groups =
        listOf(
          FilterGroup(
            FilterMode.TITLE,
            "Title",
            listOf(FilterEntry(1, "sample title", true), FilterEntry(2, "another title", false)),
          ),
          FilterGroup(FilterMode.UPLOADER, "Uploader", listOf(FilterEntry(3, "uploader", true))),
          FilterGroup(FilterMode.TAG, "Tag", listOf(FilterEntry(4, "female:example", true))),
          FilterGroup(
            FilterMode.COMMENTER,
            "Commenter",
            listOf(FilterEntry(5, "commenter", true)),
          ),
        ),
      showTip = false,
      animateItems = animate,
      add = null,
      confirm = null,
      help = null,
      notice = null,
    )

  fun empty() = filters().copy(groups = emptyList(), showTip = true)

  fun addDialog(error: String? = null) =
    AddFilterDialog(
      title = "Add blocker",
      modeLabel = "Blocker Type",
      textLabel = "Blocker text",
      confirm = "Add",
      modes = modes,
      error = error,
    )

  fun deleteDialog() =
    DeleteFilterDialog(question = "Delete blocker \"sample title\"?", confirm = "Delete")

  fun helpDialog() =
    HelpDialog(
      title = "Blockers",
      text =
        "This blocking system filters the result of EHentai website blocking system.\n\nTitle Blocker: exclude the gallery whose title contains the word.\n\nUploader Blocker: exclude the gallery which was uploaded by the uploader.\n\nTag Blocker: exclude the gallery which contain the tag, it takes more time to get gallery list.\n\nTag Namespace Blocker: exclude the gallery which contain the tag namespace, it takes more time to get gallery list.\n\nCommenter Blocker: exclude the comments posted by the commenter.\n\nComment Blocker: exclude the comments matching the regex.",
    )

  fun licenses(notice: String? = null) =
    LicensesSnapshot(
      libraries =
        listOf(
          LibraryEntry("anyhow", "1.0.86", listOf("MIT", "Apache-2.0"), true),
          LibraryEntry("tokio", "1.40.0", listOf("MIT"), true),
          LibraryEntry("vendored", "0.1.0", listOf("Apache-2.0"), false),
        ),
      notice = notice,
    )
}
