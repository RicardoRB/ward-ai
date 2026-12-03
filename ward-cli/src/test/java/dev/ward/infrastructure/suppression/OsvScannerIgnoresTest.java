package dev.ward.infrastructure.suppression;

import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.tuple;

import dev.ward.domain.suppression.AdvisoryIgnore;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.LocalDate;
import java.util.List;
import java.util.Optional;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class OsvScannerIgnoresTest {
  private final OsvScannerIgnores ignores = new OsvScannerIgnores();

  @TempDir Path root;

  private void write(final String file, final String text) throws IOException {
    final Path path = root.resolve(file);
    Files.createDirectories(path.getParent());
    Files.writeString(path, text);
  }

  @Test
  void readsIdReasonAndIgnoreUntilOfEachEntry() throws IOException {
    write("osv-scanner.toml", """
        [[IgnoredVulns]]
        id = "GHSA-aaaa-bbbb-cccc"
        ignoreUntil = 2027-01-31
        reason = "no fix yet, tracked in our backlog"

        [[IgnoredVulns]]
        id = "CVE-2024-0001"
        """);

    assertThat(ignores.read(root, "")).containsExactly(
        new AdvisoryIgnore(
            "GHSA-aaaa-bbbb-cccc",
            "no fix yet, tracked in our backlog",
            Optional.of(LocalDate.of(2027, 1, 31)),
            "osv-scanner.toml"
        ),
        new AdvisoryIgnore("CVE-2024-0001", "", Optional.empty(), "osv-scanner.toml")
    );
  }

  @Test
  void readsADateTimeAsItsDay() throws IOException {
    write("osv-scanner.toml", """
        [[IgnoredVulns]]
        id = "GHSA-1"
        ignoreUntil = 2027-02-01T00:00:00Z
        """);

    assertThat(ignores.read(root, "")).singleElement().extracting("until")
        .isEqualTo(Optional.of(LocalDate.of(2027, 2, 1)));
  }

  @Test
  void readsTheFileBesideTheLockfileAfterTheRootFile() throws IOException {
    write("osv-scanner.toml", "[[IgnoredVulns]]\nid = \"GHSA-root\"\n");
    write("web/osv-scanner.toml", "[[IgnoredVulns]]\nid = \"GHSA-web\"\n");

    assertThat(ignores.read(root, "web"))
        .extracting(AdvisoryIgnore::id, AdvisoryIgnore::origin)
        .containsExactly(
            tuple("GHSA-root", "osv-scanner.toml"),
            tuple("GHSA-web", "web/osv-scanner.toml")
        );
  }

  @Test
  void anEntryWithoutAnIdOrWithAnIgnoreUntilThatIsNotADateIsNotHonored() throws IOException {
    write("osv-scanner.toml", """
        [[IgnoredVulns]]
        reason = "no id"

        [[IgnoredVulns]]
        id = "GHSA-1"
        ignoreUntil = "next quarter"

        [[IgnoredVulns]]
        id = "GHSA-2"
        """);

    assertThat(ignores.read(root, "")).extracting(AdvisoryIgnore::id).containsExactly("GHSA-2");
  }

  @Test
  void aMissingOrInvalidFileIgnoresNothing() throws IOException {
    assertThat(ignores.read(root, "")).isEmpty();
    write("osv-scanner.toml", "[[IgnoredVulns\nid = ");
    assertThat(ignores.read(root, "")).isEmpty();
  }

  @Test
  void aDirectoryOutsideTheProjectIsNotRead() throws IOException {
    write("../outside/osv-scanner.toml", "[[IgnoredVulns]]\nid = \"GHSA-1\"\n");

    assertThat(ignores.read(root, "../outside")).isEmpty();
  }

  @Test
  void aFileWithoutTheTableIgnoresNothing() throws IOException {
    write("osv-scanner.toml", "[GoVersionOverride]\nvalue = \"1.21\"\n");

    assertThat(ignores.read(root, "")).isEqualTo(List.of());
  }
}
