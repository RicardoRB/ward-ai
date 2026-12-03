package dev.ward.application.gate;

import dev.ward.analysis.domain.ir.AnalysisFinding;
import dev.ward.analysis.domain.port.AnalysisCache;
import java.util.List;
import java.util.Optional;
import java.util.function.Supplier;

/**
 * Keeps the result of each whole-project component of a run under a key that names everything the
 * component reads, so a run in which none of it changed reads the stored findings instead of
 * computing them again. A result is stored only when the run was complete, as for the unit results,
 * so a stored result always came from a complete analysis. A stored value that is corrupt or from
 * another format is computed again.
 */
final class ProjectResults {
  private final AnalysisCache cache;
  private final AnalysisResultCodec codec;
  private final boolean store;
  private final StageLog log;

  ProjectResults(
      final AnalysisCache cache,
      final AnalysisResultCodec codec,
      final boolean store,
      final StageLog log
  ) {
    this.cache = cache;
    this.codec = codec;
    this.store = store;
    this.log = log;
  }

  /**
   * The findings stored under {@code key}, or the ones {@code compute} gives, which are stored.
   *
   * @param component the name of the component, for the diagnostic log
   */
  List<AnalysisFinding> reuse(
      final String component,
      final String key,
      final Supplier<List<AnalysisFinding>> compute
  ) {
    final long started = System.nanoTime();
    final Optional<List<AnalysisFinding>> stored =
        cache.read(key).flatMap(value -> codec.decode(key, value));
    if (stored.isPresent()) {
      log.stage("project-wide " + component + " reused", started);
      return stored.get();
    }
    final List<AnalysisFinding> computed = compute.get();
    if (store) {
      cache.write(key, codec.encode(key, computed));
    }
    log.stage("project-wide " + component + " computed", started);
    return computed;
  }
}
