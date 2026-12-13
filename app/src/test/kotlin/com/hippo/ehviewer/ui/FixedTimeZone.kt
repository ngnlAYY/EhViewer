package com.hippo.ehviewer.ui

import java.util.TimeZone
import org.junit.rules.TestWatcher
import org.junit.runner.Description

/** Shows dates in UTC for one test, so captures do not depend on the host's time zone. */
internal class FixedTimeZone : TestWatcher() {
  private lateinit var saved: TimeZone

  override fun starting(description: Description) {
    saved = TimeZone.getDefault()
    TimeZone.setDefault(TimeZone.getTimeZone("UTC"))
  }

  override fun finished(description: Description) {
    TimeZone.setDefault(saved)
  }
}
