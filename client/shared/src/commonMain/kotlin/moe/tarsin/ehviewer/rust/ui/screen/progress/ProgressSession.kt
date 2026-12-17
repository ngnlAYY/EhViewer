package moe.tarsin.ehviewer.rust.ui.screen.progress

import kotlinx.coroutines.flow.Flow
import uniffi.ehviewer.ProgressSnapshot

/** What the progress screen reads of its entry and the one input it sends. */
interface ProgressSession {
  /** The snapshot now, then after every change of the entry; null once the entry left the stack. */
  val snapshots: Flow<ProgressSnapshot?>

  /** The snapshot now. */
  fun read(): ProgressSnapshot?

  /** The shown error was tapped. */
  fun retry()
}
