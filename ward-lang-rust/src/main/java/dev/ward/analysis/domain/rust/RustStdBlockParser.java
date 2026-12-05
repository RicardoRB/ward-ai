package dev.ward.analysis.domain.rust;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Reads the text tables of {@link RustStdBlocks} into maps. */
final class RustStdBlockParser {
  private static final String SLICE_HEADER = "[T]";

  /** One receiver type of the table: its methods and the names of its type arguments. */
  record Block(List<String> vars, Map<String, String> methods) {}

  private RustStdBlockParser() {}

  /** The blocks of the method table by receiver type name. */
  static Map<String, Block> blocks() {
    final Map<String, Block> blocks = new HashMap<>();
    String header = null;
    final List<String> body = new ArrayList<>();
    for (final String line : RustStdBlocks.METHODS.split("\n")) {
      if (!line.isBlank() && !Character.isWhitespace(line.charAt(0))) {
        flush(blocks, header, body);
        header = line.strip();
        body.clear();
      } else {
        body.add(line.strip());
      }
    }
    flush(blocks, header, body);
    return Map.copyOf(blocks);
  }

  private static void flush(
      final Map<String,
      Block> blocks,
      final String header,
      final List<String> body
  ) {
    if (header == null) {
      return;
    }
    final int open = header.indexOf('<');
    final String name = open < 0 ? header : header.substring(0, open);
    blocks.put(blockKey(name), new Block(vars(header, open), pairs(String.join(" ", body))));
  }

  private static List<String> vars(final String header, final int open) {
    if (SLICE_HEADER.equals(header)) {
      return List.of("T");
    }
    return open < 0
        ? List.of()
        : List.of(header.substring(open + 1, header.length() - 1).split(","));
  }

  private static String blockKey(final String name) {
    return SLICE_HEADER.equals(name) ? RustTypes.SLICE : name;
  }

  /** Words of {@code text} read as alternating keys and values. */
  static Map<String, String> pairs(final String text) {
    final String[] words = text.strip().split("\\s+");
    final Map<String, String> map = new HashMap<>();
    for (int index = 0; index + 1 < words.length; index += 2) {
      map.put(words[index], words[index + 1]);
    }
    return Map.copyOf(map);
  }
}
