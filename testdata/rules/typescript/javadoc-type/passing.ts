/**
 * A box.
 * @template T the content
 * @template {object} U the extra
 */
export class Box<T, U extends object> {}

/**
 * A pair.
 * @template A, B the two sides
 */
export interface Pair<A, B> {}

/**
 * An identifier.
 * @typeParam T the brand
 */
export type Id<T> = T;

/**
 * No type parameters, so no tags are needed.
 */
export class Plain {}

export class Undocumented<T> {}

// @template Z in a comment
export const text = '/** @template Z */';
