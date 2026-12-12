package com.ehviewer.core.util

fun String.toIntOrDefault(defaultValue: Int): Int = toIntOrNull() ?: defaultValue
