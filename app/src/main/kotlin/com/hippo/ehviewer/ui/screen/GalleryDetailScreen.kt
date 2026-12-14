package com.hippo.ehviewer.ui.screen

import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.collection.SieveCache
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.NewLabel
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Share
import androidx.compose.material3.AppBarRow
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MediumFlexibleTopAppBar
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.lifecycle.viewModelScope
import com.ehviewer.core.data.model.findBaseInfo
import com.ehviewer.core.files.delete
import com.ehviewer.core.files.toOkioPath
import com.ehviewer.core.i18n.R
import com.ehviewer.core.model.BaseGalleryInfo
import com.ehviewer.core.model.GalleryDetail
import com.ehviewer.core.model.GalleryInfo
import com.ehviewer.core.model.GalleryTagGroup
import com.ehviewer.core.ui.util.LocalWindowSizeClass
import com.ehviewer.core.ui.util.isExpanded
import com.ehviewer.core.ui.util.launchInVM
import com.ehviewer.core.ui.util.rememberInVM
import com.ehviewer.core.util.launchIO
import com.ehviewer.core.util.logcat
import com.ehviewer.core.util.withIOContext
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.client.EhEngine
import com.hippo.ehviewer.client.EhUrl
import com.hippo.ehviewer.client.EhUtils
import com.hippo.ehviewer.client.data.fillInfo
import com.hippo.ehviewer.coil.justDownload
import com.hippo.ehviewer.download.DownloadManager
import com.hippo.ehviewer.ktbuilder.executeIn
import com.hippo.ehviewer.ktbuilder.imageRequest
import com.hippo.ehviewer.spider.SpiderDen
import com.hippo.ehviewer.ui.MainActivity
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.ui.main.GalleryDetailErrorTip
import com.hippo.ehviewer.ui.main.NavigationIcon
import com.hippo.ehviewer.ui.navToReader
import com.hippo.ehviewer.ui.openBrowser
import com.hippo.ehviewer.ui.tools.DialogState
import com.hippo.ehviewer.ui.tools.awaitConfirmationOrCancel
import com.hippo.ehviewer.ui.tools.awaitSelectTags
import com.hippo.ehviewer.util.AppHelper
import com.hippo.ehviewer.util.awaitActivityResult
import com.hippo.ehviewer.util.bgWork
import com.hippo.ehviewer.util.displayString
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import kotlinx.coroutines.CoroutineScope
import kotlinx.serialization.Serializable
import moe.tarsin.snackbar
import moe.tarsin.tip
import okio.Path

typealias VoteTag = suspend GalleryDetail.(String, Int) -> Unit

val detailCache = SieveCache<Long, GalleryDetail>(25)

@Serializable sealed interface GalleryDetailScreenArgs

@Serializable data class GalleryInfoArgs(val galleryInfo: BaseGalleryInfo) : GalleryDetailScreenArgs

@Serializable
data class TokenArgs(
  val gid: Long,
  val token: String,
  val page: Int = 0,
) : GalleryDetailScreenArgs

