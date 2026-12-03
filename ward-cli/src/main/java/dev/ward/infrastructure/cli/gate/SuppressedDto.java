package dev.ward.infrastructure.cli.gate;

import dev.ward.domain.gate.Finding;
import dev.ward.domain.gate.SuppressedFinding;
import java.util.List;
import org.apache.fory.json.annotation.JsonProperty;
import org.apache.fory.json.annotation.JsonType;

/**
 * A finding that the project's own reviewed suppression covers, in the report schema. It does not
 * count toward the gate's status. {@code suppressedBy} says where the project suppressed it, and
 * {@code reason} is the reason that suppression gives; it is omitted when there is none.
 */
@JsonType
public final class SuppressedDto {
  public String tool;
  public String rule;
  public String severity;
  public String message;
  public String file;
  public Integer line;
  public Integer column;
  public String suppressedBy;

  @JsonProperty(include = JsonProperty.Include.NON_EMPTY)
  public String reason;

  static List<SuppressedDto> allOf(final List<SuppressedFinding> findings) {
    return findings.stream().map(SuppressedDto::from).toList();
  }

  private static SuppressedDto from(final SuppressedFinding suppressed) {
    final Finding finding = suppressed.finding();
    final SuppressedDto dto = new SuppressedDto();
    dto.tool = finding.tool();
    dto.rule = finding.ruleId();
    dto.severity = finding.severity().label();
    dto.message = finding.message();
    dto.file = finding.file();
    dto.line = finding.line();
    dto.column = finding.column();
    dto.suppressedBy = suppressed.suppressedBy();
    dto.reason = suppressed.reason();
    return dto;
  }
}
