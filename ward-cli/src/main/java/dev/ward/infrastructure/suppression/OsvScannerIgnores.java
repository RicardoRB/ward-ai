package dev.ward.infrastructure.suppression;

import dev.ward.domain.suppression.AdvisoryIgnore;
import dev.ward.domain.suppression.AdvisoryIgnores;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.OffsetDateTime;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.logging.Level;
import java.util.logging.Logger;
import java.util.stream.IntStream;
import java.util.stream.Stream;
import javax.inject.Inject;
import org.tomlj.Toml;
import org.tomlj.TomlArray;
import org.tomlj.TomlParseResult;
import org.tomlj.TomlTable;

/**
 * Reads the {@code [[IgnoredVulns]]} tables of the {@code osv-scanner.toml} files of a project: the
 * one at the project root and the one beside the file that declares the package. Each entry has an
 * {@code id}, an optional {@code reason} and an optional {@code ignoreUntil} date. A file that
 * cannot be read or parsed ignores nothing, and an entry without an {@code id}, or whose {@code
 * ignoreUntil} is not a date, is skipped: an ignore that cannot be dated is not honored.
 */
public final class OsvScannerIgnores implements AdvisoryIgnores {
  /** The file name the OSV scanner reads. */
  public static final String FILE_NAME = "osv-scanner.toml";

  private static final Logger LOGGER = Logger.getLogger(OsvScannerIgnores.class.getName());
  private static final String TABLE = "IgnoredVulns";
  private static final String UNTIL = "ignoreUntil";

  /** Creates the reader. */
  @Inject
  public OsvScannerIgnores() {}

  @Override
  public List<AdvisoryIgnore> read(final Path root, final String directory) {
    final List<String> files = new ArrayList<>(List.of(FILE_NAME));
    if (!directory.isEmpty()) {
      files.add(directory + "/" + FILE_NAME);
    }
    return files.stream().flatMap(file -> entries(root, file)).toList();
  }

  private static Stream<AdvisoryIgnore> entries(final Path root, final String file) {
    final Path path = root.resolve(file).normalize();
    if (!path.startsWith(root.normalize()) || !Files.isRegularFile(path)) {
      return Stream.empty();
    }
    try {
      final TomlParseResult toml = Toml.parse(path);
      return toml.hasErrors() ? invalid() : tables(toml.getArray(TABLE), file);
    } catch (IOException e) {
      LOGGER.log(Level.INFO, "event=osv-scanner-config outcome=unreadable");
      return Stream.empty();
    }
  }

  private static Stream<AdvisoryIgnore> invalid() {
    LOGGER.log(Level.INFO, "event=osv-scanner-config outcome=invalid");
    return Stream.empty();
  }

  private static Stream<AdvisoryIgnore> tables(final TomlArray array, final String file) {
    return Optional.ofNullable(array).stream()
        .flatMap(
            tables ->
                IntStream.range(0, tables.size())
                    .filter(tables::isTable)
                    .mapToObj(index -> entry(tables.getTable(index), file))
                    .flatMap(Optional::stream)
        );
  }

  private static Optional<AdvisoryIgnore> entry(final TomlTable table, final String file) {
    final String id = table.isString("id") ? table.getString("id") : "";
    final String reason = table.isString("reason") ? table.getString("reason") : "";
    final Optional<LocalDate> until = until(table);
    final boolean unreadableDate = table.contains(UNTIL) && until.isEmpty();
    return id.isBlank() || unreadableDate
        ? Optional.empty()
        : Optional.of(new AdvisoryIgnore(id.strip(), reason.strip(), until, file));
  }

  private static Optional<LocalDate> until(final TomlTable table) {
    final Object value = table.get(UNTIL);
    return switch (value) {
      case LocalDate date -> Optional.of(date);
      case LocalDateTime time -> Optional.of(time.toLocalDate());
      case OffsetDateTime time -> Optional.of(time.toLocalDate());
      case null, default -> Optional.empty();
    };
  }
}
