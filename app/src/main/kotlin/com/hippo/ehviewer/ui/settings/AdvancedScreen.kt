package com.hippo.ehviewer.ui.settings

import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS
import android.provider.Settings.ACTION_APP_OPEN_BY_DEFAULT_SETTINGS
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.stringResource
import androidx.core.net.toUri
import com.ehviewer.core.i18n.R
import com.ehviewer.core.util.isAtLeastO
import com.ehviewer.core.util.launch
import com.ehviewer.core.util.logcat
import com.hippo.ehviewer.BuildConfig
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.asMutableState
import com.hippo.ehviewer.bridge.screen.AdvancedScreenEffect
import com.hippo.ehviewer.bridge.screen.AdvancedScreenEffectKind
import com.hippo.ehviewer.collectAsState
import com.hippo.ehviewer.ktor.isCronetAvailable
import com.hippo.ehviewer.ui.MainActivity
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.ui.main.NavigationIcon
import com.hippo.ehviewer.ui.showRestartDialog
import com.hippo.ehviewer.util.ReadableTime
import com.hippo.ehviewer.util.displayPath
import com.hippo.ehviewer.util.getAppLanguage
import com.hippo.ehviewer.util.getLanguages
import com.hippo.ehviewer.util.setAppLanguage
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import kotlinx.coroutines.flow.collectLatest
import me.zhanghai.compose.preference.DropdownListPreference
import moe.tarsin.snackbar
import moe.tarsin.string

