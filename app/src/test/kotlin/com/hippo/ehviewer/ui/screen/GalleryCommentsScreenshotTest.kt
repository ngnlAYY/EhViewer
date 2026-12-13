package com.hippo.ehviewer.ui.screen

import android.app.Application
import android.content.ClipboardManager
import androidx.activity.ComponentActivity
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasAnySibling
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.test.core.app.ApplicationProvider
import com.ehviewer.core.database.model.FilterMode
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.client.EhEngine
import com.hippo.ehviewer.client.EhFilter
import com.hippo.ehviewer.client.EhFilter.forget
import com.hippo.ehviewer.client.data.ListUrlBuilder
import com.hippo.ehviewer.client.parser.GalleryPageUrlParser
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.FakeImageLoader
import com.hippo.ehviewer.ui.FakeSite
import com.hippo.ehviewer.ui.FixedTimeZone
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.hippo.ehviewer.ui.destinations.ReaderScreenDestination
import com.hippo.ehviewer.ui.reader.ReaderScreenArgs
import io.ktor.client.request.HttpRequestData
import io.ktor.http.HttpMethod
import io.ktor.http.content.OutgoingContent
import io.ktor.http.parseQueryString
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/gallery_comments"

/** The gallery whose comments the tests show. */
private const val GID = 4_000_001L
private const val TOKEN = "c0ffee1234"
private const val DETAIL_PATH = "/g/$GID/$TOKEN"

/** How long a test waits for the site or the database. */
private const val WAIT_MILLIS = 5_000L

/** Longer than a short snackbar shows. */
private const val SNACKBAR_MILLIS = 5_000L

/** Wider than the reply button; the comments and the more button span the screen. */
private const val REPLY_MAX_WIDTH_DP = 100

/** The site's controls under a comment: both votes, an up vote cast, or the author's edit. */
private const val VOTE = "<a>Vote+</a><a>Vote-</a>"
private const val VOTED_UP = "<a style=\"font-weight:bold\">Vote+</a><a>Vote-</a>"
private const val EDIT = "<a>Edit</a>"

private const val GALLERY_URL = "https://e-hentai.org/g/3000002/a1b2c3d4e5/"
private const val PAGE_URL = "https://e-hentai.org/s/abcdef1234/$GID-3"
private const val SITE_URL = "https://example.org/artist"

/** A comment as the site's gallery page lists it; [body] is the comment's HTML. */
private data class SiteComment(
  val id: Long,
  val user: String,
  val posted: String,
  val body: String,
  val score: Int? = null,
  val controls: String = "",
  val votes: String? = null,
  val edited: String? = null,
) {
  fun html() = buildString {
    append("<div class=\"c1\">")
    append("<div class=\"c3\">Posted on $posted by: <a>$user</a></div>")
    if (controls.isNotEmpty()) append("<div class=\"c4\">$controls</div>")
    score?.let { append("<div class=\"c5\"><span>${if (it > 0) "+$it" else "$it"}</span></div>") }
    votes?.let { append("<div class=\"c7\">$it</div>") }
    edited?.let { append("<div class=\"c8\">Last edited on $it</div>") }
    append("<div class=\"c6\" id=\"comment_$id\">$body</div>")
    append("</div>")
  }
}

/** A comment that is only a link, so its first line is the link. */
private fun link(url: String) = "<a href=\"$url\">$url</a>"

private val UPLOADER =
  SiteComment(
    0,
    "Sample uploader",
    "01 March 2020, 09:00",
    "Thanks for reading. <b>Part two</b> is coming soon.",
  )
private val OLDER =
  SiteComment(
    1100,
    "Reader zero",
    "01 March 2020, 09:30",
    "The first comment, older than the rest.",
    score = 1,
    controls = VOTE,
  )
private val READER_ONE =
  SiteComment(
    1101,
    "Reader one",
    "02 March 2020, 10:15",
    "Lovely art and a well paced story. The colours in the later chapters stand out, and the " +
      "ending ties every thread together.",
    score = 5,
    controls = VOTE,
    votes = "Base +2, Reader two +3",
  )
