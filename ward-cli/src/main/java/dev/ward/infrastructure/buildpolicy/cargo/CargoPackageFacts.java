package dev.ward.infrastructure.buildpolicy.cargo;

import dev.ward.domain.buildpolicy.BuildEcosystem;
import dev.ward.domain.buildpolicy.BuildFileException;
import dev.ward.domain.buildpolicy.Declaration;
import dev.ward.domain.buildpolicy.DeclarationKind;
import dev.ward.infrastructure.buildpolicy.BuildPaths;
import dev.ward.infrastructure.buildpolicy.TomlLines;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.tomlj.Toml;
import org.tomlj.TomlArray;
import org.tomlj.TomlParseResult;
import org.tomlj.TomlTable;

/**
 * What a Cargo manifest and its lockfile say about the package itself: the metadata it is missing,
 * its features and the crates that {@code Cargo.lock} resolves.
 */
final class CargoPackageFacts {
  private static final String PACKAGE = "package";
  private static final String LOCKFILE = "Cargo.lock";
  private static final List<String> REQUIRED = List.of(
      "description",
      "repository",
      "keywords",
      "categories"
  );
  private static final String LICENSE = "license";
  private static final String LICENSE_FILE = "license-file";
  private static final String EITHER_LICENSE = "license or license-file";

  private CargoPackageFacts() {}

  /** The build file and the 1-based line that a declaration comes from. */
  private record Place(String file, int line) {}

  /** The missing metadata fields of a package that can be published, one declaration each. */
  static List<Declaration> metadata(final TomlParseResult toml, final String file) {
    final TomlTable table = toml.getTable(PACKAGE);
    if (table == null || unpublished(table)) {
      return List.of();
    }
    final String name = table.isString("name") ? table.getString("name") : "";
    final Place place = new Place(file, TomlLines.of(toml, List.of(PACKAGE)));
    final List<String> missing = new ArrayList<>();
    REQUIRED.stream().filter(field -> !present(table, field)).forEach(missing::add);
    if (!present(table, LICENSE) && !present(table, LICENSE_FILE)) {
      missing.add(EITHER_LICENSE);
    }
    return missing.stream()
        .map(
            field ->
                declaration(
                    DeclarationKind.PACKAGE_METADATA,
                    name,
                    "",
                    PACKAGE + "." + field,
                    place
                )
        )
        .toList();
  }

  /** The features of the package, one declaration each. */
  static List<Declaration> features(final TomlParseResult toml, final String file) {
    final TomlTable table = toml.getTable("features");
    if (table == null) {
      return List.of();
    }
    return table.keySet().stream()
        .map(
            key ->
                declaration(
                    DeclarationKind.FEATURE,
                    key,
                    "",
                    "features",
                    new Place(file, TomlLines.of(table, List.of(key)))
                )
        )
        .toList();
  }

  /**
   * The packages of {@code Cargo.lock} in {@code dir}, none when there is no lockfile.
   *
   * @throws BuildFileException if the lockfile is not valid TOML
   */
  static List<Declaration> locked(final Path root, final String dir) {
    final Path path = BuildPaths.file(root, dir, LOCKFILE);
    if (!Files.isRegularFile(path)) {
      return List.of();
    }
    final String shown = BuildPaths.relative(dir, LOCKFILE);
    final TomlParseResult lock = Toml.parse(BuildPaths.read(path, shown));
    if (lock.hasErrors()) {
      throw new BuildFileException(
          shown,
          "not valid TOML: " + lock.errors().getFirst().getMessage()
      );
    }
    final TomlArray packages = lock.getArrayOrEmpty(PACKAGE);
    final List<Declaration> found = new ArrayList<>();
    for (int index = 0; index < packages.size(); index++) {
      final TomlTable entry = packages.getTable(index);
      if (entry.isString("name") && entry.isString("version")) {
        found.add(
            declaration(
                DeclarationKind.LOCKED_PACKAGE,
                entry.getString("name"),
                entry.getString("version"),
                PACKAGE,
                new Place(shown, TomlLines.of(packages, index))
            )
        );
      }
    }
    return found;
  }

  /** The declaration of a crate from a registry that asks for any version. */
  static Declaration wildcard(
      final String name,
      final String section,
      final String file,
      final int line
  ) {
    return declaration(
        DeclarationKind.REGISTRY_WILDCARD,
        name,
        "*",
        section,
        new Place(file, line)
    );
  }

  private static Declaration declaration(
      final DeclarationKind kind,
      final String name,
      final String version,
      final String section,
      final Place place
  ) {
    return new Declaration(
        BuildEcosystem.CARGO,
        kind,
        name,
        version.isEmpty() ? null : version,
        section,
        name,
        place.file(),
        place.line(),
        Declaration.Flag.NONE
    );
  }

  /** {@code publish = false} or an empty registry list keeps the package off every registry. */
  private static boolean unpublished(final TomlTable table) {
    final Object publish = table.get(List.of("publish"));
    return Boolean.FALSE.equals(publish) || publish instanceof TomlArray list && list.isEmpty();
  }

  // shortcut: a value inherited from the workspace (`field.workspace = true`) counts as present, as
  // the workspace table is not read; upgrade when a workspace that lacks the field is reported.
  private static boolean present(final TomlTable table, final String field) {
    final Object value = table.get(List.of(field));
    if (value instanceof String text) {
      return !text.isBlank();
    }
    if (value instanceof TomlArray array) {
      return !array.isEmpty();
    }
    return value != null;
  }
}
