import { experimental_AstroContainer as AstroContainer } from "astro/container";
import { describe, expect, it } from "vitest";
import Greeting from "../src/components/Greeting.astro";

/**
 * Renders the Greeting component to HTML.
 *
 * @param name the value of the name prop
 * @returns the rendered HTML
 */
async function render(name: string): Promise<string> {
  const container = await AstroContainer.create();
  return container.renderToString(Greeting, { props: { name } });
}

describe("Greeting.astro", () => {
  it("renders the greeting for the name prop", async () => {
    expect(await render("Ada")).toContain("Hello, Ada");
  });
});
