/*
 * Copyright 2022 Tarsin Norbin
 *
 * This file is part of EhViewer
 *
 * EhViewer is free software: you can redistribute it and/or
 * modify it under the terms of the GNU General Public License as
 * published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 *
 * EhViewer is distributed in the hope that it will be useful, but
 * WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY
 * or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License along with EhViewer.
 * If not, see <https://www.gnu.org/licenses/>.
 */

package com.hippo.ehviewer.ui

import android.content.Context
import androidx.biometric.AuthenticationRequest.Biometric
import androidx.biometric.AuthenticationRequest.Companion.biometricRequest
import androidx.biometric.AuthenticationResult
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricManager.Authenticators.DEVICE_CREDENTIAL
import androidx.biometric.compose.rememberAuthenticationLauncher
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.collectAsState

context(ctx: Context)
fun isAuthenticationSupported(): Boolean {
  val authenticators = BiometricManager.Authenticators.BIOMETRIC_WEAK or DEVICE_CREDENTIAL
  return BiometricManager.from(ctx).canAuthenticate(authenticators) ==
    BiometricManager.BIOMETRIC_SUCCESS
}

/**
 * The app lock, which covers the app until the user authenticates. Rust owns its state
 * (`eh_domain::screen::security`); this function reports the lifecycle, the window's focus and the
 * authentication's result, and runs the authentication and the error report Rust asks for.
 */
@Composable
fun SecurityScreen(onError: () -> Unit, modifier: Modifier) {
  val security by Settings.security.collectAsState()
  val securityDelay by Settings.securityDelay.collectAsState()
  val call = LocalSecurityScreenCall.current
  val model = remember { SecurityScreenModel.start(call, security, System.nanoTime()) }
  val title = stringResource(R.string.settings_privacy_require_unlock)
  // Each composition's controller runs with that composition's title, launcher and onError, the
  // values the original's closures captured.
  lateinit var controller: SecurityController
  val launcher = rememberAuthenticationLauncher { result ->
    controller.authenticationFinished(result is AuthenticationResult.Success)
  }
  controller =
    SecurityController(
      model = model,
      now = System::nanoTime,
      launchAuthentication = {
        launcher.launch(biometricRequest(title, Biometric.Fallback.DeviceCredential) {})
      },
      reportError = onError,
    )

  LifecycleResumeEffect(Unit) {
    controller.resumed(security, securityDelay)
    onPauseOrDispose { controller.paused() }
  }

  if (model.view.locked) {
    val windowInfo = LocalWindowInfo.current
    LaunchedEffect(windowInfo) {
      snapshotFlow { windowInfo.isWindowFocused }
        .collect {
          if (it) controller.windowFocused()
        }
    }
    Surface(modifier = modifier.fillMaxSize()) {}
  }
}
