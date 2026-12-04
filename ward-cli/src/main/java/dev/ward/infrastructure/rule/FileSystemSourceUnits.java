package dev.ward.infrastructure.rule;

import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.rule.ProjectFiles;
import dev.ward.application.gate.AnalysisSourceUnits;
import dev.ward.application.gate.TextRead;
import dev.ward.domain.config.WardException;
import dev.ward.domain.process.CommandExecutor;
import java.io.IOException;
import java.nio.file.FileVisitResult;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.SimpleFileVisitor;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.function.Predicate;
import java.util.logging.Logger;
import java.util.regex.Pattern;
import javax.inject.Inject;

/**
 * Reads source files from the project working tree, skipping build output, hidden folders, files
 * that Git ignores, generated C# files, and JVM files under a Maven or Gradle resource folder,
 * which the build never compiles.
 */
public final class FileSystemSourceUnits implements AnalysisSourceUnits {
  private static final Map<String, AnalysisLanguage> LANGUAGES_BY_EXTENSION =
      Map.ofEntries(
          Map.entry("java", AnalysisLanguage.JAVA),
          Map.entry("kt", AnalysisLanguage.KOTLIN),
          Map.entry("ts", AnalysisLanguage.TYPESCRIPT),
          Map.entry("tsx", AnalysisLanguage.TYPESCRIPT),
          Map.entry("js", AnalysisLanguage.JAVASCRIPT),
          Map.entry("jsx", AnalysisLanguage.JAVASCRIPT),
          Map.entry("mjs", AnalysisLanguage.JAVASCRIPT),
          Map.entry("cjs", AnalysisLanguage.JAVASCRIPT),
          Map.entry("py", AnalysisLanguage.PYTHON),
          Map.entry("swift", AnalysisLanguage.SWIFT),
          Map.entry("rs", AnalysisLanguage.RUST),
          Map.entry("cs", AnalysisLanguage.CSHARP)
      );
  private static final Logger LOGGER = Logger.getLogger(FileSystemSourceUnits.class.getName());
  private static final Set<String> SKIPPED_DIRECTORIES =
      Set.of("target", "build", "dist", "node_modules", "mutants");
  private static final Set<AnalysisLanguage> JVM_LANGUAGES =
      Set.of(AnalysisLanguage.JAVA, AnalysisLanguage.KOTLIN);

  private static final Pattern RESOURCE_FOLDER = Pattern.compile("(^|/)src/[^/]+/resources/");

  /** The manifest, and the XML files of the resource folders whose rules read them. */
  private static final Pattern ANDROID_FILE =
      Pattern.compile(
          "(^|/)(AndroidManifest\\.xml|res/(layout|menu|xml|values|drawable|navigation|color)"
              + "(-[^/]+)?/[^/]+\\.xml)$"
      );

  private final CommandExecutor executor;

  /**
   * Creates the reader that Dagger injects. The executor asks Git which files are ignored.
   *
   * @param executor the command executor
   */
  @Inject
  public FileSystemSourceUnits(final CommandExecutor executor) {
    this.executor = executor;
  }

  @Override
  public List<SourceUnit> read(final Path root, final Set<AnalysisLanguage> languages) {
    if (languages.isEmpty()) {
      return List.of();
    }
    final List<SourceUnit> units = new ArrayList<>();
    final Set<String> ignored = GitIgnoredFiles.of(root, executor);
    try {
      Files.walkFileTree(root, new Collector(root, languages, ignored, units));
    } catch (final IOException exception) {
      throw new WardException("Could not list the source files under " + root + ".", exception);
    }
    units.sort(Comparator.comparing(SourceUnit::path));
    return List.copyOf(units);
  }

  @Override
  public TextRead readText(
      final Path root,
      final List<String> paths,
      final Predicate<String> excluded
  ) {
    return FileSystemTextFiles.read(root, paths, excluded, executor);
  }

  @Override
  public ProjectFiles manifests(final Path root, final Set<String> names) {
    return FileSystemManifests.read(root, names, executor);
  }

  /** Adds each source file in a wanted language to the units. */
  private static final class Collector extends SimpleFileVisitor<Path> {
    private final Path root;
    private final Set<AnalysisLanguage> languages;
    private final Set<String> ignored;
    private final List<SourceUnit> units;

    Collector(
        final Path root,
        final Set<AnalysisLanguage> languages,
        final Set<String> ignored,
        final List<SourceUnit> units
    ) {
      super();
      this.root = root;
      this.languages = languages;
      this.ignored = ignored;
      this.units = units;
    }

    @Override
    public FileVisitResult preVisitDirectory(
        final Path directory,
        final BasicFileAttributes attributes
    ) {
      final boolean skipped =
          !directory.equals(root)
              && (skipsDirectory(nameOf(directory)) || ignored.contains(relative(directory) + "/"));
      return skipped ? FileVisitResult.SKIP_SUBTREE : FileVisitResult.CONTINUE;
    }

    @Override
    public FileVisitResult visitFile(final Path file, final BasicFileAttributes attributes)
        throws IOException {
      final String path = relative(file);
      final AnalysisLanguage language = language(nameOf(file), path);
      if (language != null
          && languages.contains(language)
          && attributes.isRegularFile()
          && !ignored.contains(path)
          && !isJvmResource(language, path)) {
        TextReads.readOrSkip(file, path, LOGGER)
            .filter(text -> !isGeneratedCSharp(language, nameOf(file), text))
            .ifPresent(text -> units.add(new SourceUnit(path, language, text)));
      }
      return FileVisitResult.CONTINUE;
    }

    private String relative(final Path file) {
      return root.relativize(file).toString().replace('\\', '/');
    }
  }

  /** Returns the language of a file by its name, and by its path for Android XML. */
  private static AnalysisLanguage language(final String fileName, final String path) {
    return ANDROID_FILE.matcher(path).find() ? AnalysisLanguage.ANDROID : language(fileName);
  }

  private static boolean isGeneratedCSharp(
      final AnalysisLanguage language,
      final String name,
      final String text
  ) {
    return language == AnalysisLanguage.CSHARP && GeneratedCSharp.is(name, text);
  }

  /** Java or Kotlin under {@code src/<set>/resources} is data for the build, not a source file. */
  private static boolean isJvmResource(final AnalysisLanguage language, final String path) {
    return JVM_LANGUAGES.contains(language) && RESOURCE_FOLDER.matcher(path).find();
  }

  /** Returns the last name of {@code path}, or an empty string for a root with no name. */
  private static String nameOf(final Path path) {
    final Path name = path.getFileName();
    return name == null ? "" : name.toString();
  }

  /**
   * Tells whether a folder is skipped: hidden folders, and build output such as {@code target} or
   * {@code node_modules}.
   *
   * @param name the folder name
   * @return true when the folder and everything under it is skipped
   */
  public static boolean skipsDirectory(final String name) {
    return name.startsWith(".") || SKIPPED_DIRECTORIES.contains(name);
  }

  /**
   * Returns the language of a file name by its extension, or {@code null} when none is known.
   *
   * @param fileName the file name
   * @return the language, or null
   */
  public static AnalysisLanguage language(final String fileName) {
    final int dot = fileName.lastIndexOf('.');
    if (dot < 0) {
      return null;
    }
    return LANGUAGES_BY_EXTENSION.get(fileName.substring(dot + 1).toLowerCase(Locale.ROOT));
  }
}
