package com.hippo.ehviewer.ui.main

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.bridge.ArchiveDisplay
import com.hippo.ehviewer.bridge.ArchiveName
import com.hippo.ehviewer.bridge.archiveDisplayPlan
import com.hippo.ehviewer.client.parser.Archive
import com.hippo.ehviewer.client.parser.Funds

@Composable
fun ArchiveList(
  funds: Funds,
  items: List<Archive>,
  onItemClick: (Archive) -> Unit,
  modifier: Modifier = Modifier,
) {
  val currentFunds = stringResource(R.string.current_funds)
  val archiveFree = stringResource(R.string.archive_free)
  val archiveOriginal = stringResource(R.string.archive_original)
  val archiveResample = stringResource(R.string.archive_resample)
  val fundsStyle = MaterialTheme.typography.labelLarge
  val plan = remember(items) { archiveDisplayPlan(items) }
  fun ArchiveDisplay.label() =
    when (name) {
      ArchiveName.ORIGINAL -> archiveOriginal
      ArchiveName.RESAMPLE -> archiveResample
      ArchiveName.SERVER -> archive.name
    }
  LazyVerticalGrid(
    columns = GridCells.Fixed(2),
    modifier = modifier,
    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 16.dp),
    verticalArrangement = Arrangement.spacedBy(8.dp),
  ) {
    item(span = { GridItemSpan(maxLineSpan) }) {
      Text(text = currentFunds, textAlign = TextAlign.Center)
    }
    item {
      FundsItem(
        type = "GP",
        amount = funds.gp,
        modifier = Modifier.fillMaxWidth(),
        textStyle = fundsStyle,
      )
    }
    item {
      FundsItem(
        type = "C",
        amount = funds.credit,
        modifier = Modifier.fillMaxWidth(),
        textStyle = fundsStyle,
      )
    }
    items(plan.regular) {
      ArchiveItem(
        name = it.label(),
        cost = if (it.freeCost) archiveFree else it.archive.cost,
        size = it.archive.size,
        onClick = { onItemClick(it.archive) },
      )
    }
    item(span = { GridItemSpan(maxLineSpan) }) {
      Column(horizontalAlignment = Alignment.CenterHorizontally) {
        HorizontalDivider(modifier = Modifier.padding(vertical = 8.dp))
        Text(text = "H@H")
      }
    }
    items(plan.hath) {
      ArchiveItem(
        name = it.label(),
        cost = if (it.freeCost) archiveFree else it.archive.cost,
        size = it.archive.size,
        onClick = { onItemClick(it.archive) },
      )
    }
  }
}

@Composable
private fun ArchiveItem(
  name: String,
  cost: String,
  size: String,
  onClick: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val labelStyle = MaterialTheme.typography.labelMedium
  Column(modifier = modifier, horizontalAlignment = Alignment.CenterHorizontally) {
    Text(
      text = cost,
      style = labelStyle,
    )
    Button(onClick = onClick, shapes = ButtonDefaults.shapes(), modifier = Modifier.width(100.dp)) {
      Text(text = name)
    }
    Text(
      text = size,
      style = labelStyle,
    )
  }
}
