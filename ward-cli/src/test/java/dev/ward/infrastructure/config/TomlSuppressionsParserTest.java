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

class TomlSuppressionsParserTest {
  @TempDir Path dir;
  private final TomlConfigurationReader reader = new TomlConfigurationReader();

  private WardConfiguration config(final String table) throws IOException {
    return read(reader, dir, "version = 2\n\n" + table);
  }

  @Test
  void aWardAndAVulnerabilitiesCheckHonorSuppressionsByDefault() throws IOException {
    final WardConfiguration configuration =
        config(
            "[checks.ward]\nuses = \"ward\"\n\n"
                + "[checks.vulnerabilities]\nuses = \"vulnerabilities\"\n"
        );

    assertThat(configuration.checks().get("ward").honorSuppressions()).isTrue();
    assertThat(configuration.checks().get("vulnerabilities").honorSuppressions()).isTrue();
  }

  @Test
  void theSwitchTurnsHonoringOffOnBothChecks() throws IOException {
    final WardConfiguration configuration =
        config(
            "[checks.ward]\nuses = \"ward\"\nhonor-suppressions = false\n\n"
                + "[checks.vulnerabilities]\nuses = \"vulnerabilities\"\nhonor-suppressions = false\n"
        );

    assertThat(configuration.checks().get("ward").honorSuppressions()).isFalse();
    assertThat(configuration.checks().get("vulnerabilities").honorSuppressions()).isFalse();
  }

  @Test
  void theSwitchMustBeABoolean() {
    assertThatThrownBy(
        () -> config("[checks.ward]\nuses = \"ward\"\nhonor-suppressions = \"no\"\n")
    ).isInstanceOf(WardException.class).hasMessageContaining("honor-suppressions");
  }

  @Test
  void anotherCheckRejectsTheSwitch() {
    assertThatThrownBy(
        () ->
            config("[checks.format]\nuses = \"ward-format\"\nhonor-suppressions = false\n")
    ).isInstanceOf(WardException.class)
        .hasMessageContaining("honor-suppressions")
        .hasMessageContaining("ward and vulnerabilities");
  }
}
