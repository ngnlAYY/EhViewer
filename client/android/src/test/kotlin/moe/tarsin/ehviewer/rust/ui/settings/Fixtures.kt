package moe.tarsin.ehviewer.rust.ui.settings

import uniffi.ehviewer.ChoiceEntry
import uniffi.ehviewer.LanguageEntry
import uniffi.ehviewer.RowControl
import uniffi.ehviewer.RowId
import uniffi.ehviewer.SettingsDialog
import uniffi.ehviewer.SettingsRow
import uniffi.ehviewer.SettingsSnapshot
import uniffi.ehviewer.StyleSpan
import uniffi.ehviewer.StyledText
import uniffi.ehviewer.TextStyle

/**
 * The snapshots of the settings pages as Rust shows them in en-US for the values the original
 * application's screenshot tests set, with the texts of its string resources.
 */
internal object Fixtures {
  private fun plain(text: String) = StyledText(text, emptyList())

  private fun page(
    rows: List<SettingsRow>,
    busy: String? = null,
    dialog: SettingsDialog? = null,
    notice: String? = null,
  ) = SettingsSnapshot(rows, busy, dialog, notice)

  private fun row(
    id: RowId,
    title: String,
    summary: String? = null,
    control: RowControl = RowControl.Action,
  ) = SettingsRow(id, title, summary?.let(::plain), true, control)

  private fun switch(id: RowId, title: String, on: Boolean, summary: String? = null) =
    row(id, title, summary, RowControl.Switch(on))

  private fun choice(
    id: RowId,
    title: String,
    entries: List<Pair<Int, String>>,
    selected: Int,
    summary: String? = entries.first { it.first == selected }.second,
  ) =
    row(
      id,
      title,
      summary,
      RowControl.Choice(entries.map { (value, label) -> ChoiceEntry(value, label) }, selected),
    )

  private fun slider(
    id: RowId,
    title: String,
    min: Int,
    max: Int,
    steps: Int,
    value: Int,
    shown: Int = value,
    summary: String? = null,
    shownPositions: List<Int> = emptyList(),
  ) = row(id, title, summary, RowControl.Slider(min, max, steps, value, shown, shownPositions))

  /** A slider whose positions stand for speeds, at level 6. */
  fun timeoutSpeed() =
    page(
      listOf(
        slider(
          RowId.TIMEOUT_SPEED,
          "Timeout speed",
          3,
          10,
          6,
          6,
          shown = 64,
          shownPositions = listOf(0, 16, 32, 64, 128, 256, 512, 1024),
        )
      )
    )

  /** The hub of the pages. */
  val hubRows =
    listOf(
      row(RowId.EH, "EH", control = RowControl.Page),
      row(RowId.DOWNLOAD, "Download", control = RowControl.Page),
      row(RowId.PRIVACY, "Privacy", control = RowControl.Page),
      row(RowId.ADVANCED, "Advanced", control = RowControl.Page),
      row(RowId.ABOUT, "About", control = RowControl.Page),
    )

  /** The summary of the default favorites collection while it is disabled. */
  const val FAVORITES_WARNING = "You won't be able to add favorite notes if you enable this"

