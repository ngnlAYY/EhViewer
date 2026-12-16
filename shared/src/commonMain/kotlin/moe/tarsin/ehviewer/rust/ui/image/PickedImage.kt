package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

/**
 * The image the user picked, at [address]: the platform reads it from where the picker put it and
 * the picture fills the size [modifier] gives it, scaled to fit; nothing shows while it reads or
 * when it cannot be read.
 */
@Composable expect fun PickedImage(address: String, modifier: Modifier = Modifier)
