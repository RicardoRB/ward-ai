let value: { a: number } = { a: 1 };
// let value: {} = 1;
const quoted1032 = "let value: {} = 1;";
const templated1032 = `let value: {} = 1;`; // ward #1032
type Hint = 'a' | 'b' | (string & {});
type Present<T> = T & {};
type Both<T> = T & {} & string;
type Lead<T> = {} & T;
