test("renders", () => {
  const page = render(1);
  expect(page.head).toMatchInlineSnapshot<Page>(`"one head of the page of the site"`);
  const body = page.find("body");
  expect(body).toMatchInlineSnapshot<Page>(`"one body of the page of the site"`);
  const foot = page.find("foot");
  expect(foot).toMatchInlineSnapshot<Page>(`"one foot of the page of the site"`);
});

test("renders", () => {
  const page = render(1);
  expect(page.head).toMatchInlineSnapshot<Page>(`"two head of the page of the site"`);
  const body = page.find("body");
  expect(body).toMatchInlineSnapshot<Page>(`"two body of the page of the site"`);
  const foot = page.find("foot");
  expect(foot).toMatchInlineSnapshot<Page>(`"two foot of the page of the site"`);
});
