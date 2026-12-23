package moe.tarsin.ehviewer.rust.ui.settings

import moe.tarsin.ehviewer.rust.ui.FakeSession
import moe.tarsin.ehviewer.rust.ui.snapshot
import uniffi.ehviewer.Destination
import uniffi.ehviewer.FilterMode
import uniffi.ehviewer.FilterPageInterface
import uniffi.ehviewer.FilterSnapshot
import uniffi.ehviewer.LicensesPageInterface
import uniffi.ehviewer.LicensesSnapshot
import uniffi.ehviewer.RowId
import uniffi.ehviewer.SettingsPageInterface
import uniffi.ehviewer.SettingsSnapshot
import uniffi.ehviewer.StackEntry

/** A settings handle whose snapshot a test sets and whose inputs it records. */
internal class FakeSettingsPage(var current: SettingsSnapshot?) : SettingsPageInterface {
  val calls = mutableListOf<String>()

  override fun snapshot() = current

  override fun tap(id: RowId) {
    calls += "tap $id"
  }

  override fun openLink(url: String) {
    calls += "openLink $url"
  }

  override fun setSwitch(id: RowId, on: Boolean) {
    calls += "setSwitch $id $on"
  }

  override fun choose(id: RowId, value: Int) {
    calls += "choose $id $value"
  }

  override fun slide(id: RowId, value: Int) {
    calls += "slide $id $value"
  }

  override fun chooseLanguage(tag: String) {
    calls += "chooseLanguage $tag"
  }

  override fun confirmDialog() {
    calls += "confirmDialog"
  }

  override fun otherDialog() {
    calls += "otherDialog"
  }

  override fun dismissDialog() {
    calls += "dismissDialog"
  }

  override fun pickItem(index: Int) {
    calls += "pickItem $index"
  }

  override fun pickTime(hour: Int, minute: Int) {
    calls += "pickTime $hour $minute"
  }

  override fun copyCookies() {
    calls += "copyCookies"
  }

  override fun dismissNotice() {
    calls += "dismissNotice"
  }
}

/** A filter handle whose snapshot a test sets and whose inputs it records. */
internal class FakeFilterPage(var current: FilterSnapshot?) : FilterPageInterface {
  val calls = mutableListOf<String>()

  override fun snapshot() = current

  override fun addTapped() {
    calls += "addTapped"
  }

  override fun submitAdd(mode: FilterMode, text: String) {
    calls += "submitAdd $mode $text"
  }

  override fun dismissAdd() {
    calls += "dismissAdd"
  }

  override fun toggle(id: Long) {
    calls += "toggle $id"
  }

  override fun delete(id: Long) {
    calls += "delete $id"
  }

  override fun confirmDelete() {
    calls += "confirmDelete"
  }

  override fun cancelDelete() {
    calls += "cancelDelete"
  }

  override fun showHelp() {
    calls += "showHelp"
  }

  override fun dismissHelp() {
    calls += "dismissHelp"
  }

  override fun dismissNotice() {
    calls += "dismissNotice"
  }
}

/** A licenses handle that records the taps. */
internal class FakeLicensesPage(var current: LicensesSnapshot?) : LicensesPageInterface {
  val calls = mutableListOf<String>()

  override fun snapshot() = current

  override fun openLibrary(index: UInt) {
    calls += "openLibrary $index"
  }

  override fun dismissNotice() {
    calls += "dismissNotice"
  }
}

/** The entry id every test page has. */
internal const val ENTRY = 7uL

/** The stack entry of a test page, titled as Rust titles it. */
internal fun stackEntry(
  title: String,
  root: Boolean = false,
  destination: Destination = Destination.Settings,
) = StackEntry(ENTRY, destination, title, root)

/** A session on the settings destination, whose pages a test sets. */
internal fun settingsSession() = FakeSession(snapshot(listOf(Destination.Settings)))