@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.GalleryDetailScreen(
  args: GalleryDetailScreenArgs,
  navigator: DestinationsNavigator,
) =
  Screen(navigator) {
    val (gid, token) =
      remember(args) {
        when (args) {
          is GalleryInfoArgs -> with(args.galleryInfo) { gid to token }
          is TokenArgs -> args.gid to args.token
        }
      }
    val galleryDetailUrl = remember(gid, token) { EhUrl.getGalleryDetailUrl(gid, token) }
    contextOf<MainActivity>().ProvideAssistContent(galleryDetailUrl)

    val galleryInfoState = rememberInVM {
      val casted = args as? GalleryInfoArgs
      mutableStateOf<GalleryInfo?>(casted?.galleryInfo)
    }
    val galleryInfo by galleryInfoState

    val getDetailErrorState = rememberSaveable { mutableStateOf("") }
    val getDetailError by getDetailErrorState
    val scrollBehavior = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()

    val activity = contextOf<MainActivity>()
    val snackbars = contextOf<SnackbarHostState>()
    val dialogs = contextOf<DialogState>()
    val destinations = contextOf<DestinationsNavigator>()
    val flow =
      remember(galleryInfoState, getDetailErrorState, galleryDetailUrl) {
        GalleryDetailFlow(
          GalleryDetailScreenSteps(
            activity = activity,
            snackbars = snackbars,
            dialogs = dialogs,
            navigator = destinations,
            info = galleryInfoState,
            error = getDetailErrorState,
            gid = gid,
            token = token,
            url = galleryDetailUrl,
          )
        )
      }

    (galleryInfo as? GalleryDetail)?.apply {
      rememberInVM(this) { flow.detailShown(this@apply, viewModelScope) }
    }

    val shown = galleryInfo is GalleryDetail
    val failed = getDetailError.isNotBlank()
    LaunchedEffect(shown, failed) { flow.load(shown, failed) }

    val voteTag: VoteTag = { tag, vote -> flow.vote(this, tag, vote) }

    val addTag = stringResource(id = R.string.action_add_tag)
    val refresh = stringResource(id = R.string.refresh)
    val clearCache = stringResource(id = R.string.clear_image_cache)
    val openInBrowser = stringResource(id = R.string.open_in_other_app)
    val exportArchive = stringResource(id = R.string.export_as_archive)
    val windowSizeClass = LocalWindowSizeClass.current
    Scaffold(
      topBar = {
        MediumFlexibleTopAppBar(
          title = {
            galleryInfo?.let {
              Text(
                text = EhUtils.getSuitableTitle(it),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
              )
            }
          },
          navigationIcon = { NavigationIcon() },
          scrollBehavior = scrollBehavior,
          actions = {
            AppBarRow(
              overflowIndicator = {
                IconButton(onClick = { it.show() }, shapes = IconButtonDefaults.shapes()) {
                  Icon(imageVector = Icons.Default.MoreVert, contentDescription = null)
                }
              },
              maxItemCount = if (windowSizeClass.isExpanded) 4 else 2,
            ) {
              clickableItem(
                onClick = { flow.share() },
                icon = {
                  Icon(imageVector = Icons.Default.Share, contentDescription = null)
                },
                label = "",
              )
              clickableItem(
                onClick = {
                  val detail = galleryInfo as? GalleryDetail
                  launchIO { flow.addTag(detail) }
                },
                icon = {
                  Icon(imageVector = Icons.Default.NewLabel, contentDescription = null)
                },
                label = addTag,
              )
              clickableItem(
                onClick = { flow.refresh() },
                icon = {
                  Icon(imageVector = Icons.Default.Refresh, contentDescription = null)
                },
                label = refresh,
              )
              clickableItem(
                onClick = {
                  val detail = galleryInfo as? GalleryDetail
                  launchIO { flow.clearCache(detail) }
                },
                icon = {},
                label = clearCache,
              )
              clickableItem(
                onClick = { flow.openBrowser() },
                icon = {},
                label = openInBrowser,
              )
              clickableItem(
                onClick = { launchIO { flow.export() } },
                icon = {},
                label = exportArchive,
              )
            }
          },
        )
      }
    ) {
      val gi = galleryInfo
      if (gi != null) {
        val page = (args as? TokenArgs)?.page ?: 0
        launchInVM { flow.contentShown(gi, page) }
        GalleryDetailContent(
          galleryInfo = gi,
          contentPadding = it,
          getDetailError = getDetailError,
          onRetry = { flow.retry() },
          voteTag = voteTag,
          modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
        )
      } else if (getDetailError.isNotBlank()) {
        GalleryDetailErrorTip(error = getDetailError, onClick = { flow.retry() })
      } else {
        Box(
          modifier = Modifier.fillMaxSize(),
          contentAlignment = Alignment.Center,
        ) {
          CircularWavyProgressIndicator()
        }
      }
    }
  }

