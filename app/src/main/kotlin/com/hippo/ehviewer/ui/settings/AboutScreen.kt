package com.hippo.ehviewer.ui.settings

import android.content.Context
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.fromHtml
import androidx.compose.ui.unit.dp
import com.ehviewer.core.i18n.R
import com.ehviewer.core.util.launch
import com.hippo.ehviewer.BuildConfig
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.asMutableState
import com.hippo.ehviewer.bridge.screen.AboutScreenCall
import com.hippo.ehviewer.bridge.screen.nativeAboutScreen
import com.hippo.ehviewer.ui.MainActivity
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.ui.destinations.LicenseScreenDestination
import com.hippo.ehviewer.ui.main.NavigationIcon
import com.hippo.ehviewer.ui.tools.DialogState
import com.hippo.ehviewer.ui.tools.awaitConfirmationOrCancel
import com.hippo.ehviewer.updater.Release
import com.hippo.ehviewer.util.AppConfig
import com.hippo.ehviewer.util.displayString
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import moe.tarsin.navigate
import moe.tarsin.snackbar
import moe.tarsin.string

/**
 * The build facts the about screen shows: the repository, the version and its commit. Each commit
 * changes them, so the screenshot tests provide fixed ones.
 */
internal data class AboutBuildInfo(
  val repoName: String = BuildConfig.REPO_NAME,
  val versionName: String = BuildConfig.VERSION_NAME,
  val commitSha: String = BuildConfig.COMMIT_SHA,
  val commitTime: String = AppConfig.commitTime,
)

/** The build facts the about screen shows. */
internal val LocalAboutBuildInfo = staticCompositionLocalOf { AboutBuildInfo() }

private val AboutBuildInfo.repoUrl
  get() = "https://github.com/$repoName"

@Composable
@Stable
private fun versionCode(info: AboutBuildInfo) =
  "${info.versionName} (${info.commitSha})\n" +
    stringResource(R.string.settings_about_commit_time, info.commitTime)

@Composable
@Stable
private fun author() =
  AnnotatedString.fromHtml(stringResource(R.string.settings_about_author_summary).replace('$', '@'))

@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.AboutScreen(navigator: DestinationsNavigator) =
  Screen(navigator) {
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior()
    fun launchSnackbar(message: String) = launch { snackbar(message) }
    val buildInfo = LocalAboutBuildInfo.current
    val call = LocalAboutScreenCall.current
    val sourcesFor = LocalUpdateSources.current
    val activity = contextOf<MainActivity>()
    val controller =
      remember(call, sourcesFor) {
        updateController(
          call = call,
          sources = sourcesFor(activity),
          showLatest = { launchSnackbar(string(R.string.already_latest_version)) },
          showFailed = { launchSnackbar(string(R.string.update_failed, it.displayString())) },
        )
      }
    Scaffold(
      topBar = {
        TopAppBar(
          title = { Text(text = stringResource(id = R.string.settings_about)) },
          navigationIcon = { NavigationIcon() },
          scrollBehavior = scrollBehavior,
        )
      }
    ) { paddingValues ->
      Column(
        modifier =
          Modifier.nestedScroll(scrollBehavior.nestedScrollConnection)
            .verticalScroll(rememberScrollState())
            .padding(paddingValues)
      ) {
        Preference(
          title = stringResource(id = R.string.settings_about_declaration),
          summary = stringResource(id = R.string.settings_about_declaration_summary),
        )
        HtmlPreference(
          title = stringResource(id = R.string.settings_about_author),
          summary = author(),
        )
        UrlPreference(
          title = stringResource(id = R.string.settings_about_latest_release),
          url = "${buildInfo.repoUrl}/releases",
        )
        UrlPreference(
          title = stringResource(id = R.string.settings_about_source),
          url = buildInfo.repoUrl,
        )
        Preference(title = stringResource(id = R.string.license)) {
          navigate(LicenseScreenDestination)
        }
        Preference(
          title = stringResource(id = R.string.settings_about_version),
          summary = versionCode(buildInfo),
        )
        SwitchPreference(
          title = stringResource(id = R.string.backup_before_update),
          state = Settings.backupBeforeUpdate.asMutableState(),
        )
        SwitchPreference(
          title = stringResource(id = R.string.use_ci_update_channel),
          state = Settings.useCIUpdateChannel.asMutableState(),
        )
        SimpleMenuPreferenceInt(
          title = stringResource(id = R.string.auto_updates),
          entry = com.hippo.ehviewer.R.array.update_frequency,
          entryValueRes = com.hippo.ehviewer.R.array.update_frequency_values,
          state = Settings.updateIntervalDays.asMutableState(),
        )
        WorkPreference(title = stringResource(id = R.string.settings_about_check_for_updates)) {
          controller.checkTapped()
        }
      }
    }
  }

/** Shows [release] and asks whether to download it; throws a cancellation if not. */
context(_: DialogState)
private suspend fun confirmNewVersion(release: Release) =
  awaitConfirmationOrCancel(
    confirmText = R.string.download,
    title = R.string.new_version_available,
  ) {
    Column(Modifier.verticalScroll(rememberScrollState())) {
      Text(
        text = release.version,
        style = MaterialTheme.typography.headlineSmall,
      )
      Spacer(modifier = Modifier.height(16.dp))
      Text(text = release.changelog)
    }
  }

/** The update steps the about screen and the startup check run, through [sources]. */
context(_: DialogState)
private fun updateController(
  call: AboutScreenCall,
  sources: UpdateSources,
  showLatest: () -> Unit,
  showFailed: (Throwable) -> Unit,
) =
  UpdateController(
    call = call,
    sources = sources,
    confirmUpdate = { confirmNewVersion(it) },
    backupEnabled = { Settings.backupBeforeUpdate.value },
    showLatest = showLatest,
    showFailed = showFailed,
  )

/** Offers [release], which the startup check found; its failures reach the caller. */
context(context: Context, _: DialogState)
suspend fun showNewVersion(release: Release) =
  updateController(
      call = nativeAboutScreen,
      sources = AppUpdateSources(context),
      showLatest = { error("An offer shows no check result") },
      showFailed = { throw it },
    )
    .offer(release)
