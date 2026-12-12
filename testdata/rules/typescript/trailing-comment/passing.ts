// A comment on its own line.
const first = 1;
/* A block comment
   on its own lines. */
const second = 2; // eslint-disable-line no-console
const third = call(/* inline */ first);
const text = "const x = 1; // not a comment";
const other = 'const y = 2; /* not a comment */';
