interface Empty {}
interface Root { a: number }
interface Alone {}
interface Kept {}
export { Kept as Other } from './other';
export const unrelated = 1;
