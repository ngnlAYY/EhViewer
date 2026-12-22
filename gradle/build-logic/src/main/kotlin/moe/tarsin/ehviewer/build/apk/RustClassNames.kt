package moe.tarsin.ehviewer.build.apk

/**
 * The classes of the APK that the Rust sources name for JNI, as DEX descriptors. Framework classes
 * are not listed: R8 neither removes nor renames them.
 */
internal object RustClassNames {
  private const val PACKAGES = """(?:androidx|moe[./]tarsin|org[./]rustls)"""

  // `androidx.work.Constraints$Builder`, and `androidx.work.Constraints::Builder` in `jni_sig!`.
  private val DOTTED =
    Regex("""\b(?=$PACKAGES\.)[a-z]+(?:\.[a-z_][a-z0-9_]*)*\.([A-Z]\w*)(?:(?:\$|::)[A-Z]\w*)*""")

  // `Landroidx/core/os/LocaleListCompat;` in a written signature.
  private val SLASHED = Regex("""L(?=$PACKAGES/)([\w/$]+);""")

  fun extract(sources: Iterable<String>): Set<String> {
    val result = sortedSetOf<String>()
    for (source in sources) {
      val code = source.lineSequence().filterNot { it.trimStart().startsWith("//") }
      for (line in code) {
        for (match in DOTTED.findAll(line)) {
          // Intent actions look like class names but are written in capitals.
          if (match.groupValues[1].none(Char::isLowerCase)) continue
          result += "L" + match.value.replace("::", "$").replace('.', '/') + ";"
        }
        for (match in SLASHED.findAll(line)) {
          result += "L" + match.groupValues[1] + ";"
        }
      }
    }
    return result
  }
}
