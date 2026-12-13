package com.hippo.ehviewer.ui.login

import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedSecureTextField
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.dimensionResource
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import com.ehviewer.core.i18n.R
import com.ehviewer.core.ui.util.LocalWindowSizeClass
import com.ehviewer.core.ui.util.ifTrueThen
import com.ehviewer.core.ui.util.isExpanded
import com.ehviewer.core.ui.util.thenIf
import com.ehviewer.core.util.launchIO
import com.hippo.ehviewer.bridge.screen.SignInPasswordIcon
import com.hippo.ehviewer.client.EhEngine
import com.hippo.ehviewer.client.EhUrl
import com.hippo.ehviewer.client.session.sessionController
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.ui.destinations.WebViewSignInScreenDestination
import com.hippo.ehviewer.ui.openBrowser
import com.hippo.ehviewer.ui.tools.awaitConfirmationOrCancel
import com.hippo.ehviewer.util.displayString
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import moe.tarsin.navigate

@Destination<RootGraph>(start = true)
@Composable
fun AnimatedVisibilityScope.SignInScreen(navigator: DestinationsNavigator) =
  Screen(navigator) {
    val windowSizeClass = LocalWindowSizeClass.current
    val focusManager = LocalFocusManager.current
    val model = rememberSignInScreenModel()
    val view = model.view
    val username = rememberTextFieldState()
    val password = rememberTextFieldState()
    val controller =
      remember(model) {
        SignInController(
          model = model,
          launch = { launchIO(it) },
          clearFocus = focusManager::clearFocus,
          signInWithPassword = {
            val attempt = sessionController.beginSignIn()
            val signedInUsername =
              EhEngine.signIn(username.text.toString(), password.text.toString())
            postLogin(attempt, signedInUsername)
          },
          enterGuestMode = { sessionController.enterGuest() },
          awaitFailureDialog = {
            awaitConfirmationOrCancel(
              confirmText = R.string.get_it,
              title = R.string.sign_in_failed,
              showCancelButton = false,
              text = {
                Text(
                  """
                            ${it.displayString()}
                            ${stringResource(R.string.sign_in_failed_tip, stringResource(R.string.sign_in_via_webview))}
                            """
                    .trimIndent()
                )
              },
            )
          },
          browseRegistration = { openBrowser(EhUrl.URL_REGISTER) },
          navigateToWebView = { navigate(WebViewSignInScreenDestination) },
        )
      }

    fun signIn() = controller.submit(username.text.isEmpty(), password.text.isEmpty())

    fun enterGuest() = controller.enterGuest()

    @Composable
    fun UsernameAndPasswordTextField() {
      OutlinedTextField(
        state = username,
        modifier =
          Modifier.width(dimensionResource(id = com.hippo.ehviewer.R.dimen.single_max_width))
            .semantics { contentType = ContentType.Username }
            .thenIf(!view.showUsernameError) { padding(bottom = 16.dp) },
        label = { Text(stringResource(R.string.username)) },
        supportingText =
          view.showUsernameError.ifTrueThen {
            Text(stringResource(R.string.error_username_cannot_empty))
          },
        trailingIcon =
          view.showUsernameError.ifTrueThen {
            Icon(imageVector = Icons.Filled.Info, contentDescription = null)
          },
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
        lineLimits = TextFieldLineLimits.SingleLine,
        isError = view.showUsernameError,
      )
      OutlinedSecureTextField(
        state = password,
        modifier =
          Modifier.width(dimensionResource(id = com.hippo.ehviewer.R.dimen.single_max_width))
            .semantics { contentType = ContentType.Password }
            .thenIf(!view.showPasswordError) { padding(bottom = 16.dp) },
        label = { Text(stringResource(R.string.password)) },
        supportingText =
          view.showPasswordError.ifTrueThen {
            Text(stringResource(R.string.error_password_cannot_empty))
          },
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
        onKeyboardAction = { signIn() },
        trailingIcon = {
          if (view.passwordIcon == SignInPasswordIcon.ERROR_INFO) {
            Icon(imageVector = Icons.Filled.Info, contentDescription = null)
          } else {
            IconButton(
              onClick = controller::togglePasswordVisibility,
              shapes = IconButtonDefaults.shapes(),
            ) {
              val visibilityIcon =
                if (view.passwordIcon == SignInPasswordIcon.VISIBILITY) {
                  Icons.Filled.Visibility
                } else {
                  Icons.Filled.VisibilityOff
                }
              Icon(imageVector = visibilityIcon, contentDescription = null)
            }
          }
        },
        isError = view.showPasswordError,
        textObfuscationMode =
          if (view.passwordHidden) TextObfuscationMode.RevealLastTyped
          else TextObfuscationMode.Visible,
      )
    }

    Box(contentAlignment = Alignment.Center) {
      when {
        !windowSizeClass.isExpanded -> {
          Column(
            modifier =
              Modifier.fillMaxSize()
                .verticalScroll(rememberScrollState())
                .systemBarsPadding()
                .padding(dimensionResource(id = com.hippo.ehviewer.R.dimen.keyline_margin)),
            horizontalAlignment = Alignment.CenterHorizontally,
          ) {
            Image(
              painter = painterResource(id = com.hippo.ehviewer.R.drawable.ic_launcher_foreground),
              contentDescription = null,
              modifier =
                Modifier.padding(dimensionResource(id = com.hippo.ehviewer.R.dimen.keyline_margin)),
            )
            UsernameAndPasswordTextField()
            Text(
              text = stringResource(id = R.string.app_waring),
              modifier =
                Modifier.widthIn(
                    max = dimensionResource(id = com.hippo.ehviewer.R.dimen.single_max_width)
                  )
                  .padding(top = 24.dp),
              style = MaterialTheme.typography.titleMedium,
            )
            Text(
              text = stringResource(id = R.string.app_waring_2),
              modifier =
                Modifier.widthIn(
                    max = dimensionResource(id = com.hippo.ehviewer.R.dimen.single_max_width)
                  )
                  .padding(top = 12.dp),
              style = MaterialTheme.typography.titleLarge,
            )
            Spacer(
              modifier =
                Modifier.height(dimensionResource(id = com.hippo.ehviewer.R.dimen.keyline_margin))
            )
            Row(
              modifier =
                Modifier.padding(top = dimensionResource(com.hippo.ehviewer.R.dimen.keyline_margin))
            ) {
              FilledTonalButton(
                onClick = controller::openRegistration,
                shapes = ButtonDefaults.shapes(),
                modifier = Modifier.weight(1f).padding(horizontal = 4.dp),
              ) {
                Text(text = stringResource(id = R.string.register))
              }
              Button(
                onClick = ::signIn,
                shapes = ButtonDefaults.shapes(),
                modifier = Modifier.weight(1f).padding(horizontal = 4.dp),
              ) {
                Text(text = stringResource(id = R.string.sign_in))
              }
            }
            Row(
              modifier = Modifier.padding(horizontal = 4.dp),
              horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
              TextButton(
                onClick = controller::openWebView,
                shapes = ButtonDefaults.shapes(),
                modifier = Modifier.weight(1f),
              ) {
                Text(
                  text =
                    buildAnnotatedString {
                      withStyle(style = SpanStyle(textDecoration = TextDecoration.Underline)) {
                        append(stringResource(id = R.string.sign_in_via_webview))
                      }
                    }
                )
              }
              TextButton(
                onClick = ::enterGuest,
                shapes = ButtonDefaults.shapes(),
                modifier = Modifier.weight(1f),
              ) {
                Text(
                  text =
                    buildAnnotatedString {
                      withStyle(style = SpanStyle(textDecoration = TextDecoration.Underline)) {
                        append(stringResource(id = R.string.guest_mode))
                      }
                    }
                )
              }
            }
          }
        }
        else -> {
          Row(
            modifier =
              Modifier.fillMaxSize()
                .verticalScroll(rememberScrollState())
                .systemBarsPadding()
                .padding(dimensionResource(id = com.hippo.ehviewer.R.dimen.keyline_margin)),
            verticalAlignment = Alignment.CenterVertically,
          ) {
            Column(
              modifier =
                Modifier.width(
                    dimensionResource(
                      id = com.hippo.ehviewer.R.dimen.signinscreen_landscape_caption_frame_width
                    )
                  )
                  .padding(dimensionResource(id = com.hippo.ehviewer.R.dimen.keyline_margin)),
              horizontalAlignment = Alignment.CenterHorizontally,
            ) {
              Image(
                painter =
                  painterResource(id = com.hippo.ehviewer.R.drawable.ic_launcher_foreground),
                contentDescription = null,
                alignment = Alignment.Center,
                modifier =
                  Modifier.padding(
                    dimensionResource(id = com.hippo.ehviewer.R.dimen.keyline_margin)
                  ),
              )
              Text(
                text = stringResource(id = R.string.app_waring),
                modifier = Modifier.widthIn(max = 360.dp),
                style = MaterialTheme.typography.titleMedium,
              )
              Text(
                text = stringResource(id = R.string.app_waring_2),
                modifier = Modifier.widthIn(max = 360.dp),
                style = MaterialTheme.typography.titleLarge,
              )
            }
            Column(
              modifier = Modifier.fillMaxWidth(),
              horizontalAlignment = Alignment.CenterHorizontally,
            ) {
              UsernameAndPasswordTextField()
              Spacer(modifier = Modifier.height(8.dp))
              Row(horizontalArrangement = Arrangement.Center) {
                Button(
                  onClick = ::signIn,
                  shapes = ButtonDefaults.shapes(),
                  modifier = Modifier.padding(horizontal = 4.dp).width(128.dp),
                ) {
                  Text(text = stringResource(id = R.string.sign_in))
                }
                FilledTonalButton(
                  onClick = controller::openRegistration,
                  shapes = ButtonDefaults.shapes(),
                  modifier = Modifier.padding(horizontal = 4.dp).width(128.dp),
                ) {
                  Text(text = stringResource(id = R.string.register))
                }
              }
              Spacer(modifier = Modifier.height(8.dp))
              Row(horizontalArrangement = Arrangement.Center) {
                TextButton(
                  onClick = controller::openWebView,
                  shapes = ButtonDefaults.shapes(),
                  modifier = Modifier.padding(horizontal = 4.dp).width(128.dp),
                ) {
                  Text(
                    text =
                      buildAnnotatedString {
                        withStyle(style = SpanStyle(textDecoration = TextDecoration.Underline)) {
                          append(stringResource(id = R.string.sign_in_via_webview))
                        }
                      }
                  )
                }
                TextButton(
                  onClick = ::enterGuest,
                  shapes = ButtonDefaults.shapes(),
                  modifier = Modifier.padding(horizontal = 4.dp).width(128.dp),
                ) {
                  Text(
                    text =
                      buildAnnotatedString {
                        withStyle(style = SpanStyle(textDecoration = TextDecoration.Underline)) {
                          append(stringResource(id = R.string.guest_mode))
                        }
                      }
                  )
                }
              }
            }
          }
        }
      }
      if (view.progressIndicatorVisible) {
        CircularWavyProgressIndicator()
      }
    }
  }
