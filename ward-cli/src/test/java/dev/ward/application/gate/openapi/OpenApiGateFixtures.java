package dev.ward.application.gate.openapi;

import dev.ward.domain.FakeCommandExecutor;
import dev.ward.domain.config.GateConfiguration;
import dev.ward.domain.config.OpenApiGateOptions;
import dev.ward.domain.gate.ProjectFiles;
import dev.ward.domain.gate.QualityGate;
import dev.ward.domain.gate.RevisionFiles;
import dev.ward.domain.gate.RevisionReadException;
import dev.ward.domain.process.CommandExecutor;
import dev.ward.domain.project.BuildTool;
import dev.ward.domain.project.Framework;
import dev.ward.domain.project.Language;
import dev.ward.domain.project.Project;
import java.nio.file.Path;
import java.time.Clock;
import java.time.Instant;
import java.time.ZoneOffset;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;

/** In-memory Git, working tree, and environment for OpenAPI gate tests. */
final class OpenApiGateFixtures {
  static final String SPEC = "src/main/resources/openapi.yml";
  static final String HEAD_SHA = "a".repeat(40);
  static final String BASE_SHA = "b".repeat(40);
  static final String PARENT_SHA = "c".repeat(40);
  static final Project PROJECT =
      new Project(Path.of("/project"), Language.JAVA, BuildTool.MAVEN, Framework.SPRING_BOOT);
  static final List<String> NO_COMMAND = List.of();
  static final Clock CLOCK = Clock.fixed(Instant.parse("2026-11-12T00:00:00Z"), ZoneOffset.UTC);
  static final String DOCUMENT =
      """
      openapi: 3.0.3
      info: {title: t, version: '1'}
      paths:
        /pets:
          get:
            responses:
              '200': {description: ok}
          post:
            responses:
              '200': {description: ok}
      """;

  final Map<String, String> revisions = new HashMap<>();
  final Set<String> committedFiles = new HashSet<>();
  final Map<String, String> workingTree = new HashMap<>();
  final Map<String, String> committedContents = new HashMap<>();
  boolean unreadable;
  Optional<String> mergeBase = Optional.empty();

  /** A working tree containing the spec, committed at {@code HEAD}. */
  static OpenApiGateFixtures committedSpec() {
    final OpenApiGateFixtures fixtures = new OpenApiGateFixtures();
    fixtures.workingTree.put(SPEC, DOCUMENT);
    fixtures.revisions.put("HEAD", HEAD_SHA);
    fixtures.committedFiles.add(HEAD_SHA + ":" + SPEC);
    fixtures.committedContents.put(HEAD_SHA + ":" + SPEC, DOCUMENT);
    return fixtures;
  }

  QualityGate gate(final String id, final List<String> command, final CommandExecutor executor) {
    return gates(executor)
        .create(
            id,
            new GateConfiguration(
                id,
                id,
                true,
                command,
                Set.of("ci"),
                null,
                new OpenApiGateOptions(SPEC, null),
                null,
                null,
                null,
                null,
                List.of(),
                null,
                null,
                null,
                null,
                null,
                null,
                null,
                null,
                null,
                null,
                null,
                true,
                false
            ),
            PROJECT
        );
  }

  QualityGate gate(final String id, final List<String> command) {
    return gate(id, command, new FakeCommandExecutor(0, "", ""));
  }

  OpenApiGates gates(final CommandExecutor executor) {
    return new OpenApiGates(
        revisionFiles(),
        new ProjectFiles() {
          @Override
          public boolean exists(final Path root, final String path) {
            return workingTree.containsKey(path);
          }

          @Override
          public boolean contains(final Path root, final String path, final String text) {
            return workingTree.getOrDefault(path, "").contains(text);
          }

          @Override
          public Optional<String> read(final Path root, final String path) {
            return Optional.ofNullable(workingTree.get(path));
          }
        },
        null,
        CLOCK
    );
  }

  private RevisionFiles revisionFiles() {
    return new RevisionFiles() {
      @Override
      public Optional<String> resolve(final Path root, final String revision) {
        return Optional.ofNullable(revisions.get(revision));
      }

      @Override
      public Optional<String> mergeBase(final Path root, final String first, final String second) {
        return mergeBase;
      }

      @Override
      public boolean exists(final Path root, final String commit, final String path) {
        return committedFiles.contains(commit + ":" + path);
      }

      @Override
      public List<String> files(final Path root, final String commit, final String directory) {
        return List.of();
      }

      @Override
      public Optional<String> read(final Path root, final String commit, final String path) {
        if (unreadable) {
          throw new RevisionReadException("git failed");
        }
        return Optional.ofNullable(committedContents.get(commit + ":" + path));
      }

      @Override
      public List<String> tagsReachableFrom(final Path root, final String commit) {
        return List.of();
      }

      @Override
      public List<String> tagsAt(final Path root, final String commit) {
        return List.of();
      }

      @Override
      public boolean isShallow(final Path root) {
        return false;
      }
    };
  }
}
