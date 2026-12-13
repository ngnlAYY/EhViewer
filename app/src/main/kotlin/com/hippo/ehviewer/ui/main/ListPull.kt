package com.hippo.ehviewer.ui.main

import com.hippo.ehviewer.bridge.screen.ListPullCall
import com.hippo.ehviewer.bridge.screen.PullAction
import com.hippo.ehviewer.bridge.screen.PullEffect
import com.hippo.ehviewer.bridge.screen.PullRequest
import com.hippo.ehviewer.bridge.screen.nativeListPull
import com.hippo.ehviewer.bridge.screen.planListPull
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** What a pull needs the list for. Each method runs one effect Rust returned; none decides. */
internal interface PullSteps {
  /** Shows the refresh indicator. */
  fun showRefreshing()

  /** Asks the screen to reload the list. */
  fun reload()

  /** Loads again what failed to load. */
  fun retryFailed()

  /** Waits for the list's next load state in which neither a reload nor a load before it runs. */
  suspend fun awaitLoads()

  /** Hides the refresh indicator. */
  fun hideRefreshing()
}

/**
 * Whether the list can be pulled down once its reload has [settled] or not. Rust decides
 * (`eh_domain::screen::list_pull`).
 */
internal fun planPullOffered(settled: Boolean, call: ListPullCall = nativeListPull) =
  PullEffect.OFFER_PULL in
    planListPull(PullRequest(action = PullAction.PULL_SHOWN, settled = settled), call)

/**
 * Runs a pull on a list [atStart] or not, in the order Rust plans it
 * (`eh_domain::screen::list_pull`). The steps start in [scope] at once and run until they first
 * wait, so the indicator shows as the pull ends, as the original's did; returns the job running
 * them.
 */
internal fun pullList(
  scope: CoroutineScope,
  atStart: Boolean,
  steps: PullSteps,
  call: ListPullCall = nativeListPull,
): Job {
  val effects = planListPull(PullRequest(action = PullAction.PULLED, atStart = atStart), call)
  return scope.launch(start = CoroutineStart.UNDISPATCHED) {
    for (effect in effects) {
      when (effect) {
        PullEffect.SHOW_REFRESHING -> steps.showRefreshing()
        PullEffect.RELOAD -> steps.reload()
        PullEffect.RETRY_FAILED -> steps.retryFailed()
        PullEffect.AWAIT_LOADS -> steps.awaitLoads()
        PullEffect.HIDE_REFRESHING -> steps.hideRefreshing()
        PullEffect.OFFER_PULL -> error("$effect is not a step")
      }
    }
  }
}
