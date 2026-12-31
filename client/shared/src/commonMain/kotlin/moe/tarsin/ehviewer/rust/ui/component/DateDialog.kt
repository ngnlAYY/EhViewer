package moe.tarsin.ehviewer.rust.ui.component

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.processToken

const val DATE_CONFIRM_TAG = "list-date-confirm"

private const val DAY_MILLIS = 86_400_000L

/** The days between March 1 of year 0 and the Unix epoch. */
private const val EPOCH_SHIFT = 719_468L

/** The days of a 400-year cycle of the Gregorian calendar. */
private const val CYCLE_DAYS = 146_097L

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

/**
 * The dialog that picks a day of [days] (UTC midnights in milliseconds): [onPick] gets it as
 * `yyyy-MM-dd`, [onCancel] a dismissal.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DateDialog(
  title: String,
  days: LongRange,
  labels: DialogLabels,
  onPick: (String) -> Unit,
  onCancel: () -> Unit,
) {
  val years = isoYear(days.first)..isoYear(days.last)
  // A day an earlier process saved would turn up instead of the dialog's.
  val state =
    key(processToken) {
      rememberDatePickerState(
        initialDisplayedMonthMillis = days.last,
        yearRange = years,
        selectableDates =
          object : SelectableDates {
            override fun isSelectableDate(utcTimeMillis: Long) = utcTimeMillis in days

            override fun isSelectableYear(year: Int) = year in years
          },
      )
    }
  DatePickerDialog(
    onDismissRequest = onCancel,
    confirmButton = {
      TextButton(
        onClick = { state.selectedDateMillis?.let { onPick(isoDate(it)) } ?: onCancel() },
        modifier = Modifier.testTag(DATE_CONFIRM_TAG),
      ) {
        Text(labels.confirm)
      }
    },
    dismissButton = { TextButton(onClick = onCancel) { Text(labels.dismiss) } },
  ) {
    DatePicker(
      state = state,
      title = { Text(title, Modifier.padding(start = 24.dp, end = 12.dp, top = 16.dp)) },
    )
  }
}
