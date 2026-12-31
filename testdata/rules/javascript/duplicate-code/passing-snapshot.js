test("renders", () => {
  const page = render(1);
  expect(page.head).toMatchInlineSnapshot(`"one head of the page of the site"`);
  const body = page.find("body");
  expect(body).toMatchInlineSnapshot(`"one body of the page of the site"`);
  const foot = page.find("foot");
  expect(foot).toMatchInlineSnapshot(`"one foot of the page of the site"`);
});

test("renders", () => {
  const page = render(1);
  expect(page.head).toMatchInlineSnapshot(`"two head of the page of the site"`);
  const body = page.find("body");
  expect(body).toMatchInlineSnapshot(`"two body of the page of the site"`);
  const foot = page.find("foot");
  expect(foot).toMatchInlineSnapshot(`"two foot of the page of the site"`);
});
