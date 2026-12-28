package moe.tarsin.ehviewer.rust.ui

import uniffi.ehviewer.EntryUpdateInterface

/** Records the inputs of the update dialog. */
class FakeEntryUpdate(private val calls: MutableList<String>) : EntryUpdateInterface {
  override fun setDelete(delete: Boolean) {
    calls += "update-delete:$delete"
  }

  override fun confirm() {
    calls += "update-confirm"
  }

  override fun dismiss() {
    calls += "update-dismiss"
  }
}
