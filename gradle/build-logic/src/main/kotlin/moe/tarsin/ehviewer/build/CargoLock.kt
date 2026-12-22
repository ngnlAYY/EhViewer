package moe.tarsin.ehviewer.build

/** The version `Cargo.lock`, given as its lines, pins for the package [name], or null. */
fun lockedVersion(lock: List<String>, name: String): String? {
  val index = lock.indexOf("name = \"$name\"")
  if (index < 0) return null
  return lock.drop(index + 1).firstOrNull { it.startsWith("version = ") }?.split('"')?.get(1)
}
