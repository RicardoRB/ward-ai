test("renders", () => {
  const page = render(1);
  expect(page.head).toMatchInlineSnapshot(`"the head of the page"`);
  const body = page.find("body");
  expect(body).toMatchInlineSnapshot(`"the body of the page"`);
  const foot = page.find("foot");
  expect(foot).toMatchInlineSnapshot(`"the foot of the page"`);
});

test("renders", () => {
  const page = render(1);
  expect(page.head).toMatchInlineSnapshot(`"the head of the page"`);
  const body = page.find("body");
  expect(body).toMatchInlineSnapshot(`"the body of the page"`);
  const foot = page.find("foot");
  expect(foot).toMatchInlineSnapshot(`"the foot of the page"`);
});
