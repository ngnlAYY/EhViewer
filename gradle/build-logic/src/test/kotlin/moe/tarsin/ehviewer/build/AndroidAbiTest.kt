package moe.tarsin.ehviewer.build

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Test

class AndroidAbiTest {
  private fun environment(
    packRelocations: Boolean = false,
    remaps: List<PathRemap> = emptyList(),
  ): Map<String, String> =
    ndkEnvironment(File("ndk"), AndroidAbi.ARM64, 23, packRelocations, remaps)

  private fun rustFlags(environment: Map<String, String>): List<String> =
    environment.getValue("CARGO_ENCODED_RUSTFLAGS").split('\u001f')

  @Test
  fun only_a_packing_build_asks_the_linker_for_packed_relocations() {
    val aligned = listOf("-C", "link-arg=-Wl,-z,max-page-size=16384")
    assertEquals(aligned, rustFlags(environment(packRelocations = false)))
    assertEquals(
      aligned + listOf("-C", "link-arg=-Wl,--pack-dyn-relocs=android"),
      rustFlags(environment(packRelocations = true)),
    )
  }

  @Test
  fun the_compilers_name_the_machines_directories_by_other_names() {
    val cargo = File("home/.cargo")
    val spaced = File("my work")
    val built =
      environment(remaps = listOf(PathRemap(cargo, "/cargo"), PathRemap(spaced, "/workspace")))
    assertEquals(
      listOf(
        "--remap-path-prefix=${cargo.path}=/cargo",
        "--remap-path-prefix=${spaced.path}=/workspace",
      ),
      rustFlags(built).drop(2),
    )
    val cFlags = "-ffile-prefix-map=${cargo.path}=/cargo"
    assertEquals(cFlags, built["CFLAGS_aarch64_linux_android"])
    assertEquals(cFlags, built["CXXFLAGS_aarch64_linux_android"])
  }

  @Test
  fun a_home_is_where_the_environment_puts_it_else_below_the_users() {
    val workspace = File("/work")
    val user = File("/home/builder")
    assertEquals(
      listOf(
        PathRemap(File("/home/builder/.cargo"), "/cargo"),
        PathRemap(File("/home/builder/.rustup"), "/rustup"),
        PathRemap(workspace, "/workspace"),
      ),
      pathRemaps(workspace, emptyMap(), user),
    )
    val moved = mapOf("CARGO_HOME" to "/opt/cargo", "RUSTUP_HOME" to "/opt/rustup")
    assertEquals(
      listOf(File("/opt/cargo"), File("/opt/rustup"), workspace),
      pathRemaps(workspace, moved, user).map { it.directory },
    )
  }
}
