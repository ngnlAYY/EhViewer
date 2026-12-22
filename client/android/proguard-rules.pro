# Rules for the release build's R8. The classes named here are reached by name at run time, which R8
# cannot see; `verifyReleaseApk` fails when a class the Rust sources name is missing from the DEX.

-keepattributes RuntimeVisibleAnnotations,InnerClasses,EnclosingMethod,Signature

# The line numbers in the crash logs the application saves.
-keepattributes LineNumberTable

# The application's platform classes: Rust loads them by name and registers their native methods.
-keep class moe.tarsin.ehviewer.rust.* { *; }

# The generated bindings and JNA, which reflects on structures, fields and callbacks.
-keep class uniffi.** { *; }
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-dontwarn java.awt.**

# The TLS verifier component, called by the rustls-platform-verifier crate.
-keep class org.rustls.platformverifier.** { *; }

# AndroidX classes and members that rust/crates/ehviewer-android reaches over JNI.
-keep class androidx.activity.result.ActivityResultCallback { *; }
-keep class androidx.activity.result.ActivityResultLauncher { *; }
-keep class androidx.activity.result.ActivityResultRegistry { *; }
-keep class androidx.activity.result.PickVisualMediaRequest { *; }
-keep class androidx.activity.result.PickVisualMediaRequest$Builder { *; }
-keep class androidx.activity.result.contract.ActivityResultContract { *; }
-keep class androidx.activity.result.contract.ActivityResultContracts$CreateDocument { *; }
-keep class androidx.activity.result.contract.ActivityResultContracts$GetContent { *; }
-keep class androidx.activity.result.contract.ActivityResultContracts$OpenDocumentTree { *; }
-keep class androidx.activity.result.contract.ActivityResultContracts$PickVisualMedia { *; }
-keep class androidx.activity.result.contract.ActivityResultContracts$PickVisualMedia$ImageOnly { *; }
-keep class androidx.activity.result.contract.ActivityResultContracts$PickVisualMedia$VisualMediaType { *; }
-keep class androidx.activity.result.contract.ActivityResultContracts$RequestPermission { *; }
-keep class androidx.appcompat.app.AppCompatDelegate { *; }
-keep class androidx.biometric.BiometricManager { *; }
-keep class androidx.biometric.BiometricPrompt { *; }
-keep class androidx.biometric.BiometricPrompt$AuthenticationCallback { *; }
-keep class androidx.biometric.BiometricPrompt$PromptInfo { *; }
-keep class androidx.biometric.BiometricPrompt$PromptInfo$Builder { *; }
-keep class androidx.browser.customtabs.CustomTabsIntent { *; }
-keep class androidx.browser.customtabs.CustomTabsIntent$Builder { *; }
-keep class androidx.core.app.NotificationChannelCompat { *; }
-keep class androidx.core.app.NotificationChannelCompat$Builder { *; }
-keep class androidx.core.app.NotificationCompat$BigTextStyle { *; }
-keep class androidx.core.app.NotificationCompat$Builder { *; }
-keep class androidx.core.app.NotificationCompat$InboxStyle { *; }
-keep class androidx.core.app.NotificationCompat$Style { *; }
-keep class androidx.core.app.NotificationManagerCompat { *; }
-keep class androidx.core.app.PendingIntentCompat { *; }
-keep class androidx.core.content.ContextCompat { *; }
-keep class androidx.core.content.FileProvider { *; }
-keep class androidx.core.os.LocaleListCompat { *; }
-keep class androidx.core.text.HtmlCompat { *; }
-keep class androidx.core.view.ViewCompat { *; }
-keep class androidx.core.view.WindowCompat { *; }
-keep class androidx.core.view.WindowInsetsCompat { *; }
-keep class androidx.core.view.WindowInsetsCompat$Type { *; }
-keep class androidx.core.view.WindowInsetsControllerCompat { *; }
-keep class androidx.fragment.app.FragmentActivity { *; }
-keep class androidx.webkit.WebViewCompat { *; }
-keep class androidx.work.Constraints { *; }
-keep class androidx.work.Constraints$Builder { *; }
-keep class androidx.work.ExistingPeriodicWorkPolicy { *; }
-keep class androidx.work.NetworkType { *; }
-keep class androidx.work.Operation { *; }
-keep class androidx.work.PeriodicWorkRequest { *; }
-keep class androidx.work.PeriodicWorkRequest$Builder { *; }
-keep class androidx.work.WorkManager { *; }
-keep class androidx.work.WorkRequest { *; }
-keep class androidx.work.WorkRequest$Builder { *; }
# Called on the activity, whose class declares none of it.
-keep class androidx.activity.ComponentActivity {
  public androidx.activity.result.ActivityResultRegistry getActivityResultRegistry();
}
