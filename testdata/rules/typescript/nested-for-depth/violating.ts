function a(rows) {
  for (const row of rows) {
    for (const cell of row) {
      for (const part of cell) {
        run(part);
      }
    }
  }
}
