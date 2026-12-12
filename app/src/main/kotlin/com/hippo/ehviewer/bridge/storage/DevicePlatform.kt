package com.hippo.ehviewer.bridge.storage

import android.app.ActivityManager
import android.os.StatFs
import androidx.core.content.getSystemService
import java.util.Locale
import splitties.init.appCtx

/** What Android reads from the device when it opens a database; Rust applies it. */
internal object DevicePlatform {
  /** Room's `JournalMode.AUTOMATIC`: TRUNCATE on a low-RAM device, else WAL. */
  val lowRam: Boolean
    get() = appCtx.getSystemService<ActivityManager>()?.isLowRamDevice != false

  /** `SQLiteGlobal.getDefaultPageSize()`: the `/data` block size. */
  val pageSize: Long
    get() = StatFs("/data").blockSizeLong

  /** The locale `SQLiteConnection` records in `android_metadata`. */
  val locale: String
    get() = Locale.getDefault().toString()
}
