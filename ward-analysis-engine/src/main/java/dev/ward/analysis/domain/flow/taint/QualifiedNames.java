package dev.ward.analysis.domain.flow.taint;

import java.util.Collection;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

/**
 * The methods that a call is named after, by the name of the call and the qualifier it uses. The
 * methods are grouped by name once; a name and qualifier pair is read the first time a call asks
 * for it, so a method whose name no call has costs nothing, and a name that many types share costs
 * one pass per qualifier that a call uses. One instance belongs to one file and one thread.
 */
final class QualifiedNames {
  private final Map<String, List<LocalMethod>> byName;
  private final Map<String, List<LocalMethod>> known = new HashMap<>();

  QualifiedNames(final Collection<LocalMethod> methods) {
    this.byName = methods.stream().collect(Collectors.groupingBy(LocalMethod::name));
  }

  /** The methods named {@code name} that a call with this qualifier can name. */
  List<LocalMethod> of(final String name, final String qualifier) {
    return known.computeIfAbsent(
        name + '\0' + qualifier,
        key -> byName.getOrDefault(name, List.of()).stream()
            .filter(method -> method.qualifiers().contains(qualifier))
            .toList()
    );
  }
}
