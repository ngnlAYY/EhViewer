package com.hippo.ehviewer.ktor

import android.os.Build
import androidx.annotation.RequiresExtension
import com.ehviewer.core.util.isAtLeastSExtension7

@RequiresExtension(extension = Build.VERSION_CODES.S, version = 7)
fun CronetConfig.configureClient() {
  config = {
    setEnableBrotli(true)
    // HttpEngine enables QUIC by default.
    setEnableQuic(false)
  }
}

val isCronetAvailable: Boolean
  get() = isAtLeastSExtension7 && !isDeviceBlocked

// https://github.com/FooIbar/EhViewer/issues/1826
private val isDeviceBlocked =
  when (Build.VERSION.INCREMENTAL.substringBefore('.')) {
    "V816", // HyperOS 1
    "OS2" // HyperOS 2
    -> true
    else -> false
  }
