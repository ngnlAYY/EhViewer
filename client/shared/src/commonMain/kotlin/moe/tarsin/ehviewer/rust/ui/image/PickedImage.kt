package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

/**
 * The image the user picked, at [address], scaled to fit the size [modifier] gives it; nothing
 * shows while it is read or when it cannot be read.
 */
@Composable expect fun PickedImage(address: String, modifier: Modifier = Modifier)
