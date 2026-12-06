package dev.ward.infrastructure.rule.catalog;

import static java.nio.file.StandardCopyOption.REPLACE_EXISTING;
import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.JsonTree;
import dev.ward.WardBinary;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;

/**
 * Runs the Rust {@code ward} binary named by {@code ward.binary} on OpenAPI fixtures through its
 * {@code openapi-lint} and {@code openapi-diff} checks, so the live Spectral and oasdiff parity
 * tests compare the tools with the binary, not with the JVM engine (#1058). Each run gets its own
 * project under a temporary directory with a {@code ward.toml} naming one check; every finding is
 * read, notes included ({@code --severity info}).
 */
final class RustOpenApiRuns {
  private static final String SPEC = "api.yaml";
  /** Lists every finding of a check. */
  private static final String ALL_FINDINGS = "0";
  private static final Pattern OPERATION = Pattern.compile("^([A-Z]+) (/\\S*): ");
  private static final String PREFIX = "ward:openapi/";

  private RustOpenApiRuns() {}

  /** Whether the opt-in property names the Rust binary. */
  static boolean configured() {
    return WardBinary.rustConfigured();
  }

  /**
   * One {@code line:column<TAB>message} for each finding of the rule {@code ruleId} when the
   * binary lints {@code file} with only that rule selected.
   */
  static List<String> lint(final String ruleId, final Path file)
      throws IOException, InterruptedException {
    final Path project = Files.createTempDirectory("ward-openapi-lint");
    Files.copy(file, project.resolve(SPEC));
    Files.writeString(
        project.resolve("ward-rules.toml"),
        "version = 1\n\n[select]\npreset = \"none\"\nlanguages = [\"openapi\"]\ninclude = [\""
            + ruleId.substring("ward:".length()).replace('/', '.')
            + "\"]\n",
        StandardCharsets.UTF_8
    );
    Files.writeString(
        project.resolve("ward.toml"),
        "version = 2\n\n[checks.openapi-lint]\nenabled = true\nuses = \"openapi-lint\"\n"
            + "spec = \""
            + SPEC
            + "\"\nrules-file = \"ward-rules.toml\"\n",
        StandardCharsets.UTF_8
    );
    final List<String> found = new ArrayList<>();
    for (final JsonTree finding : findingsAndDelete(project, "openapi-lint")) {
      if (finding.get("rule").asString().equals(ruleId)) {
        found.add(position(finding) + "\t" + finding.get("message").asString());
      }
    }
    return found;
  }

  /**
   * The findings of the binary's {@code openapi-diff} check when {@code base.yaml} is the last
   * commit and {@code revision} the working tree, as {@code id<TAB>method<TAB>path} like {@code
   * BreakingFixtures#operation}: method and path come from the {@code METHOD path: } that starts
   * the message of an operation finding, and are empty otherwise.
   */
  static List<String> breaking(final Path directory, final String revision)
      throws IOException, InterruptedException {
    final Path project = Files.createTempDirectory("ward-openapi-diff");
    Files.copy(directory.resolve("base.yaml"), project.resolve(SPEC));
    Files.writeString(
        project.resolve("ward.toml"),
        "version = 2\n\n[checks.openapi-diff]\nenabled = true\nuses = \"openapi-diff\"\n"
            + "spec = \""
            + SPEC
            + "\"\n",
        StandardCharsets.UTF_8
    );
    git(project, "init", "-q");
    git(project, "add", "-A");
    git(
        project,
        "-c",
        "user.name=ward",
        "-c",
        "user.email=ward@example.invalid",
        "commit",
        "-qm",
        "base"
    );
    Files.copy(directory.resolve(revision), project.resolve(SPEC), REPLACE_EXISTING);
    final List<String> found = new ArrayList<>();
    for (final JsonTree finding : findingsAndDelete(project, "openapi-diff")) {
      found.add(operation(finding));
    }
    return found;
  }

  private static String operation(final JsonTree finding) {
    final String rule = finding.get("rule").asString();
    final Matcher matcher = OPERATION.matcher(finding.get("message").asString());
    final String id = rule.startsWith(PREFIX) ? rule.substring(PREFIX.length()) : rule;
    return matcher.find()
        ? id + "\t" + matcher.group(1) + "\t" + matcher.group(2)
        : id + "\t\t";
  }

  private static String position(final JsonTree finding) {
    return (finding.has("line") ? finding.get("line").asInt() : 0)
        + ":"
        + (finding.has("column") ? finding.get("column").asInt() : 0);
  }

  /** The findings of the one check {@code gate}, then deletes the project. */
  private static List<JsonTree> findingsAndDelete(final Path project, final String gate)
      throws IOException, InterruptedException {
    try {
      return findings(project, gate);
    } finally {
      try (Stream<Path> files = Files.walk(project)) {
        for (final Path file : files.sorted(Comparator.reverseOrder()).toList()) {
          Files.delete(file);
        }
      }
    }
  }

  /**
   * The findings of the one check {@code gate}; fails, with the binary's output, when the check
   * did not run to a result, which is how a part that is not ported yet shows.
   */
  private static List<JsonTree> findings(final Path project, final String gate)
      throws IOException, InterruptedException {
    final Process process =
        new ProcessBuilder(
            WardBinary.rustBinary().toString(),
            "check",
            "--format",
            "json",
            "--max-findings",
            ALL_FINDINGS,
            "--severity",
            "info",
            "-C",
            project.toString()
        )
            .directory(project.toFile())
            .redirectError(ProcessBuilder.Redirect.DISCARD)
            .start();
    final String output =
        new String(process.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
    process.waitFor();
    final JsonTree checks = JsonTree.parse(output).get("checks");
    assertThat(checks.size()).as("checks of the binary in %s:\n%s", project, output).isEqualTo(1);
    final JsonTree check = checks.get(0);
    assertThat(check.get("name").asString()).isEqualTo(gate);
    assertThat(check.get("status").asString())
        .as("status of %s in %s:\n%s", gate, project, output)
        .isIn("PASSED", "FAILED");
    final JsonTree findings = check.get("findings");
    final List<JsonTree> all = new ArrayList<>();
    for (int index = 0; index < findings.size(); index++) {
      all.add(findings.get(index));
    }
    return all;
  }

  private static void git(final Path dir, final String... args)
      throws IOException, InterruptedException {
    final List<String> command = new ArrayList<>(List.of("git"));
    command.addAll(List.of(args));
    final Process process =
        new ProcessBuilder(command)
            .directory(dir.toFile())
            .redirectErrorStream(true)
            .redirectOutput(ProcessBuilder.Redirect.DISCARD)
            .start();
    assertThat(process.waitFor()).as("git %s", String.join(" ", args)).isZero();
  }
}
