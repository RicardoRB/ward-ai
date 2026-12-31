test("renders the header", () => {
  expect(header()).toMatchInlineSnapshot(`
    "the home page lists
     one item and then
     two more items"
  `);
});

it("renders the footer", async () => {
  await expect(footer("left")).resolves.toMatchInlineSnapshot(`
    "the home page lists
     one item and then
     two more items"
  `);
});

describe("errors", () => {
  expect(() => load(1)).toThrowErrorMatchingInlineSnapshot(`"the file of the page is missing and cannot be read"`);
  expect(async () => save()).toThrowErrorMatchingInlineSnapshot(`"the file of the page is missing and cannot be read"`);
});
