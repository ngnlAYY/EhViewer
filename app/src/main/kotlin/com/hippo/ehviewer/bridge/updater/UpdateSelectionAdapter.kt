package com.hippo.ehviewer.bridge.updater

import android.os.Build
import com.hippo.ehviewer.BuildConfig

internal data class UpdateVariant(
  val flavor: String,
  val abis: List<String>,
)

internal fun installedUpdateVariant() =
  UpdateVariant(BuildConfig.FLAVOR, listOf(Build.SUPPORTED_ABIS[0]))

internal fun UpdateVariant.facts() =
  UpdatePolicyRequest(operation = UpdateOperation.CHECK, flavor = flavor, abis = abis)
