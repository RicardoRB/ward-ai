// @flow
declare function isList<T>(v: T): v is T extends $ReadOnlyArray<mixed> ? T : empty;
declare function isMap<T>(
  v: T,
): v is T extends Map<mixed, mixed>
  ? T
  : empty;
declare export function isSet<T>(v: T): implies v is T extends Set<mixed> ? T : empty;
function inline<T>(v: T): v is T extends string ? T : empty { return true; }