  /**
   * The EH page: the account rows show when [signedIn], the news time when [news], and the default
   * favorites collection reads [favorites].
   */
  fun ehRows(
    signedIn: Boolean = true,
    favorites: String = FAVORITES_WARNING,
    news: Boolean = false,
  ) = buildList {
    if (signedIn) {
      add(row(RowId.ACCOUNT, "Account", "Tester"))
      add(
        choice(
          RowId.GALLERY_SITE,
          "Gallery site",
          listOf(0 to "e-hentai", 1 to "exhentai"),
          0,
        )
      )
      add(row(RowId.USER_CONFIG, "EHentai settings", "Settings on EHentai website"))
      add(row(RowId.MY_TAGS, "My tags", "My tags on EHentai website"))
    }
    add(row(RowId.DEFAULT_FAVORITE_SLOT, "Default favorites collection", favorites))
    add(
      choice(
        RowId.DARK_THEME,
        "Dark theme",
        listOf(-1 to "Follow system", 1 to "Always off", 2 to "Always on"),
        -1,
      )
    )
    add(switch(RowId.BLACK_DARK_THEME, "Black dark theme", false))
    add(
      switch(
        RowId.HARMONIZE_CATEGORY_COLOR,
        "Harmonize category color for Dynamic Color",
        true,
      )
    )
    add(
      choice(
        RowId.LAUNCH_PAGE,
        "Launch page",
        listOf(0 to "Homepage", 1 to "Subscription", 2 to "What's hot", 3 to "Toplist"),
        0,
      )
    )
    add(choice(RowId.LIST_MODE, "List mode", listOf(0 to "Detail", 1 to "Thumb"), 0))
    add(slider(RowId.LIST_THUMB_SIZE, "Thumb size in detail mode", 20, 60, 7, 40))
    add(choice(RowId.DETAIL_SIZE, "Detail width", listOf(0 to "Long", 1 to "Short"), 0))
    add(slider(RowId.THUMB_COLUMNS, "Thumb columns", 1, 10, 8, 3))
    add(
      switch(
        RowId.SHOW_GALLERY_PAGES,
        "Show gallery pages",
        true,
        "Display the number of pages in the gallery list",
      )
    )
    add(
      switch(
        RowId.SHOW_READING_PROGRESS,
        "Show reading progress",
        false,
        "Display reading progress in gallery list",
      )
    )
    add(switch(RowId.SHOW_VOTE_STATUS, "Show tag vote status", false))
    add(
      switch(
        RowId.SHOW_COMMENTS,
        "Show gallery comments",
        true,
        "Show comments on the gallery details page",
      )
    )
    add(
      slider(
        RowId.COMMENT_THRESHOLD,
        "Comment score threshold",
        -101,
        100,
        200,
        -100,
        summary = "Hide comments at or below this score (-101 disables)",
      )
    )
    add(
      row(
        RowId.FILTER,
        "Blockers",
        "Block gallery or comment by title, uploader, tags and commenter",
      )
    )
    add(switch(RowId.METERED_NETWORK_WARNING, "Metered network warning", false))
    if (signedIn) {
      add(
        switch(
          RowId.SHOW_JPN_TITLE,
          "Show Japanese title",
          false,
          "Require enabling Japanese Title in Settings on EHentai website",
        )
      )
      add(switch(RowId.REQUEST_NEWS, "Timed request news page", news))
      if (news) add(row(RowId.REQUEST_NEWS_TIME, "Set time to request news"))
      add(switch(RowId.HIDE_HV_EVENTS, "Hide HV event Notifications", false))
    }
  }

  private const val SECURE_SUMMARY =
    "Prevent the content of the app from being taken screenshots of or shown in the " +
      "\"Recent Apps\" list."

  private fun privacyRows(lock: Boolean, delay: Int = 0) = buildList {
    add(switch(RowId.SECURITY, "Require Unlock", lock))
    if (lock) {
      add(
        slider(
          RowId.SECURITY_DELAY,
          "Lock Delay",
          0,
          30,
          29,
          delay,
          summary =
            if (delay == 0) "Unlock is required whenever you return to this App"
            else "No unlock is required when leaving App and returning within $delay minute(s)",
        )
      )
    }
    add(
      switch(
        RowId.ENABLED_SECURITY,
        "Prevent screenshots",
        delay > 0,
        SECURE_SUMMARY,
      )
    )
    add(
      row(
        RowId.CLEAR_SEARCH_HISTORY,
        "Clear device search history",
        "Remove searches you have performed from this device",
      )
    )
  }

  val privacyOffRows = privacyRows(lock = false)

  val privacyImmediateRows = privacyRows(lock = true)

  val privacyDelayRows = privacyRows(lock = true, delay = 5)

