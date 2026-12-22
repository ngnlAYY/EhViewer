package moe.tarsin.ehviewer.rust.ui.component

/**
 * The texts a field sent to Rust that Rust has not yet shown back, oldest first. A shown text found
 * among them is the user's own, possibly older than what the field holds by now.
 */
internal class SentTexts {
  private val pending = ArrayDeque<String>()

  /** The text sent last, or null when Rust has shown them all. */
  val latest: String?
    get() = pending.lastOrNull()

  /** Records that [text] was sent. */
  fun add(text: String) {
    pending.addLast(text)
  }

  /**
   * Whether [shown] is a text of the field itself; it and the older ones are then forgotten. Any
   * other text is Rust's own and forgets them all.
   */
  fun echoes(shown: String): Boolean {
    if (shown !in pending) {
      pending.clear()
      return false
    }
    while (pending.removeFirst() != shown) {}
    return true
  }
}
