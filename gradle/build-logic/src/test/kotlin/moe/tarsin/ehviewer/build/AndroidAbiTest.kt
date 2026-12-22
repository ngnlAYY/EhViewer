package moe.tarsin.ehviewer.build

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Test

class AndroidAbiTest {
  private fun rustFlags(packRelocations: Boolean): String =
    ndkEnvironment(File("ndk"), AndroidAbi.ARM64, 23, packRelocations)
      .getValue("CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS")

  @Test
  fun only_a_packing_build_asks_the_linker_for_packed_relocations() {
    val aligned = "-C link-arg=-Wl,-z,max-page-size=16384"
    assertEquals(aligned, rustFlags(packRelocations = false))
    assertEquals("$aligned -C link-arg=-Wl,--pack-dyn-relocs=android", rustFlags(true))
  }
}
