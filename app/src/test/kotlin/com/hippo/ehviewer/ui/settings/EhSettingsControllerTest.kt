package com.hippo.ehviewer.ui.settings

import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.screen.EhScreenWire
import com.hippo.ehviewer.bridge.screen.FavSlotSummary
import com.hippo.ehviewer.bridge.screen.FavSlotSummaryKind
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertSame
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

/**
 * The EH settings screen's steps without the dialogs: every Rust answer comes from
 * `eh_screen_wire.tsv`; the jobs run unconfined, so each step finishes before the next line.
 */
class EhSettingsControllerTest {
  private val failures = mutableListOf<Throwable>()
  private val scope =
    CoroutineScope(SupervisorJob() + CoroutineExceptionHandler { _, e -> failures += e })
  private val steps = mutableListOf<String>()
  private var cookies: IdentityCookies =
    listOf("ipb_member_id" to "1234567", "ipb_pass_hash" to HASH, "igneous" to "fedcba987")
  private var shown: IdentityCookies? = null
  private var confirm: (onClearIgneous: () -> Unit) -> Unit = {}
  private var favRow: () -> Int = { 0 }
  private var time: () -> Pair<Int, Int> = { 8 to 30 }

  private val controller =
    EhSettingsController(
      call = EhScreenWire::nativeCall,
      launch = { scope.launch(Dispatchers.Unconfined, block = it) },
      identityCookies = { cookies },
      confirmSignOut = { cookies, offerClearIgneous, onClearIgneous ->
        shown = cookies
        steps += "confirm $offerClearIgneous"
        confirm(onClearIgneous)
      },
      signOut = { steps += "sign out" },
      clearIgneous = { steps += "clear igneous" },
      pickFavSlot = { favorites, selected ->
        steps += "pick $favorites $selected"
        favRow()
      },
      storeFavSlot = { steps += "store slot $it" },
      pickNewsTime = { hour, minute ->
        steps += "pick $hour:$minute"
        time()
      },
      storeNewsTime = { steps += "store time $it" },
    )

  @Test
  fun theSummaryNamesLocalFavouritesACloudSlotOrTheWarning() {
    assertEquals(FavSlotSummary(FavSlotSummaryKind.LOCAL), controller.favSlotSummary(-1))
    assertEquals(FavSlotSummary(FavSlotSummaryKind.SLOT, 3), controller.favSlotSummary(3))
    assertEquals(FavSlotSummary(FavSlotSummaryKind.WARNING), controller.favSlotSummary(-2))
  }

  @Test
  fun aConfirmedSignOutShowsTheCookiesAndSignsOut() {
    controller.accountTapped()
    assertEquals(listOf("confirm true", "sign out"), steps)
    assertSame(cookies, shown)
  }

  @Test
  fun theDialogsOtherButtonClearsExHentaisCookieAndStaysSignedIn() {
    confirm = {
      it()
      throw CancellationException("cleared")
    }
    controller.accountTapped()
    assertEquals(listOf("confirm true", "clear igneous"), steps)
  }

  @Test
  fun withoutExHentaisCookieTheDialogOffersNoClearing() {
    cookies = cookies.dropLast(1) + ("igneous" to null)
    confirm = { throw CancellationException("dismissed") }
    controller.accountTapped()
    assertEquals(listOf("confirm false"), steps)
  }

  @Test
  fun aPickedCloudSlotIsStoredAsTheRowMinusTwo() {
    favRow = { 5 }
    controller.favSlotTapped(slot = -2, signedIn = true)
    assertEquals(listOf("pick 10 0", "store slot 3"), steps)
  }

  @Test
  fun signedOutThePickerListsNoCloudSlotsAndLocalFavouritesStoreMinusOne() {
    favRow = { 1 }
    controller.favSlotTapped(slot = -1, signedIn = false)
    assertEquals(listOf("pick 0 1", "store slot -1"), steps)
  }

  @Test
  fun aDismissedPickerStoresNothing() {
    favRow = { throw CancellationException("dismissed") }
    controller.favSlotTapped(slot = -2, signedIn = true)
    time = { throw CancellationException("dismissed") }
    controller.newsTimeTapped(30615)
    assertEquals(listOf("pick 10 0", "pick 8:30"), steps)
  }

  @Test
  fun aRowRustRejectsFailsTheJobWithoutStoring() {
    favRow = { 12 }
    controller.favSlotTapped(slot = -2, signedIn = true)
    assertEquals(listOf("pick 10 0"), steps)
    assertIs<RustFailureException>(failures.single())
  }

  @Test
  fun aPickedNewsTimeStartsAtTheStoredMinuteAndDropsTheSeconds() {
    controller.newsTimeTapped(30615)
    assertEquals(listOf("pick 8:30", "store time 30600"), steps)
  }

  private companion object {
    const val HASH = "0123456789abcdef0123456789abcdef"
  }
}
