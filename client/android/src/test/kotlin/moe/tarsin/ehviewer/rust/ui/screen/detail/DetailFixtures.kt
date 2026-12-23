package moe.tarsin.ehviewer.rust.ui.screen.detail

import moe.tarsin.ehviewer.rust.ui.wholeList
import uniffi.ehviewer.ActionSheet
import uniffi.ehviewer.ActionsSnapshot
import uniffi.ehviewer.ArchiveItem
import uniffi.ehviewer.BodyRun
import uniffi.ehviewer.CategoryColor
import uniffi.ehviewer.ChoiceRow
import uniffi.ehviewer.CommentCard
import uniffi.ehviewer.CommentsPreview
import uniffi.ehviewer.DetailBody
import uniffi.ehviewer.DetailContent
import uniffi.ehviewer.DetailDialog
import uniffi.ehviewer.DetailLabels
import uniffi.ehviewer.DetailPage
import uniffi.ehviewer.DetailSnapshot
import uniffi.ehviewer.DetailState
import uniffi.ehviewer.DetailTag
import uniffi.ehviewer.DetailTagGroup
import uniffi.ehviewer.FundsItem
import uniffi.ehviewer.InfoAction
import uniffi.ehviewer.InfoCard
import uniffi.ehviewer.InfoRow
import uniffi.ehviewer.PreviewCell
import uniffi.ehviewer.PreviewClip
import uniffi.ehviewer.PreviewKey
import uniffi.ehviewer.PreviewState
import uniffi.ehviewer.ThumbnailKey
import uniffi.ehviewer.TorrentRow

internal val DetailLabelTexts =
  DetailLabels(
    share = "Share",
    addTag = "Add tag",
    refresh = "Refresh",
    clearCache = "Clear image cache",
    openInBrowser = "Open in other app",
    exportArchive = "Export as archive",
  )

/** A plain text run. */
internal fun run(text: String, bold: Boolean = false, link: String? = null) =
  BodyRun.Text(text, bold, italic = false, underline = false, strike = false, link = link)

/** A comment card. */
internal fun card(
  id: Long,
  user: String,
  body: List<BodyRun>,
  time: String = "Mar 2, 2020",
  score: String = "",
  edited: String = "",
) = CommentCard(id, user, time, body, score, edited)

/** The page of the gallery with the comment of its uploader, as the detail screen shows it. */
internal fun loadedPage(
  previews: List<PreviewCell> = emptyList(),
  state: PreviewState = PreviewState.Idle,
  newer: List<String> = emptyList(),
  comments: CommentsPreview? =
    CommentsPreview(
      listOf(card(0, "alice (Uploader)", listOf(run("Thanks for reading.")), "Mar 1, 2020")),
      "No more comments",
    ),
) =
  DetailPage(
    newerVersions = newer,
    newerText = "Newer versions",
    favorited = true,
    favoriteText = "Read Later",
    similarText = "Similar",
    archiveText = "Archive",
    torrentText = "Torrent (0)",
    rating = 4.5f,
    ratingText = "AMAZING (4.50, 10)",
    tags =
      listOf(
        DetailTagGroup(
          "language",
          listOf(
            DetailTag("language:english", "english", weak = false, solid = false, vote = null),
            DetailTag("language:rewrite", "rewrite", weak = true, solid = false, vote = null),
          ),
        )
      ),
    noTagsText = "No tags",
    comments = comments,
    previews = previews,
    patch = wholeList(previews.size),
    previewsState = state,
  )

/** The content of the gallery in [state], its previews in [previewColumns] columns. */
internal fun content(state: DetailState, previewColumns: UInt = 3u) =
  DetailContent(
    cover = ThumbnailKey("https://thumbs.test/cover.png", 4000001),
    category = CategoryColor("DOUJINSHI", 0xFFF44336u),
    uploader = "alice",
    readText = "Read",
    downloadText = "Download",
    info = InfoCard("English", "12 MiB", "3", "1 page", "2020-03-01 08:00"),
    previewColumns = previewColumns,
    state = state,
  )

