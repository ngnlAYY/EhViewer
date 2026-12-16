package moe.tarsin.ehviewer.rust.ui.screen

/** The milliseconds of a day. */
private const val DAY_MILLIS = 86_400_000L

/** The days between March 1 of year 0 and the Unix epoch. */
private const val EPOCH_SHIFT = 719_468L

/** The days of a 400-year cycle of the Gregorian calendar. */
private const val CYCLE_DAYS = 146_097L

/** The year of [utcMillis], a moment in UTC. */
fun isoYear(utcMillis: Long): Int = isoDate(utcMillis).substringBefore('-').toInt()

/** The day of [utcMillis], a moment in UTC as the date picker reports its pick, as `yyyy-MM-dd`. */
fun isoDate(utcMillis: Long): String {
  val shifted = utcMillis.floorDiv(DAY_MILLIS) + EPOCH_SHIFT
  val era = shifted.floorDiv(CYCLE_DAYS)
  val dayOfEra = shifted - era * CYCLE_DAYS
  val yearOfEra = (dayOfEra - dayOfEra / 1_460 + dayOfEra / 36_524 - dayOfEra / 146_096) / 365
  val dayOfYear = dayOfEra - (365 * yearOfEra + yearOfEra / 4 - yearOfEra / 100)
  val monthIndex = (5 * dayOfYear + 2) / 153
  val day = dayOfYear - (153 * monthIndex + 2) / 5 + 1
  val month = if (monthIndex < 10) monthIndex + 3 else monthIndex - 9
  val year = yearOfEra + era * 400 + if (month <= 2) 1 else 0
  return "${year.toString().padStart(4, '0')}-${month.toString().padStart(2, '0')}-" +
    day.toString().padStart(2, '0')
}
