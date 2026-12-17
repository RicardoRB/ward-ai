/**
 * The shape of a user.
 */
export interface User {
  name: string;
}

/**
 * A callback type.
 * @param value what to handle
 */
export type Handler = (value: number) => void;

/**
 * A callable interface.
 * @param value what to handle
 * @returns the result
 */
export interface Transform {
  (value: number): number;
}

/**
 * A class may document its constructor here.
 * @param name the name
 */
export class Person {
  constructor(public name: string) {}
}

// @returns in a line comment
export enum Color {
  Red,
}
export const text = '/** @param in a string */';