/** The snapshot of the detail screen. */
internal fun detail(
  body: DetailBody = DetailBody.Content(content(DetailState.Loaded(loadedPage()))),
  dialog: DetailDialog? = null,
  notice: String? = null,
  readOffer: uniffi.ehviewer.ReadOffer? = null,
  actions: ActionsSnapshot = ActionsSnapshot(null, null),
  busy: String? = null,
) =
  DetailSnapshot(
    "Commented gallery",
    DetailLabelTexts,
    body,
    dialog,
    busy,
    readOffer,
    notice,
    actions,
    "https://e-hentai.org/g/1/token/",
  )

internal fun previewCells(count: Int, clip: Boolean = false) =
  List(count) {
    PreviewCell(
      it,
      PreviewKey(
        "https://previews.test/p${it / 2}.jpg",
        if (clip) PreviewClip(it % 2 * 20, 20, 30) else null,
      ),
    )
  }

/** The address of the sprite [shapedPreviews] cuts its first three previews from. */
private const val SHAPES_SPRITE = "https://previews.test/shapes.jpg"

/**
 * Six previews of every shape: an upright, a wide and a long cell of one sprite, then an upright, a
 * wide and a long image of their own.
 */
internal fun shapedPreviews() =
  listOf(
    PreviewCell(0, PreviewKey(SHAPES_SPRITE, PreviewClip(0, 40, 60))),
    PreviewCell(1, PreviewKey(SHAPES_SPRITE, PreviewClip(40, 60, 30))),
    PreviewCell(2, PreviewKey(SHAPES_SPRITE, PreviewClip(100, 20, 60))),
    PreviewCell(3, PreviewKey("https://previews.test/upright.jpg", null)),
    PreviewCell(4, PreviewKey("https://previews.test/wide.jpg", null)),
    PreviewCell(5, PreviewKey("https://previews.test/long.jpg", null)),
  )

/** The sizes of the pictures of [shapedPreviews], and of a wide cover. */
internal val ShapedSizes =
  mapOf(
    SHAPES_SPRITE to (120 to 60),
    "https://previews.test/wide.jpg" to (60 to 30),
    "https://previews.test/long.jpg" to (20 to 60),
    "https://thumbs.test/cover.png" to (60 to 40),
  )

internal val InfoRows =
  listOf(
    InfoRow("GID", "4000001", InfoAction.COPY),
    InfoRow("URL", "https://e-hentai.org/g/4000001/c0ffee1234", InfoAction.COPY_LINK),
    InfoRow("Parent", "https://e-hentai.org/g/3000001/aaaa", InfoAction.OPEN),
  )

internal val Torrents =
  listOf(
    TorrentRow("first.torrent", "2020-03-01", "alice", "12 MiB", "1 / 2 / 3", outdated = false),
    TorrentRow("old.torrent", "2019-03-01", "bob", "10 MiB", "0 / 0 / 0", outdated = true),
  )

internal val Archives =
  DetailDialog.Archives(
    fundsTitle = "Funds",
    funds = listOf(FundsItem("GP", "1,000"), FundsItem("Credits", "50")),
    regular =
      listOf(
        ArchiveItem(1u, "Original", "1000 GP", "12 MiB"),
        ArchiveItem(2u, "Resample", "300 GP", "4 MiB"),
      ),
    hath = listOf(ArchiveItem(3u, "780x", "Free", "2 MiB")),
  )

internal fun favoriteSheet() =
  ActionSheet.FavoriteSlot(
    title = "Favorites",
    rows = listOf(ChoiceRow("Read Later", false), ChoiceRow("Favorites 1", true)),
    removal = false,
    note = "note",
    noteHint = "Note",
    noteLimit = 200u,
  )

/** A comments snapshot with two comments; the flags are the ones a test sets. */
internal fun commentsSnapshot(): uniffi.ehviewer.CommentsSnapshot {
  val comments =
    listOf(
      card(0, "Sample uploader (Uploader)", listOf(run("Thanks"))),
      card(1, "Reader one", listOf(run("Lovely art")), score = "+5"),
    )
  return uniffi.ehviewer.CommentsSnapshot(
    comments,
    wholeList(comments.size),
    false,
    "Click to load more comments",
    true,
    uniffi.ehviewer.CommentsPadding.MINIMUM,
    false,
    "",
    emptyList(),
    emptyList(),
    false,
    false,
    null,
    null,
  )
}
