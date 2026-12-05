package dev.ward.analysis.domain.swift;

/** The kinds of member of a Swift type, in the order SwiftLint's default declares them. */
enum SwiftTypeContent {
  CASE("case"),
  TYPE_ALIAS("type alias"),
  SUBTYPE("nested type"),
  TYPE_PROPERTY("type property"),
  INSTANCE_PROPERTY("instance property"),
  IB_INSPECTABLE("inspectable property"),
  IB_OUTLET("outlet"),
  INITIALIZER("initializer"),
  TYPE_METHOD("type method"),
  LIFE_CYCLE("view life-cycle method"),
  ACTION("action"),
  OTHER_METHOD("method"),
  SUBSCRIPT("subscript"),
  DEINITIALIZER("deinitializer");

  private final String label;

  SwiftTypeContent(final String label) {
    this.label = label;
  }

  /** The name of the kind in a finding's message. */
  String label() {
    return label;
  }
}
