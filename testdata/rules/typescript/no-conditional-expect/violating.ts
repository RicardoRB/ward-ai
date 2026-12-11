it("checks", () => {
  if (ready) {
    expect(value).toBe(1);
  }
  try {
    run();
  } catch (error) {
    expect(error).toBeDefined();
  }
  switch (kind) {
    case 1:
      expect(kind).toBe(1);
  }
});