/** What the gallery detail screen's load and toolbar run on Android, as the original did. */
private class GalleryDetailScreenSteps(
  private val activity: MainActivity,
  private val snackbars: SnackbarHostState,
  private val dialogs: DialogState,
  private val navigator: DestinationsNavigator,
  private val info: MutableState<GalleryInfo?>,
  private val error: MutableState<String>,
  private val gid: Long,
  private val token: String,
  private val url: String,
) : GalleryDetailSteps {
  override fun cachedDetail() = detailCache[gid]

  override suspend fun fetchDetail() = withIOContext { EhEngine.getGalleryDetail(url) }

  override fun cacheDetail(detail: GalleryDetail) {
    detailCache[detail.gid] = detail
  }

  override suspend fun recordHistory(info: GalleryInfo) {
    EhDB.putHistoryInfo(info)
  }

  override val shownInfo
    get() = info.value

  override fun showDetail(detail: GalleryDetail) {
    info.value = detail
  }

  override fun showError(error: Throwable) {
    this.error.value = error.displayString()
  }

  override fun clearError() {
    error.value = ""
  }

  override val preloadsPreviews
    get() = Settings.preloadThumbAggressively.value

  override fun preloadPreviews(detail: GalleryDetail, scope: CoroutineScope) {
    with(activity) {
      detail.previewList.forEach { imageRequest(it) { justDownload() }.executeIn(scope) }
    }
  }

  override fun shareLink() {
    AppHelper.share(activity, url)
  }

  override fun rememberLink() {
    // In case the link is copied to the clipboard
    Settings.clipboardTextHashCode = url.hashCode()
  }

  override suspend fun saySignInFirst() {
    with(snackbars) { snackbar(activity.getString(R.string.sign_in_first)) }
  }

  override suspend fun askTags() = with(activity) { with(dialogs) { awaitSelectTags() } }

  override suspend fun voteTags(detail: GalleryDetail, tags: String, vote: Int) =
    EhEngine.voteTag(detail.apiUid, detail.apiKey, gid, token, tags, vote)

  override suspend fun withTags(detail: GalleryDetail, tags: List<GalleryTagGroup>) =
    detail.copy(tagGroups = tags).apply { fillInfo() }

  override fun sayVoted() {
    with(activity) { tip(R.string.tag_vote_successfully) }
  }

  override fun sayVoteFailed(error: Throwable) {
    with(activity) { tip(error.displayString()) }
  }

  override fun forgetCached() {
    detailCache.remove(gid)
  }

  override fun showListed() {
    info.value = info.value?.findBaseInfo()
  }

  override suspend fun confirmClear() {
    with(dialogs) {
      awaitConfirmationOrCancel(
        confirmText = R.string.clear_all,
        title = R.string.clear_image_cache,
      ) {
        Text(text = stringResource(id = R.string.clear_image_cache_confirm))
      }
    }
  }

  override fun clearCache(detail: GalleryDetail) {
    SpiderDen(detail).clearCache()
  }

  override suspend fun sayCleared() {
    with(snackbars) { snackbar(activity.getString(R.string.image_cache_cleared)) }
  }

  override fun openBrowser() {
    with(activity) { openBrowser(url) }
  }

  override fun download() = DownloadManager.getDownloadInfo(gid)

  override suspend fun sayDownloadFirst() {
    with(dialogs) {
      awaitConfirmationOrCancel(
        showCancelButton = false,
        text = { Text(text = stringResource(id = R.string.download_gallery_first)) },
      )
    }
  }

  override fun exportedInfo() = info.value!!

  override suspend fun askDocument(info: GalleryInfo) =
    with(activity) {
        awaitActivityResult(
          CreateDocument("application/vnd.comicbook+zip"),
          EhUtils.getSuitableTitle(info) + ".cbz",
        )
      }
      ?.toOkioPath()

  override suspend fun exportArchive(info: GalleryInfo, dirname: String, document: Path) =
    runCatching {
      with(dialogs) {
        bgWork {
          withIOContext {
            SpiderDen(info, dirname).exportAsCbz(document)
          }
        }
      }
    }
    .onFailure { logcat(it) }
    .isFailure

  override fun deleteDocument(document: Path) {
    document.delete()
  }

  override suspend fun sayExported() {
    with(snackbars) { snackbar(message = activity.getString(R.string.export_as_archive_success)) }
  }

  override suspend fun sayExportFailed() {
    with(snackbars) { snackbar(message = activity.getString(R.string.export_as_archive_failed)) }
  }

  override suspend fun offerReadFrom(page: Int) =
    with(snackbars) {
      snackbar(
        activity.getString(R.string.read_from, page),
        activity.getString(R.string.read),
        true,
      )
    } == SnackbarResult.ActionPerformed

  override fun openReader(info: GalleryInfo, page: Int) {
    with(navigator) { navToReader(info.findBaseInfo(), page) }
  }
}
