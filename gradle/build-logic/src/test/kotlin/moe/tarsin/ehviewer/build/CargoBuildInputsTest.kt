package moe.tarsin.ehviewer.build

import org.gradle.testfixtures.ProjectBuilder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class CargoBuildInputsTest {
  @get:Rule val temp = TemporaryFolder()

  @Test
  fun sources_hold_a_module_named_build_and_leave_tests_out() {
    val root = temp.newFolder("workspace")
    val module = "rust/apps/ehviewer/src/services/runtime/build"
    for (name in listOf("$module/mod.rs", "$module/tests.rs", "rust/crates/a/target/x.rs")) {
      root.resolve(name).apply { parentFile.mkdirs() }.writeText("")
    }
    val project = ProjectBuilder.builder().withProjectDir(root).build()
    val found = project.rustSources().files.map { it.relativeTo(project.projectDir).path }
    assertEquals(listOf("$module/mod.rs"), found)
  }

  @Test
  fun a_build_task_has_the_embedded_identity_as_an_input() {
    val project = ProjectBuilder.builder().withProjectDir(temp.newFolder("task")).build()
    val task = project.tasks.register("cargoBuild", CargoBuildTask::class.java).get()
    assertTrue("buildIdentity" in task.inputs.properties.keys)
  }
}
