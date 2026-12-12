package com.hippo.ehviewer.bridge

import com.hippo.ehviewer.bridge.updater.UpdaterHostLibrary
import com.hippo.ehviewer.client.parser.Archive
import com.hippo.ehviewer.download.SortMode
import kotlin.math.roundToInt
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertSame

class DisplayRulesBridgeTest {
  init {
    UpdaterHostLibrary.load()
  }

  private fun oracleBucket(rating: Float) = (rating * 2).roundToInt().takeIf { it in 1..10 } ?: 0

  @Test
  fun ratingBucketsAndFloorMatchRoundToIntAndCoerceAtLeast() {
    val random = Random(5)
    val ratings = buildList {
      addAll(listOf(0f, -0f, 0.24f, 0.25f, 0.49999997f, 0.5f, 4.74f, 4.75f, 5f, 5.25f, -1f))
      addAll(
        listOf(Float.MAX_VALUE, Float.MIN_VALUE, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY)
      )
      var value = -6f
      while (value <= 6f) {
        add(value)
        add(Math.nextUp(value))
        add(Math.nextDown(value))
        value += 0.125f
      }
      repeat(5000) { Float.fromBits(random.nextInt()).takeUnless(Float::isNaN)?.let(::add) }
    }
    for (rating in ratings) {
      assertEquals(oracleBucket(rating), ratingBucket(rating), "$rating")
      assertEquals(rating.coerceAtLeast(.5f).toRawBits(), ratingAtLeastHalf(rating).toRawBits())
    }
    val nan = Float.fromBits(0x7fc00001)
    assertEquals(nan.toRawBits(), ratingAtLeastHalf(nan).toRawBits())
    val expected = assertFailsWith<IllegalArgumentException> { (nan * 2).roundToInt() }
    val actual = assertFailsWith<IllegalArgumentException> { ratingBucket(nan) }
    assertEquals(expected.message, actual.message)
  }

  @Test
  fun archivePlanMatchesPartitionAndLabels() {
    val items =
      listOf(
        Archive("org", "Original", "1 MB", "Free", true),
        Archive("res", "Resample", "2 MB", "Free!", false),
        Archive("1280", "1280x", "3 MB", "Free!", true),
        Archive("org", "Original", "4 MB", "Free", false),
        Archive("ORG", "Upper", "5 MB", "free", true),
        Archive("", "Empty", "6 MB", "1,234 GP", false),
      )
    val (hath, nonHath) = items.partition { it.isHath }
    val plan = archiveDisplayPlan(items)
    fun regularName(it: Archive) = if (it.res == "org") "original" else "resample"
    fun hathName(it: Archive) = if (it.res == "org") "original" else it.name
    fun label(display: ArchiveDisplay) =
      when (display.name) {
        ArchiveName.ORIGINAL -> "original"
        ArchiveName.RESAMPLE -> "resample"
        ArchiveName.SERVER -> display.archive.name
      }
    assertEquals(nonHath, plan.regular.map { it.archive })
    assertEquals(hath, plan.hath.map { it.archive })
    assertEquals(nonHath.map(::regularName), plan.regular.map(::label))
    assertEquals(hath.map(::hathName), plan.hath.map(::label))
    assertEquals(nonHath.map { it.cost == "Free!" }, plan.regular.map { it.freeCost })
    assertEquals(hath.map { it.cost == "Free" }, plan.hath.map { it.freeCost })
    plan.regular.zip(nonHath).forEach { (display, archive) -> assertSame(archive, display.archive) }
    assertEquals(0, archiveDisplayPlan(emptyList()).regular.size)
  }

  @Test
  fun sortFlagsMatchOriginalCodecAndPinnedDefault() {
    for (mode in SortMode.All.flatMap { listOf(it, it.copy(groupByDownloadLabel = true)) }) {
      val original =
        mode.groupByDownloadLabel.compareTo(false) shl
          4 or
          (mode.field.value shl 1) or
          mode.order.value
      assertEquals(original, mode.flag)
      assertEquals(mode, SortMode.from(mode.flag))
    }
    for (flag in (-300..300) + listOf(Int.MIN_VALUE, Int.MAX_VALUE)) {
      val fieldValue = flag and 0xF shr 1
      val expected =
        SortMode(
          SortMode.Field.entries.find { it.value == fieldValue } ?: SortMode.Default.field,
          SortMode.Order.entries.find { it.value == flag and 0x1 } ?: SortMode.Default.order,
          flag shr 4 == 1,
        )
      assertEquals(expected, SortMode.from(flag), "$flag")
    }
    assertEquals(SortMode.Default.flag, SortMode.DEFAULT_FLAG)
  }

  @Test
  fun invalidNativePlansAreRejected() {
    assertFailsWith<IllegalArgumentException> { ratingBucket(1f) { _, _ -> intArrayOf(11) } }
    assertFailsWith<IllegalArgumentException> { ratingAtLeastHalf(1f) { _, _ -> intArrayOf() } }
    val items = listOf(Archive("org", "a", "1", "Free!", false), Archive("x", "b", "2", "1", true))
    for (result in
      listOf(
        intArrayOf(1),
        intArrayOf(1, 0, 0, 0, 0, 0, 0),
        intArrayOf(1, 1, 2, 1, 0, 0, 0),
        intArrayOf(2, 0, 0, 0, 1, 2, 1),
        intArrayOf(1, 0, 3, 0, 1, 2, 1),
      )) {
      assertFailsWith<IllegalArgumentException> { archiveDisplayPlan(items) { _, _ -> result } }
    }
    assertFailsWith<IllegalArgumentException> {
      decodeDownloadSort(5) { _, _ -> intArrayOf(3, 0, 0) }
    }
    assertFailsWith<IllegalArgumentException> {
      encodeDownloadSort(2, 1, false) { _, _ -> intArrayOf() }
    }
  }
}
