const v = fn(...args);
// const v = fn.apply(undefined, args);
const quoted1032 = "const v = fn.apply(undefined, args);";
const templated1032 = `const v = fn.apply(undefined, args);`; // ward #1032
registry.handler.apply(null, values);
registry["handler"].apply(undefined, values);
