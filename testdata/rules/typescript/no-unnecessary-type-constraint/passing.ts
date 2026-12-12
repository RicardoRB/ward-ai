function f<T extends string>(x: T): T { return x; }
class C<U> {}
// function f<T extends any>(x: T): T { return x; }
const quoted1032 = "function f<T extends any>(x: T): T { return x; }";
const templated1032 = `function f<T extends any>(x: T): T { return x; }`; // ward #1032