  /** The languages the test application offers. */
  val languages =
    listOf(
      LanguageEntry("system", "System Language (Default)"),
      LanguageEntry("en", "English"),
      LanguageEntry("zh-CN", "中文 (中国)"),
      LanguageEntry("zh-HK", "中文 (中國香港特別行政區)"),
      LanguageEntry("zh-TW", "中文 (台灣)"),
    )

  /** The advanced page for the values of the original's test; [changed] sets them all away. */
  fun advancedRows(signedIn: Boolean = false, changed: Boolean = false) = buildList {
    add(
      switch(
        RowId.SAVE_PARSE_ERROR_BODY,
        "Save HTML content when parsing error",
        !changed,
        "Html content may be privacy-sensitive",
      )
    )
    add(
      switch(
        RowId.SAVE_CRASH_LOG,
        "Save crash log when app crashes",
        !changed,
        "Crash logs help developers fix bugs",
      )
    )
    add(row(RowId.DUMP_LOG, "Dump logcat", "Save logcat to external storage"))
    val cache = if (changed) 2560 else 640
    add(
      choice(
        RowId.READ_CACHE_SIZE,
        "Read cache size",
        listOf(
          320 to "320 MB",
          640 to "640 MB",
          1280 to "1280 MB",
          2560 to "2560 MB",
          5120 to "5120 MB",
        ),
        cache,
      )
    )
    add(
      row(
        RowId.APP_LANGUAGE,
        "App language",
        "System Language (Default)",
        RowControl.Language(languages, "system"),
      )
    )
    val threshold = if (changed) 4096 else 16384
    add(
      slider(
        RowId.HARDWARE_BITMAP_THRESHOLD,
        "Hardware bitmap (better performance) threshold",
        0,
        16384,
        3,
        threshold,
        summary = "Try decreasing this if long images fail to load",
      )
    )
    add(switch(RowId.PRELOAD_THUMB_AGGRESSIVELY, "Preload thumbs aggressively", changed))
    add(
      switch(
        RowId.ANIMATE_ITEMS,
        "List item animations",
        !changed,
        "Try disabling this if you are facing crashes / frame drops",
      )
    )
    add(
      switch(
        RowId.DESKTOP_SITE,
        "Desktop site",
        !changed,
        "Higher default image resolution\nTry disabling this if failed to bypass Cloudflare",
      )
    )
    add(
      row(
        RowId.EXPORT_DATA,
        "Export data",
        "Save data like download list, quick search list, to external storage",
      )
    )
    add(row(RowId.IMPORT_DATA, "Import data", "Load data which were previously saved"))
    if (signedIn) {
      add(
        row(RowId.BACKUP_FAVORITES, "Backup favorite list", "Backup remote favorite list to local")
      )
    }
    add(row(RowId.OPEN_BY_DEFAULT, "Open by default"))
  }

  /** The download page for the values of the original's test; [changed] sets them all away. */
  fun downloadRows(changed: Boolean = false, location: String = "/storage/emulated/0/EhViewer") =
    buildList {
      add(row(RowId.DOWNLOAD_LOCATION, "Download location", location))
      add(
        switch(
          RowId.MEDIA_SCAN,
          "Allow media scan",
          false,
          "Most gallery apps will ignore pictures in the download path",
        )
      )
      val concurrency = if (changed) 7 else 3
      add(
        choice(
          RowId.MULTI_THREAD_DOWNLOAD,
          "Concurrency download",
          listOf(1 to "1", 3 to "3", 5 to "5", 7 to "7"),
          concurrency,
          "Up to $concurrency images",
        )
      )
      val delay = if (changed) 0 else 1000
      add(
        choice(
          RowId.DOWNLOAD_DELAY,
          "Download delay",
          listOf(0, 500, 1000, 1500, 2000, 3000, 4000, 5000, 10000, 20000).map { it to "$it" },
          delay,
          "Delay $delay ms per download",
        )
      )
      val level = if (changed) 9 else 6
      add(
        slider(
          RowId.TIMEOUT_SPEED,
          "Minimum download speed (in KB/s)",
          3,
          10,
          6,
          level,
          shown = 1 shl level,
        )
      )
      val preload = if (changed) 13 else 5
      add(
        choice(
          RowId.PRELOAD_IMAGE,
          "Preload image",
          listOf(3, 5, 7, 11, 13, 17).map { it to "$it" },
          preload,
          "Preload next $preload image",
        )
      )
      add(
        switch(
          RowId.DOWNLOAD_ORIGIN_IMAGE,
          "Download original image",
          changed,
          "Caution! May require GP",
        )
      )
      add(switch(RowId.SAVE_AS_CBZ, "Save as CBZ archive", changed))
      add(
        switch(
          RowId.ARCHIVE_METADATA,
          "Archive metadata",
          !changed,
          "Generate ComicInfo.xml on archive download",
        )
      )
    }

