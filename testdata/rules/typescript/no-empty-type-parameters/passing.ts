interface Baz {}
type Qux<T> = { bar: T };
// interface Foo<> {}
const quoted1032 = "interface Foo<> {}";
const templated1032 = `interface Foo<> {}`; // ward #1032
