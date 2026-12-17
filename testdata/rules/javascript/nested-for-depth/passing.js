// for (;;) { for (;;) { for (;;) {} } } in a comment
const note = "for (;;) { for (;;) { for (;;) {} } }";
function a(rows) {
  for (const row of rows) {
    for (const cell of row) {
      run(cell);
    }
  }
  for (const row of rows) {
    run(row);
  }
}
