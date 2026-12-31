interface Shape { area: number; }
// interface Empty {}
const quoted1032 = "interface Empty {}";
const templated1032 = `interface Empty {}`; // ward #1032
interface Left { a: number }
interface Right { b: number }
interface Both extends Left, Right {}
interface Single extends Root {}
interface Narrow extends Root {}
export interface Augmented {}
export interface Typed<T> {}
export default interface Chosen {}
interface Listed {}
interface Renamed {}
export { Listed, Renamed as Public };
interface Assigned {}
export default Assigned;
export declare interface Declared {}