  private val updateFrequencies =
    listOf(
      0 to "Never",
      1 to "Daily",
      3 to "Every 3 days",
      7 to "Weekly",
      14 to "Biweekly",
      30 to "Monthly",
    )

  /** The about page for the values of the original's test. */
  fun aboutRows(backup: Boolean = false, ci: Boolean = true, interval: Int = 7) =
    listOf(
      row(
        RowId.DECLARATION,
        "EhViewer",
        "EhViewer is not affiliated with E-Hentai.org in any way",
        RowControl.Info,
      ),
      SettingsRow(
        RowId.AUTHOR,
        "Author",
        StyledText(
          "Hippo \nNekoInverter\n飛鳥澪\nFoolbar",
          listOf(
            StyleSpan(TextStyle.STRIKE, 0u, 6u),
            StyleSpan(TextStyle.STRIKE, 7u, 19u),
            StyleSpan(TextStyle.STRIKE, 20u, 23u),
          ),
        ),
        true,
        RowControl.Info,
      ),
      row(
        RowId.LATEST_RELEASE,
        "Latest release",
        "https://github.com/example/EhViewer/releases",
        RowControl.Link("https://github.com/example/EhViewer/releases"),
      ),
      row(
        RowId.SOURCE,
        "Source",
        "https://github.com/example/EhViewer",
        RowControl.Link("https://github.com/example/EhViewer"),
      ),
      row(RowId.LICENSE, "License"),
      row(
        RowId.VERSION,
        "Build version",
        "1.15.0-SNAPSHOT (0123abc)\nCommitted at 2026-01-02 03:04",
        RowControl.Info,
      ),
      switch(RowId.BACKUP_BEFORE_UPDATE, "Backup data before update", backup),
      switch(RowId.CI_UPDATE_CHANNEL, "Use CI update channel", ci),
      choice(RowId.AUTO_UPDATES, "Automatically check for updates", updateFrequencies, interval),
      row(RowId.CHECK_FOR_UPDATES, "Check for updates"),
    )

  fun hub() = page(hubRows)

  fun eh(signedIn: Boolean = true, favorites: String = FAVORITES_WARNING, news: Boolean = false) =
    page(ehRows(signedIn, favorites, news))

  fun privacy(rows: List<SettingsRow> = privacyOffRows) = page(rows)

  fun advanced(signedIn: Boolean = false, changed: Boolean = false) =
    page(advancedRows(signedIn, changed))

  fun download(changed: Boolean = false, location: String = "/storage/emulated/0/EhViewer") =
    page(downloadRows(changed, location))

  fun about(busy: Boolean = false, backup: Boolean = false, ci: Boolean = true, interval: Int = 7) =
    page(aboutRows(backup, ci, interval), if (busy) "Please wait" else null)

  fun with(
    snapshot: SettingsSnapshot,
    dialog: SettingsDialog? = snapshot.dialog,
    notice: String? = snapshot.notice,
  ) = snapshot.copy(dialog = dialog, notice = notice)

  fun row(snapshot: SettingsSnapshot, id: RowId): SettingsRow = snapshot.rows.first { it.id == id }
}
