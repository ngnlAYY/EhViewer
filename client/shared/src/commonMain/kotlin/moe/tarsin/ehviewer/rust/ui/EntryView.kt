package moe.tarsin.ehviewer.rust.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.withContext

/**
 * One screen of a stack entry: the [handle] its inputs go to and the snapshot it shows. [first]
 * gives the snapshot when the screen enters, [read] gives it again on [worker] after each notice of
 * [changes]; both give null once the entry left the stack. The calls of [read] never overlap.
 */
@Stable
class EntryView<out H, S : Any>(
  val handle: H,
  private val first: () -> S?,
  private val changes: Flow<*>,
  private val read: () -> S?,
  private val worker: CoroutineContext = Dispatchers.Default,
) {
  /** The snapshot of [first], with the notice that was current before it was read. */
  internal class Entered<S>(val notice: Any?, val value: S?)

  internal fun enter(): Entered<S> {
    val notice = (changes as? StateFlow<*>)?.value
    return Entered(notice, first())
  }

  /**
   * Passes to [show] the snapshot read after each notice. A snapshot during whose read another
   * notice came is left out for the one read after that notice. The notice that a [StateFlow] holds
   * on collection is read only when it is not the one [entered] saw.
   */
  internal suspend fun follow(entered: Entered<S>, show: (S) -> Unit) {
    var held = changes is StateFlow<*>
    changes.collectLatest { notice ->
      val seen = held && notice == entered.notice
      held = false
      if (!seen) withContext(worker) { read() }?.let(show)
    }
  }
}

/**
 * The snapshot of this screen: read once when the screen enters, then after each change. Once the
 * entry left the stack the last snapshot stays.
 */
@Composable
fun <S : Any> EntryView<*, S>.shown(): S? {
  val entered = remember(this) { enter() }
  var value by remember(this) { mutableStateOf(entered.value) }
  LaunchedEffect(this) { follow(entered) { value = it } }
  return value
}