private val OWN =
  SiteComment(
    1102,
    "Reader two",
    "02 March 2020, 11:40",
    "My own comment, <span style=\"text-decoration:underline;\">edited</span> once to fix a " +
      "typo in the second sentence.",
    score = 3,
    controls = EDIT,
    edited = "03 March 2020, 08:05",
  )
private val VOTED =
  SiteComment(
    1103,
    "Reader three",
    "02 March 2020, 12:00",
    "A comment I voted up, because it explains the translation notes at the end.",
    score = -2,
    controls = VOTED_UP,
    votes = "Base -4, Reader one +1, Reader two +1",
  )
private val ANCHOR =
  SiteComment(
    1107,
    "Reader seven",
    "02 March 2020, 13:00",
    "<a href=\"#c1109\">#c1109</a> has the answer.",
    controls = VOTE,
  )
private val GALLERY_LINK =
  SiteComment(1104, "Reader four", "02 March 2020, 14:00", link(GALLERY_URL), controls = VOTE)
private val PAGE_LINK =
  SiteComment(1105, "Reader five", "02 March 2020, 15:00", link(PAGE_URL), controls = VOTE)
private val SITE_LINK =
  SiteComment(1106, "Reader six", "02 March 2020, 16:00", link(SITE_URL), controls = VOTE)
private val MISSING_ANCHOR =
  SiteComment(
    1108,
    "Reader eight",
    "02 March 2020, 17:00",
    "<a href=\"#c9999\">#c9999</a> was removed.",
    controls = VOTE,
  )
/** Comments enough to put the last one below the screen. */
private val MIDDLE =
  listOf("ten", "eleven", "twelve").mapIndexed { index, name ->
    SiteComment(
      1111L + index,
      "Reader $name",
      "02 March 2020, 17:3$index",
      "A longer comment, which runs over two lines on a phone, about chapter ${index + 2}.",
      controls = VOTE,
    )
  }
private val LAST =
  SiteComment(
    1109,
    "Reader nine",
    "02 March 2020, 18:00",
    "The last comment on the first page.",
    score = 2,
    controls = VOTE,
  )
private val POSTED =
  SiteComment(1120, "Reader two", "03 March 2020, 09:00", "A new comment", controls = EDIT)

/** The comments the gallery's page shows; the site hides the older ones until asked. */
private val FIRST =
  listOf(
    UPLOADER,
    READER_ONE,
    OWN,
    VOTED,
    ANCHOR,
    GALLERY_LINK,
    PAGE_LINK,
    SITE_LINK,
    MISSING_ANCHOR,
  ) + MIDDLE + LAST
private val ALL = listOf(UPLOADER, OLDER) + FIRST.drop(1)

/** The gallery's page with [comments]; with [more], the site offers to show the older ones. */
private fun detailPage(comments: List<SiteComment>, more: Boolean): String {
  val header =
    if (more) {
      "<a id=\"loadmore\">Load older comments</a>"
    } else {
      "<a id=\"postnewcomment\">Post New Comment</a>"
    }
  val block = "<div id=\"chd\">$header</div>" + comments.joinToString("") { it.html() }
  return FakeSite.page("gallery_detail.html").replace("<!-- comments -->", block)
}

private fun HttpRequestData.text() =
  (body as OutgoingContent.ByteArrayContent).bytes().decodeToString()

private fun HttpRequestData.form() = parseQueryString(text())

private fun HttpRequestData.isApi() = url.host == "api.e-hentai.org"

private fun HttpRequestData.isDetail() = url.encodedPath.trimEnd('/') == DETAIL_PATH

private fun HttpRequestData.isAllComments() = isDetail() && url.parameters["hc"] == "1"

