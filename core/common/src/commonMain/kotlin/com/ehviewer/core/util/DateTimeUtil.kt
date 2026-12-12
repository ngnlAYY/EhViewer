package com.ehviewer.core.util

import kotlin.time.Instant
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.TimeZone
import kotlinx.datetime.atStartOfDayIn
import kotlinx.datetime.toLocalDateTime

fun LocalDate.toEpochMillis(timeZone: TimeZone = TimeZone.UTC): Long =
  atStartOfDayIn(timeZone).toEpochMilliseconds()

fun Long.toLocalDateTime(timeZone: TimeZone = TimeZone.UTC): LocalDateTime =
  Instant.fromEpochMilliseconds(this).toLocalDateTime(timeZone)
