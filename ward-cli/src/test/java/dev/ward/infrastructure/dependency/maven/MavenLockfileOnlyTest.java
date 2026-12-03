package dev.ward.infrastructure.dependency.maven;

import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.assertThatThrownBy;

import dev.ward.domain.FakeCommandExecutor;
import dev.ward.domain.dependency.DependencyInventoryException;
import dev.ward.domain.project.BuildTool;
import dev.ward.domain.project.Framework;
import dev.ward.domain.project.Language;
import dev.ward.domain.project.Project;
import dev.ward.infrastructure.dependency.FileGraphCache;
import dev.ward.infrastructure.dependency.InventoryFixtures;
import dev.ward.infrastructure.json.ForyJsonCodec;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;

/** Maven records no lockfile, so the lockfile-only read must refuse instead of starting Maven. */
class MavenLockfileOnlyTest {
  private static final Path DIR = InventoryFixtures.fixture("maven-reactor").toAbsolutePath();

  @Test
  void lockfileOnlyFailsNamingTheOptionAndNeverStartsMaven() {
    final FakeCommandExecutor executor = new FakeCommandExecutor(0, "", "");
    final MavenDependencySource source =
        new MavenDependencySource(executor, new FileGraphCache(), new ForyJsonCodec(), false);
    final Project project = new Project(DIR, Language.JAVA, BuildTool.MAVEN, Framework.NONE);

    assertThatThrownBy(() -> source.readFromLockfiles(project))
        .isInstanceOf(DependencyInventoryException.class)
        .hasMessageContaining("never starts Maven")
        .hasMessageContaining("resolve = \"build-tool\"");
    assertThat(executor.commands).isEmpty();
  }
}