/**
 * Screenshot and interaction gate for [GalleryCommentsScreen] (ADR 0009: render-only refactors keep
 * pixels and interactions): the comments, each comment's menu with its copy, block, edit, vote and
 * vote status actions, replying and editing with their results, loading the older comments, pulling
 * the list, and the links and authors a comment opens.
 *
 * The baselines were recorded before the screen's state moved to Rust. The gallery's page comes
 * from [FakeSite], parsed by the app's own engine into the detail the screen reads; each test
 * checks what the screen asks the site. The filters a test adds, the detail and the sign-in are put
 * back afterwards.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class GalleryCommentsScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  /** Whether the site has the comment a test posted. */
  private var posted = false

  /** Which of the site's answers fail, as if the connection dropped. */
  private var detailDown = false
  private var commentDown = false
  private var apiDown = false

  private val site = FakeSite { request ->
    when {
      request.isApi() -> if (apiDown) null else voteAnswer(request)
      request.isDetail() && request.method == HttpMethod.Post ->
        if (commentDown) {
          null
        } else {
          posted = true
          detailPage(FIRST, more = true)
        }
      request.isDetail() && detailDown -> null
      request.isAllComments() -> detailPage(ALL, more = false)
      request.isDetail() -> detailPage(FIRST + listOfNotNull(POSTED.takeIf { posted }), more = true)
      else -> null
    }
  }

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext())
      .around(RegisterHostActivity())
      .around(FakeImageLoader())
      .around(FixedTimeZone())
      .around(site)
      .around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  private val navigator = RecordingNavigator()

  private var signedIn = false

  /**
   * Loads the gallery the way its detail screen does, which leaves it where the comments read it.
   */
  @Before
  fun loadGallery() = runBlocking {
    signedIn = Settings.hasSignedIn.value
    Settings.hasSignedIn.value = true
    detailCache[GID] = EhEngine.getGalleryDetail("https://e-hentai.org$DETAIL_PATH")
    site.requests.clear()
  }

  @After
  fun putBack() = runBlocking {
    detailCache.remove(GID)
    Settings.hasSignedIn.value = signedIn
    // A test may have blocked a commenter; remove every filter the store holds.
    for (filter in EhFilter.filters.await().toList()) {
      val done = CompletableDeferred<Unit>()
      filter.forget { done.complete(Unit) }
      done.await()
    }
  }

  /** The API's answer to a vote: an up vote on a comment already voted up withdraws it. */
  private fun voteAnswer(request: HttpRequestData): String {
    val fields = Json.parseToJsonElement(request.text()).jsonObject
    val id = fields.getValue("comment_id").jsonPrimitive.long
    val vote = fields.getValue("comment_vote").jsonPrimitive.int
    val result = if (id == VOTED.id && vote == 1) 0 else vote
    return """{"comment_id":$id,"comment_score":6,"comment_vote":$result}"""
  }

  private fun showComments() {
    host.show { GalleryCommentsScreen(GID, navigator) }
    awaitText(READER_ONE.user)
  }

  private fun awaitIdle() {
    repeat(20) {
      composeRule.waitForIdle()
      Thread.sleep(10)
    }
  }

  private fun awaitUntil(condition: () -> Boolean) {
    val end = System.currentTimeMillis() + WAIT_MILLIS
    while (!condition()) {
      check(System.currentTimeMillis() < end) { "Timed out" }
      composeRule.waitForIdle()
      Thread.sleep(10)
    }
    awaitIdle()
  }

  private fun shows(text: String, substring: Boolean = false) =
    composeRule.onAllNodesWithText(text, substring = substring).fetchSemanticsNodes().isNotEmpty()

  private fun awaitText(text: String, substring: Boolean = false) = awaitUntil {
    shows(text, substring)
  }

  private fun string(id: Int, vararg args: Any): String = composeRule.activity.getString(id, *args)

  private fun list() = composeRule.onNode(hasScrollToIndexAction())

  /** The comments the screen holds, which it gives back to the gallery's detail. */
  private fun commentIds() = detailCache[GID]!!.comments.comments.map { it.id }

  /** The card of [comment]: the clickable node that holds its author's name. */
  private fun card(comment: SiteComment) =
    composeRule.onNode(
      hasClickAction() and hasAnyDescendant(hasText(comment.user)),
      useUnmergedTree = true,
    )

  private fun scrollTo(comment: SiteComment) {
    list().performScrollToNode(hasText(comment.user))
    awaitIdle()
  }

  /** Taps [comment]'s card, which opens its menu. */
  private fun openMenu(comment: SiteComment) {
    scrollTo(comment)
    card(comment).performClick()
    awaitText(string(R.string.copy_comment_text))
  }

  private fun choose(action: Int) {
    composeRule.onNodeWithText(string(action)).performClick()
    awaitIdle()
  }

  /** Taps the start of [comment]'s first line, which is a link. */
  private fun tapLink(comment: SiteComment) {
    scrollTo(comment)
    val card = card(comment).fetchSemanticsNode().boundsInRoot
    val name =
      composeRule
        .onNodeWithText(comment.user, useUnmergedTree = true)
        .fetchSemanticsNode()
        .boundsInRoot
    val density = composeRule.density.density
    // The text starts under the author's row, which has 8dp below it, at the row's start.
    val x = name.left - card.left + 4 * density
    val y = name.bottom - card.top + 16 * density
    card(comment).performTouchInput { click(Offset(x, y)) }
    awaitIdle()
  }

  /** The reply button: the small button in the screen's lower half that is not the send button. */
  private fun replyButtons(): List<SemanticsNode> {
    val root = composeRule.onRoot().fetchSemanticsNode().boundsInRoot
    val maxWidth = REPLY_MAX_WIDTH_DP * composeRule.density.density
    val send = sendButton().fetchSemanticsNode().id
    return composeRule
      .onAllNodes(
        SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button) and hasClickAction()
      )
      .fetchSemanticsNodes()
      .filter { it.id != send && it.boundsInRoot.top > root.height / 2 }
      .filter { it.boundsInRoot.width > 0 && it.boundsInRoot.width < maxWidth }
  }

  private fun tapReply() {
    val button = replyButtons().single()
    composeRule.onNode(SemanticsMatcher("node ${button.id}") { it.id == button.id }).performClick()
    awaitIdle()
  }

  private fun field() = composeRule.onNode(hasSetTextAction())

  private fun draft() =
    field().fetchSemanticsNode().config.getOrNull(SemanticsProperties.EditableText)?.text

  private fun sendButton() =
    composeRule.onNode(hasClickAction() and hasAnySibling(hasSetTextAction()))

  private fun send() {
    sendButton().performClick()
    awaitIdle()
  }

  private fun posts() = site.requests.filter { it.isDetail() && it.method == HttpMethod.Post }

  private fun votes() =
    site.requests.filter(HttpRequestData::isApi).map {
      val fields = Json.parseToJsonElement(it.text()).jsonObject
      fields.getValue("comment_id").jsonPrimitive.long to
        fields.getValue("comment_vote").jsonPrimitive.int
    }

  private fun moreButton() = string(R.string.click_more_comments)

  private fun tapMore() {
    list().performScrollToNode(hasText(moreButton()))
    composeRule.onNodeWithText(moreButton()).performClick()
    awaitIdle()
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactComments() {
    showComments()
    host.capture("compact_comments")
    assertEquals(1, replyButtons().size)
    assertEquals(emptyList(), site.requests)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aSignedOutUserCannotReply() {
    Settings.hasSignedIn.value = false
    showComments()
    assertEquals(emptyList(), replyButtons())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCommentMenu() {
    showComments()
    openMenu(READER_ONE)
    host.capture("compact_comment_menu")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun theAuthorCanEditTheirComment() {
    showComments()
    openMenu(OWN)
    assertTrue(shows(string(R.string.edit_comment)))
    assertFalse(shows(string(R.string.vote_up)))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aCommentVotedUpOffersToWithdrawTheVote() {
    showComments()
    openMenu(VOTED)
    assertTrue(shows(string(R.string.cancel_vote_up)))
    assertFalse(shows(string(R.string.vote_up)))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactComposer() {
    showComments()
    tapReply()
    host.capture("compact_composer")
    assertEquals(emptyList(), replyButtons())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aReplyPostsTheComment() {
    showComments()
    tapReply()
    field().performTextInput("A new comment")
    send()
    awaitText(string(R.string.comment_successfully))
    val post = posts().single().form()
    assertEquals("A new comment", post["commenttext_new"])
    assertNull(post["edit_comment"])
    assertEquals(POSTED.id, commentIds().last())
    assertEquals("", draft())
    assertEquals(1, replyButtons().size)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactEditing() {
    showComments()
    openMenu(OWN)
    choose(R.string.edit_comment)
    host.capture("compact_editing")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun anEditPostsTheChangedComment() {
    showComments()
    openMenu(OWN)
    choose(R.string.edit_comment)
    field().performTextReplacement("An edited comment")
    send()
    awaitText(string(R.string.edit_comment_successfully))
    val post = posts().single().form()
    assertEquals("An edited comment", post["commenttext_edit"])
    assertEquals("${OWN.id}", post["edit_comment"])
    assertEquals("", draft())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aFailedEditKeepsItsDraftUntilAReply() {
    commentDown = true
    showComments()
    openMenu(OWN)
    choose(R.string.edit_comment)
    field().performTextReplacement("An edited comment")
    send()
    awaitText(string(R.string.edit_comment_failed), substring = true)
    assertEquals("An edited comment", draft())
    assertEquals(1, replyButtons().size)
    // The next message waits until this one has gone.
    composeRule.mainClock.advanceTimeBy(SNACKBAR_MILLIS)
    awaitUntil { !shows(string(R.string.edit_comment_failed), substring = true) }
    tapReply()
    assertEquals("", draft())
    commentDown = false
    field().performTextInput("A new comment")
    send()
    awaitText(string(R.string.comment_successfully))
    val post = posts().last().form()
    assertEquals("A new comment", post["commenttext_new"])
    assertNull(post["edit_comment"])
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aFailedReplyKeepsItsDraft() {
    commentDown = true
    showComments()
    tapReply()
    field().performTextInput("A new comment")
    send()
    awaitText(string(R.string.comment_failed), substring = true)
    assertEquals("A new comment", draft())
    assertEquals(FIRST.map { it.id }, commentIds())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactBlockConfirm() {
    showComments()
    openMenu(READER_ONE)
    choose(R.string.block_commenter)
    awaitText(string(R.string.filter_the_commenter, READER_ONE.user))
    host.capture("compact_block_confirm")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun blockingACommenterHidesTheirComments() {
    showComments()
    openMenu(READER_ONE)
    choose(R.string.block_commenter)
    composeRule.onNodeWithText(string(android.R.string.ok)).performClick()
    awaitText(string(R.string.filter_added))
    val filters = runBlocking { EhFilter.filters.await().toList() }
    assertEquals(
      listOf(FilterMode.COMMENTER to READER_ONE.user),
      filters.map { it.mode to it.text },
    )
    assertFalse(READER_ONE.id in commentIds())
    assertFalse(shows(READER_ONE.user))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aCancelledBlockKeepsTheComments() {
    showComments()
    openMenu(READER_ONE)
    choose(R.string.block_commenter)
    composeRule.onNodeWithText(string(android.R.string.cancel)).performClick()
    awaitIdle()
    assertEquals(emptyList(), runBlocking { EhFilter.filters.await().toList() })
    assertEquals(FIRST.map { it.id }, commentIds())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactVoteStatus() {
    showComments()
    openMenu(READER_ONE)
    choose(R.string.check_vote_status)
    awaitText("Base")
    host.capture("compact_vote_status")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aVoteUpVotesThenReloadsAllComments() {
    showComments()
    openMenu(READER_ONE)
    choose(R.string.vote_up)
    awaitText(string(R.string.vote_up_successfully))
    assertEquals(listOf(READER_ONE.id to 1), votes())
    assertEquals(listOf(true, false), site.requests.map { it.isApi() })
    assertTrue(site.requests.last().isAllComments())
    assertEquals(ALL.map { it.id }, commentIds())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun withdrawingAnUpVoteSaysSo() {
    showComments()
    openMenu(VOTED)
    choose(R.string.cancel_vote_up)
    awaitText(string(R.string.cancel_vote_up_successfully))
    assertEquals(listOf(VOTED.id to 1), votes())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aVoteDownSaysSo() {
    showComments()
    openMenu(READER_ONE)
    choose(R.string.vote_down)
    awaitText(string(R.string.vote_down_successfully))
    assertEquals(listOf(READER_ONE.id to -1), votes())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aFailedVoteSaysSo() {
    apiDown = true
    showComments()
    openMenu(READER_ONE)
    choose(R.string.vote_up)
    awaitText(string(R.string.vote_failed))
    assertEquals(listOf(true), site.requests.map { it.isApi() })
    assertEquals(FIRST.map { it.id }, commentIds())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aVoteWhoseReloadFailsSaysItFailed() {
    detailDown = true
    showComments()
    openMenu(READER_ONE)
    choose(R.string.vote_up)
    awaitText(string(R.string.vote_failed))
    assertEquals(listOf(READER_ONE.id to 1), votes())
    assertTrue(site.requests.last().isAllComments())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun copyingCopiesTheCommentsText() {
    showComments()
    openMenu(READER_ONE)
    choose(R.string.copy_comment_text)
    val clipboard =
      ApplicationProvider.getApplicationContext<Application>()
        .getSystemService(ClipboardManager::class.java)
    awaitUntil { clipboard.primaryClip != null }
    assertEquals(READER_ONE.body, clipboard.primaryClip!!.getItemAt(0).text.toString())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactAllComments() {
    showComments()
    tapMore()
    awaitUntil { !shows(moreButton()) && commentIds().size == ALL.size }
    list().performScrollToIndex(0)
    awaitIdle()
    host.capture("compact_all_comments")
    assertEquals(listOf(true), site.requests.map { it.isAllComments() })
    assertEquals(ALL.map { it.id }, commentIds())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aFailedLoadOffersTheOlderCommentsAgain() {
    detailDown = true
    showComments()
    tapMore()
    awaitUntil { site.requests.isNotEmpty() && shows(moreButton()) }
    assertTrue(site.requests.single().isAllComments())
    assertEquals(FIRST.map { it.id }, commentIds())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aPullReloadsAllComments() {
    showComments()
    list().performScrollToIndex(0)
    list().performTouchInput { swipeDown() }
    awaitUntil { commentIds().size == ALL.size }
    assertTrue(site.requests.single().isAllComments())
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun tappingAnAuthorListsTheirUploads() {
    showComments()
    composeRule.onNodeWithText(READER_ONE.user).performClick()
    awaitUntil { navigator.routes.isNotEmpty() }
    val uploads = ListUrlBuilder(mode = ListUrlBuilder.MODE_UPLOADER, keyword = READER_ONE.user)
    assertEquals(listOf(uploads.asDst().route), navigator.routes)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aCommentAnchorScrollsToItsComment() {
    showComments()
    assertFalse(shows(LAST.user))
    tapLink(ANCHOR)
    awaitText(LAST.user)
    assertEquals(emptyList(), navigator.routes)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun anAnchorToAMissingCommentDoesNothing() {
    showComments()
    tapLink(MISSING_ANCHOR)
    assertEquals(emptyList(), navigator.routes)
    assertNull(
      shadowOf(ApplicationProvider.getApplicationContext<Application>()).nextStartedActivity
    )
    assertFalse(shows(string(R.string.copy_comment_text)))
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aGalleryLinkOpensTheGallery() {
    showComments()
    tapLink(GALLERY_LINK)
    awaitUntil { navigator.routes.isNotEmpty() }
    assertEquals(listOf((3_000_002L asDstWith "a1b2c3d4e5").route), navigator.routes)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aLinkToThisGallerysPageOpensTheReader() {
    showComments()
    tapLink(PAGE_LINK)
    awaitUntil { navigator.routes.isNotEmpty() }
    val page = GalleryPageUrlParser.parse(PAGE_URL)!!.page
    val reader =
      ReaderScreenDestination(ReaderScreenArgs.Gallery(detailCache[GID]!!.galleryInfo, page))
    assertEquals(listOf(reader.route), navigator.routes)
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun anotherLinkOpensTheBrowser() {
    showComments()
    tapLink(SITE_LINK)
    val app = ApplicationProvider.getApplicationContext<Application>()
    val started = shadowOf(app).nextStartedActivity
    assertEquals(SITE_URL, started?.dataString)
    assertEquals(emptyList(), navigator.routes)
  }
}