@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.AdvancedScreen(navigator: DestinationsNavigator) =
  Screen(navigator) {
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior()
    fun launchSnackbar(message: String) = launch { snackbar(message) }
    val call = LocalAdvancedScreenCall.current
    val sourcesFor = LocalAdvancedSources.current
    val activity = contextOf<MainActivity>()
    val controller =
      remember(call, sourcesFor) {
        AdvancedController(
          call = call,
          sources = sourcesFor(activity),
          show = { effect, document -> launchSnackbar(message(effect, document)) },
          logFailure = { logcat("AdvancedScreen", it) },
        )
      }
    Scaffold(
      topBar = {
        TopAppBar(
          title = { Text(text = stringResource(id = R.string.settings_advanced)) },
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
        SwitchPreference(
          title = stringResource(id = R.string.settings_advanced_save_parse_error_body),
          summary = stringResource(id = R.string.settings_advanced_save_parse_error_body_summary),
          state = Settings.saveParseErrorBody.asMutableState(),
        )
        SwitchPreference(
          title = stringResource(id = R.string.settings_advanced_save_crash_log),
          summary = stringResource(id = R.string.settings_advanced_save_crash_log_summary),
          state = Settings.saveCrashLog.asMutableState(),
        )
        LauncherPreference(
          title = stringResource(id = R.string.settings_advanced_dump_logcat),
          summary = stringResource(id = R.string.settings_advanced_dump_logcat_summary),
          contract = ActivityResultContracts.CreateDocument("application/zip"),
          key = "log-" + ReadableTime.getFilenamableTime() + ".zip",
        ) { uri ->
          controller.logPicked(uri)
        }
        SimpleMenuPreferenceInt(
          title = stringResource(id = R.string.settings_advanced_read_cache_size),
          entry = com.hippo.ehviewer.R.array.read_cache_size_entries,
          entryValueRes = com.hippo.ehviewer.R.array.read_cache_size_entry_values,
          state = Settings.readCacheSize.asMutableState(),
        )
        var currentLanguage by remember { mutableStateOf(getAppLanguage()) }
        val languages = remember { getLanguages() }
        DropdownListPreference(
          value = currentLanguage,
          onValueChange = {
            setAppLanguage(it)
            currentLanguage = it
          },
          items = languages,
          title = { Text(stringResource(id = R.string.settings_advanced_app_language_title)) },
          summary = { Text(languages[currentLanguage].orEmpty()) },
        )
        if (isCronetAvailable) {
          val enableCronet = Settings.enableCronet.asMutableState()
          if (BuildConfig.DEBUG || !enableCronet.value) {
            SwitchPreference(
              title = "Enable Cronet",
              state = enableCronet,
            )
          }
          LaunchedEffect(Unit) {
            Settings.enableCronet.changesFlow().collectLatest { showRestartDialog() }
          }
        }
        if (isAtLeastO) {
          IntSliderPreference(
            maxValue = 16384,
            step = 3,
            title = stringResource(id = R.string.settings_advanced_hardware_bitmap_threshold),
            summary =
              stringResource(id = R.string.settings_advanced_hardware_bitmap_threshold_summary),
            state = Settings.hardwareBitmapThreshold.asMutableState(),
          )
        }
        SwitchPreference(
          title = stringResource(id = R.string.preload_thumb_aggressively),
          state = Settings.preloadThumbAggressively.asMutableState(),
        )
        SwitchPreference(
          title = stringResource(id = R.string.animate_items),
          summary = stringResource(id = R.string.animate_items_summary),
          state = Settings.animateItems.asMutableState(),
        )
        SwitchPreference(
          title = stringResource(id = R.string.desktop_site),
          summary = stringResource(id = R.string.desktop_site_summary),
          state = Settings.desktopSite.asMutableState(),
        )
        LauncherPreference(
          title = stringResource(id = R.string.settings_advanced_export_data),
          summary = stringResource(id = R.string.settings_advanced_export_data_summary),
          contract = ActivityResultContracts.CreateDocument("application/octet-stream"),
          key = ReadableTime.getFilenamableTime() + ".db",
        ) { uri ->
          controller.exportPicked(uri)
        }
        LauncherPreference(
          title = stringResource(id = R.string.settings_advanced_import_data),
          summary = stringResource(id = R.string.settings_advanced_import_data_summary),
          contract = ActivityResultContracts.GetContent(),
          key = "application/octet-stream",
        ) { uri ->
          controller.importPicked(uri)
        }
        val hasSignedIn by Settings.hasSignedIn.collectAsState()
        if (hasSignedIn) {
          Preference(
            title = stringResource(id = R.string.settings_advanced_backup_favorite),
            summary = stringResource(id = R.string.settings_advanced_backup_favorite_summary),
          ) {
            launch { controller.backupTapped() }
          }
        }
        Preference(title = stringResource(id = R.string.open_by_default)) {
          openByDefaultSettings()
        }
      }
    }
  }

/** The text of a message [effect]; the log dump's and the export's name their [document]. */
context(_: Context)
private fun message(effect: AdvancedScreenEffect, document: Uri?) =
  when (effect.kind) {
    AdvancedScreenEffectKind.SHOW_LOG_DUMPED ->
      string(R.string.settings_advanced_dump_logcat_to, checkNotNull(document).displayPath)
    AdvancedScreenEffectKind.SHOW_LOG_DUMP_FAILED ->
      string(R.string.settings_advanced_dump_logcat_failed)
    AdvancedScreenEffectKind.SHOW_EXPORTED ->
      string(R.string.settings_advanced_export_data_to, checkNotNull(document).displayPath)
    AdvancedScreenEffectKind.SHOW_EXPORT_FAILED ->
      string(R.string.settings_advanced_export_data_failed)
    AdvancedScreenEffectKind.SHOW_IMPORTED ->
      string(R.string.settings_advanced_import_data_successfully)
    AdvancedScreenEffectKind.SHOW_IMPORT_FAILED -> string(R.string.cant_read_the_file)
    AdvancedScreenEffectKind.SHOW_BACKUP_PROGRESS ->
      string(
        R.string.settings_advanced_backup_favorite_start,
        "(${effect.received}/${effect.total})",
      )
    AdvancedScreenEffectKind.SHOW_BACKUP_NOTHING ->
      string(R.string.settings_advanced_backup_favorite_nothing)
    AdvancedScreenEffectKind.SHOW_BACKUP_SUCCEEDED ->
      string(R.string.settings_advanced_backup_favorite_success)
    AdvancedScreenEffectKind.SHOW_BACKUP_FAILED ->
      string(R.string.settings_advanced_backup_favorite_failed)
    else -> error("Not a message: ${effect.kind}")
  }

context(ctx: Context)
private fun openByDefaultSettings() =
  with(ctx) {
    try {
      @SuppressLint("InlinedApi")
      val intent =
        Intent(
          ACTION_APP_OPEN_BY_DEFAULT_SETTINGS,
          "package:$packageName".toUri(),
        )
      startActivity(intent)
    } catch (_: ActivityNotFoundException) {
      val intent =
        Intent(
          ACTION_APPLICATION_DETAILS_SETTINGS,
          "package:$packageName".toUri(),
        )
      startActivity(intent)
    }
  }
