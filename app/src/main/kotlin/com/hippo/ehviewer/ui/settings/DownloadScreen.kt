package com.hippo.ehviewer.ui.settings

import android.content.ActivityNotFoundException
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.stringResource
import com.ehviewer.core.files.toUri
import com.ehviewer.core.i18n.R
import com.ehviewer.core.util.launch
import com.ehviewer.core.util.launchIO
import com.ehviewer.core.util.logcat
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.asMutableState
import com.hippo.ehviewer.download.downloadLocation
import com.hippo.ehviewer.spider.MIN_SPEED_LEVEL
import com.hippo.ehviewer.spider.speedLevelToSpeed
import com.hippo.ehviewer.ui.MainActivity
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.ui.main.NavigationIcon
import com.hippo.ehviewer.ui.tools.awaitConfirmationOrCancel
import com.hippo.ehviewer.ui.tools.observed
import com.hippo.ehviewer.util.displayPath
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import moe.tarsin.snackbar
import moe.tarsin.string

@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.DownloadScreen(navigator: DestinationsNavigator) =
  Screen(navigator) {
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior()
    fun launchSnackbar(message: String) = launch { snackbar(message) }
    Scaffold(
      topBar = {
        TopAppBar(
          title = { Text(text = stringResource(id = R.string.settings_download)) },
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
        var downloadLocationState by ::downloadLocation.observed
        val call = LocalDownloadScreenCall.current
        val sourcesFor = LocalDownloadLocationSources.current
        val activity = contextOf<MainActivity>()
        val controller =
          remember(call, sourcesFor) {
            DownloadLocationController(
              call = call,
              sources = sourcesFor(activity),
              location = { downloadLocationState },
              setLocation = { downloadLocationState = it },
              warn = { reset, cancelled ->
                awaitConfirmationOrCancel(
                  confirmText = R.string.pick_new_download_location,
                  dismissText =
                    if (reset) R.string.reset_download_location else android.R.string.cancel,
                  title = R.string.waring,
                  onCancelButtonClick = cancelled,
                ) {
                  Text(stringResource(id = R.string.default_download_dir_not_empty))
                }
              },
              showCannotGetLocation = {
                launchSnackbar(string(R.string.settings_download_cant_get_download_location))
              },
              logFailure = { logcat("DownloadScreen", it) },
            )
          }
        val selectDownloadDirLauncher =
          rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { treeUri ->
            launchIO { controller.treePicked(treeUri) }
          }
        Preference(
          title = stringResource(id = R.string.settings_download_download_location),
          summary = downloadLocationState.toUri().displayPath,
        ) {
          launchIO {
            controller.locationTapped {
              try {
                selectDownloadDirLauncher.launch(null)
                true
              } catch (_: ActivityNotFoundException) {
                // Best effort for devices without DocumentsUI
                false
              }
            }
          }
        }
        val mediaScan = Settings.mediaScan.asMutableState()
        SwitchPreference(
          title = stringResource(id = R.string.settings_download_media_scan),
          summary =
            if (mediaScan.value)
              stringResource(id = R.string.settings_download_media_scan_summary_on)
            else stringResource(id = R.string.settings_download_media_scan_summary_off),
          state = mediaScan,
        )
        val multiThreadDownload = Settings.multiThreadDownload.asMutableState()
        SimpleMenuPreferenceInt(
          title = stringResource(id = R.string.settings_download_concurrency),
          summary =
            stringResource(
              id = R.string.settings_download_concurrency_summary,
              multiThreadDownload.value,
            ),
          entry = com.hippo.ehviewer.R.array.multi_thread_download_entries,
          entryValueRes = com.hippo.ehviewer.R.array.multi_thread_download_entry_values,
          state = multiThreadDownload,
        )
        val downloadDelay = Settings.downloadDelay.asMutableState()
        SimpleMenuPreferenceInt(
          title = stringResource(id = R.string.settings_download_download_delay),
          summary =
            stringResource(
              id = R.string.settings_download_download_delay_summary,
              downloadDelay.value,
            ),
          entry = com.hippo.ehviewer.R.array.download_delay_entries,
          entryValueRes = com.hippo.ehviewer.R.array.download_delay_entry_values,
          state = downloadDelay,
        )
        IntSliderPreference(
          maxValue = 10,
          minValue = MIN_SPEED_LEVEL,
          title = stringResource(id = R.string.settings_download_timeout_speed),
          state = Settings.timeoutSpeed.asMutableState(),
          display = ::speedLevelToSpeed,
        )
        val preloadImage = Settings.preloadImage.asMutableState()
        SimpleMenuPreferenceInt(
          title = stringResource(id = R.string.settings_download_preload_image),
          summary =
            stringResource(
              id = R.string.settings_download_preload_image_summary,
              preloadImage.value,
            ),
          entry = com.hippo.ehviewer.R.array.preload_image_entries,
          entryValueRes = com.hippo.ehviewer.R.array.preload_image_entry_values,
          state = preloadImage,
        )
        SwitchPreference(
          title = stringResource(id = R.string.settings_download_download_origin_image),
          summary = stringResource(id = R.string.settings_download_download_origin_image_summary),
          state = Settings.downloadOriginImage.asMutableState(),
        )
        SwitchPreference(
          title = stringResource(id = R.string.settings_download_save_as_cbz),
          state = Settings.saveAsCbz.asMutableState(),
        )
        SwitchPreference(
          title = stringResource(id = R.string.settings_download_archive_metadata),
          summary = stringResource(id = R.string.settings_download_archive_metadata_summary),
          state = Settings.archiveMetadata.asMutableState(),
        )
      }
    }
  }
