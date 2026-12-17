package moe.tarsin.ehviewer.rust.ui.login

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
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Info
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.graphics.vector.rememberVectorPainter
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import uniffi.ehviewer.PasswordIcon
import uniffi.ehviewer.SignInSnapshot

/** The test tag of the username field. */
const val USERNAME_TAG = "sign-in-username"

/** The test tag of the password field. */
const val PASSWORD_TAG = "sign-in-password"

/** The test tag of the password's visibility button. */
const val VISIBILITY_TAG = "sign-in-visibility"

/** The test tag of the spinner. */
const val SPINNER_TAG = "sign-in-spinner"

/** The test tag of the failure dialog's button. */
const val FAILURE_CONFIRM_TAG = "sign-in-failure-confirm"

/** The window width from which the screen splits into a caption and a form. */
private val ExpandedWidth = 840.dp

/** The smallest window side from which the larger dimensions apply. */
private val WideSide = 600.dp

/** The width of the buttons of the expanded form. */
private val ExpandedButtonWidth = 128.dp

/** The width of the expanded screen's caption frame. */
private val CaptionWidth = 480.dp

/** The widest the caption's notice grows in the expanded screen. */
private val CaptionTextWidth = 360.dp

/** The screen's measures: the margin around the content and the width of the fields. */
private class Measures(val keyline: Dp, val fieldWidth: Dp, val expanded: Boolean)

@Composable
private fun measures(): Measures {
  val size = LocalWindowInfo.current.containerSize
  val density = LocalDensity.current
  val (width, height) = with(density) { size.width.toDp() to size.height.toDp() }
  val wide = minOf(width, height) >= WideSide
  return Measures(
    keyline = if (wide) 24.dp else 16.dp,
    fieldWidth = if (wide) 480.dp else 260.dp,
    expanded = width >= ExpandedWidth,
  )
}

/**
 * The sign-in screen: the logo, the two fields, the notice and the four buttons, in a column on a
 * compact or medium window and in a caption beside a form on an expanded one. The form's flags,
 * texts and dialog are Rust's [session] snapshot; the fields' text is sent to Rust as it changes.
 */
@Composable
fun SignInScreen(session: SignInSession, modifier: Modifier = Modifier) {
  val snapshot by session.snapshots.collectAsState(remember(session) { session.read() })
  val view = snapshot ?: return
  val focus = LocalFocusManager.current
  LaunchedEffect(view.focusClears) { focus.clearFocus() }
  val username = rememberTextFieldState()
  val password = rememberTextFieldState()
  val measures = measures()
  val submit = {
    session.setUsername(username.text.toString())
    session.setPassword(password.text.toString())
    session.submit()
  }
  Box(modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
    if (measures.expanded) {
      ExpandedForm(view, session, username, password, measures, submit)
    } else {
      ColumnForm(view, session, username, password, measures, submit)
    }
    if (view.progressVisible) CircularWavyProgressIndicator(Modifier.testTag(SPINNER_TAG))
  }
  view.dialog?.let { dialog ->
    AlertDialog(
      onDismissRequest = session::dismissFailure,
      confirmButton = {
        TextButton(
          onClick = session::dismissFailure,
          modifier = Modifier.testTag(FAILURE_CONFIRM_TAG),
          shapes = ButtonDefaults.shapes(),
        ) {
          Text(dialog.confirm)
        }
      },
      title = { Text(dialog.title) },
      text = { Text(dialog.message) },
    )
  }
}

