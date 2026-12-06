package dev.ward;

import static org.assertj.core.api.Assertions.assertThat;

import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/**
 * The Ward executable a process test runs: the Rust binary named by {@code ward.binary} (built from
 * {@code crates/} with {@code cargo build --release -p ward-cli}) when that property is set,
 * otherwise the jar or the GraalVM native image the test named before the Rust port (#1058).
 */
public final class WardBinary {
  /** The property that names the Rust {@code ward} binary. */
  public static final String PROPERTY = "ward.binary";

  private static final String NATIVE_PROPERTY = "ward.native.binary";

  private WardBinary() {}

  /** Whether {@code ward.binary} names an executable. */
  public static boolean rustConfigured() {
    return !System.getProperty(PROPERTY, "").isBlank();
  }

  /** Whether a smoke test has an executable: {@code ward.binary} or {@code ward.native.binary}. */
  public static boolean smokeConfigured() {
    return rustConfigured() || !System.getProperty(NATIVE_PROPERTY, "").isBlank();
  }

  /**
   * The executable a native smoke test runs: {@code ward.binary}, else {@code ward.native.binary}.
   *
   * @throws AssertionError when the named file is not executable
   */
  public static Path smokeBinary() {
    final String named =
        rustConfigured() ? System.getProperty(PROPERTY) : System.getProperty(NATIVE_PROPERTY);
    return executable(Path.of(named).toAbsolutePath());
  }

  /** The Rust binary named by {@code ward.binary}, checked to be executable. */
  public static Path rustBinary() {
    return executable(Path.of(System.getProperty(PROPERTY)).toAbsolutePath());
  }

  /**
   * The command prefix that starts Ward: the Rust binary when {@code ward.binary} is set, otherwise
   * {@code java -jar} with the jar that {@code jarProperty} names, run by {@code java}.
   */
  public static List<String> command(final String java, final String jarProperty) {
    if (rustConfigured()) {
      return List.of(rustBinary().toString());
    }
    final String jar = System.getProperty(jarProperty, "");
    assertThat(jar).as("-D%s or -D%s names the Ward to run", PROPERTY, jarProperty).isNotBlank();
    final List<String> command = new ArrayList<>();
    command.add(java);
    command.add("-jar");
    command.add(Path.of(jar).toAbsolutePath().toString());
    return command;
  }

  /**
   * The command prefix with {@code java} from the {@code PATH}, as {@link #command(String,
   * String)}.
   */
  public static List<String> command(final String jarProperty) {
    return command("java", jarProperty);
  }

  private static Path executable(final Path binary) {
    assertThat(binary)
        .as("%s: build it with cargo build --release -p ward-cli, or native:compile", binary)
        .isExecutable();
    return binary;
  }
}
