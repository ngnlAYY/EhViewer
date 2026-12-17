package moe.tarsin.ehviewer.rust.ui.reader

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.test.core.app.ApplicationProvider
import kotlin.test.assertNull
import kotlin.test.assertSame
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner

/** Finding the activity of a view's context, wrapped or not. */
@RunWith(RobolectricTestRunner::class)
class StatusBarIconsTest {
  @Test
  fun anActivityIsItsOwnActivityAndAWrapperFindsTheOneItWraps() {
    val activity = Robolectric.buildActivity(Activity::class.java).get()
    assertSame(activity, activity.activity())
    assertSame(activity, ContextWrapper(ContextWrapper(activity)).activity())
  }

  @Test
  fun anApplicationHasNoActivity() {
    assertNull(
      ApplicationProvider.getApplicationContext<Context>().let { ContextWrapper(it) }.activity()
    )
  }
}
