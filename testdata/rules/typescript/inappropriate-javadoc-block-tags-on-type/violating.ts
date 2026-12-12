/**
 * The shape of a user.
 * @param name the name
 */
export interface User {
  name: string;
}

/**
 * The colors.
 * @returns nothing
 */
export enum Color {
  Red,
  Green,
}

/**
 * An id.
 * @throws never
 */
export type Id = string;
