package moe.tarsin.ehviewer.rust.ui

import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.flow.MutableStateFlow
import uniffi.ehviewer.RowPatch

/** The screen view of the fake [handle] over [state], read on the collecting dispatcher. */
fun <H, S : Any> viewOf(handle: H, state: MutableStateFlow<S?>): EntryView<H, S> =
  EntryView(handle, { state.value }, state, { state.value }, EmptyCoroutineContext)

/** The patch of a snapshot that carries all of its [count] rows. */
fun wholeList(count: Int) = RowPatch(0uL, count.toUInt(), null)
