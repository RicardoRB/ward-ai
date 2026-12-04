package dev.ward.domain.buildpolicy;

/** What a build file declares. */
public enum DeclarationKind {
  PLUGIN,
  DEPENDENCY,
  BUILD_REQUIREMENT,
  /** A field of the Cargo package metadata that is missing; the section names the field. */
  PACKAGE_METADATA,
  /** A feature of a Cargo package. */
  FEATURE,
  /** A Cargo dependency of a registry that asks for any version, written {@code *}. */
  REGISTRY_WILDCARD,
  /** A package that {@code Cargo.lock} resolves, with its version. */
  LOCKED_PACKAGE;

  /** Returns whether a declaration of this kind asks for a version, as a requirement does. */
  public boolean requestsVersion() {
    return this == PLUGIN || this == DEPENDENCY || this == BUILD_REQUIREMENT;
  }
}
