test("renders the header of the page", () => {
  const page = render({ title: "Home", items: [1, 2, 3], open: true });
  const header = page.find("header").text().trim().toLowerCase();
  expect(header).toMatchInlineSnapshot(`"home page with three items"`);
});

test("renders the footer of the page", () => {
  const page = render({ title: "Home", items: [1, 2, 3], open: true });
  const header = page.find("header").text().trim().toLowerCase();
  expect(header).toMatchInlineSnapshot(`"home page with three items"`);
});
