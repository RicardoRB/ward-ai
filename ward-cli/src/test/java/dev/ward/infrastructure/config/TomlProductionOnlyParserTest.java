package dev.ward.infrastructure.config;

import static dev.ward.infrastructure.config.TomlConfigurationFixtures.read;
import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.assertThatThrownBy;

import dev.ward.domain.config.WardConfiguration;
import dev.ward.domain.config.WardException;
import java.io.IOException;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class TomlProductionOnlyParserTest {
  private static final String WARD = "[checks.ward]\nuses = \"ward\"\n";

  @TempDir Path dir;
  private final TomlConfigurationReader reader = new TomlConfigurationReader();

  private WardConfiguration config(final String table) throws IOException {
    return read(reader, dir, "version = 2\n\n" + table);
  }

  @Test
  void aWardCheckReportsTestFindingsUnlessTheKeyIsTrue() throws IOException {
    assertThat(config(WARD).checks().get("ward").productionOnly()).isFalse();
    assertThat(config(WARD + "production-only = true\n").checks().get("ward").productionOnly())
        .isTrue();
    assertThat(config(WARD + "production-only = false\n").checks().get("ward").productionOnly())
        .isFalse();
  }

  @Test
  void theKeyMustBeABoolean() {
    assertThatThrownBy(() -> config(WARD + "production-only = \"yes\"\n"))
        .isInstanceOf(WardException.class)
        .hasMessageContaining("production-only")
        .hasMessageContaining("true or false");
  }

  @Test
  void anotherCheckRejectsTheKey() {
    assertThatThrownBy(
        () -> config("[checks.format]\nuses = \"ward-format\"\nproduction-only = true\n")
    ).isInstanceOf(WardException.class).hasMessageContaining("only supported for the ward check");
  }
}