@Composable
private fun ColumnForm(
  view: SignInSnapshot,
  session: SignInSession,
  username: TextFieldState,
  password: TextFieldState,
  measures: Measures,
  submit: () -> Unit,
) {
  Column(
    Modifier.fillMaxSize()
      .verticalScroll(rememberScrollState())
      .systemBarsPadding()
      .padding(measures.keyline),
    horizontalAlignment = Alignment.CenterHorizontally,
  ) {
    Image(
      rememberVectorPainter(EhLogo),
      contentDescription = null,
      Modifier.padding(measures.keyline),
    )
    Fields(view, session, username, password, measures, submit)
    Text(
      view.texts.warning,
      Modifier.widthIn(max = measures.fieldWidth).padding(top = 24.dp),
      style = MaterialTheme.typography.titleMedium,
    )
    Text(
      view.texts.warningSecond,
      Modifier.widthIn(max = measures.fieldWidth).padding(top = 12.dp),
      style = MaterialTheme.typography.titleLarge,
    )
    Spacer(Modifier.height(measures.keyline))
    Row(Modifier.padding(top = measures.keyline)) {
      FilledTonalButton(
        onClick = session::openRegistration,
        modifier = Modifier.weight(1f).padding(horizontal = 4.dp),
        shapes = ButtonDefaults.shapes(),
      ) {
        Text(view.texts.registration)
      }
      Button(
        onClick = submit,
        modifier = Modifier.weight(1f).padding(horizontal = 4.dp),
        shapes = ButtonDefaults.shapes(),
      ) {
        Text(view.texts.signIn)
      }
    }
    Row(Modifier.padding(horizontal = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
      LinkButton(view.texts.webView, session::openWebView, Modifier.weight(1f))
      LinkButton(view.texts.guest, session::enterGuest, Modifier.weight(1f))
    }
  }
}

@Composable
private fun ExpandedForm(
  view: SignInSnapshot,
  session: SignInSession,
  username: TextFieldState,
  password: TextFieldState,
  measures: Measures,
  submit: () -> Unit,
) {
  Row(
    Modifier.fillMaxSize()
      .verticalScroll(rememberScrollState())
      .systemBarsPadding()
      .padding(measures.keyline),
    verticalAlignment = Alignment.CenterVertically,
  ) {
    Column(
      Modifier.width(CaptionWidth).padding(measures.keyline),
      horizontalAlignment = Alignment.CenterHorizontally,
    ) {
      Image(
        rememberVectorPainter(EhLogo),
        contentDescription = null,
        Modifier.padding(measures.keyline),
        alignment = Alignment.Center,
      )
      Text(
        view.texts.warning,
        Modifier.widthIn(max = CaptionTextWidth),
        style = MaterialTheme.typography.titleMedium,
      )
      Text(
        view.texts.warningSecond,
        Modifier.widthIn(max = CaptionTextWidth),
        style = MaterialTheme.typography.titleLarge,
      )
    }
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
      Fields(view, session, username, password, measures, submit)
      Spacer(Modifier.height(8.dp))
      Row(horizontalArrangement = Arrangement.Center) {
        Button(
          onClick = submit,
          modifier = Modifier.padding(horizontal = 4.dp).width(ExpandedButtonWidth),
          shapes = ButtonDefaults.shapes(),
        ) {
          Text(view.texts.signIn)
        }
        FilledTonalButton(
          onClick = session::openRegistration,
          modifier = Modifier.padding(horizontal = 4.dp).width(ExpandedButtonWidth),
          shapes = ButtonDefaults.shapes(),
        ) {
          Text(view.texts.registration)
        }
      }
      Spacer(Modifier.height(8.dp))
      Row(horizontalArrangement = Arrangement.Center) {
        LinkButton(
          view.texts.webView,
          session::openWebView,
          Modifier.padding(horizontal = 4.dp).width(ExpandedButtonWidth),
        )
        LinkButton(
          view.texts.guest,
          session::enterGuest,
          Modifier.padding(horizontal = 4.dp).width(ExpandedButtonWidth),
        )
      }
    }
  }
}

/** A text button whose label is underlined. */
@Composable
private fun LinkButton(text: String, onClick: () -> Unit, modifier: Modifier) {
  TextButton(onClick = onClick, modifier = modifier, shapes = ButtonDefaults.shapes()) {
    Text(
      buildAnnotatedString {
        withStyle(SpanStyle(textDecoration = TextDecoration.Underline)) { append(text) }
      }
    )
  }
}

/** The username and password fields, one after the other in the caller's layout. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Fields(
  view: SignInSnapshot,
  session: SignInSession,
  username: TextFieldState,
  password: TextFieldState,
  measures: Measures,
  submit: () -> Unit,
) {
  OutlinedTextField(
    state = username,
    modifier =
      Modifier.width(measures.fieldWidth)
        .testTag(USERNAME_TAG)
        .semantics { contentType = ContentType.Username }
        .then(if (view.showUsernameError) Modifier else Modifier.padding(bottom = 16.dp)),
    label = { Text(view.texts.username) },
    supportingText = if (view.showUsernameError) ({ Text(view.texts.usernameError) }) else null,
    trailingIcon =
      if (view.showUsernameError) ({ Icon(Icons.Filled.Info, contentDescription = null) })
      else null,
    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
    lineLimits = TextFieldLineLimits.SingleLine,
    isError = view.showUsernameError,
  )
  OutlinedSecureTextField(
    state = password,
    modifier =
      Modifier.width(measures.fieldWidth)
        .testTag(PASSWORD_TAG)
        .semantics { contentType = ContentType.Password }
        .then(if (view.showPasswordError) Modifier else Modifier.padding(bottom = 16.dp)),
    label = { Text(view.texts.password) },
    supportingText = if (view.showPasswordError) ({ Text(view.texts.passwordError) }) else null,
    keyboardOptions =
      KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
    onKeyboardAction = { submit() },
    trailingIcon = {
      if (view.passwordIcon == PasswordIcon.ERROR_INFO) {
        Icon(Icons.Filled.Info, contentDescription = null)
      } else {
        IconButton(
          onClick = session::togglePasswordVisibility,
          modifier = Modifier.testTag(VISIBILITY_TAG),
          shapes = IconButtonDefaults.shapes(),
        ) {
          Icon(
            if (view.passwordIcon == PasswordIcon.VISIBILITY) EhIcons.Visibility
            else EhIcons.VisibilityOff,
            contentDescription = null,
          )
        }
      }
    },
    isError = view.showPasswordError,
    textObfuscationMode =
      if (view.passwordHidden) TextObfuscationMode.RevealLastTyped else TextObfuscationMode.Visible,
  )
}
