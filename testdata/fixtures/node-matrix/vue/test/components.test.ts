import { mount } from "@vue/test-utils";
import { describe, expect, it } from "vitest";
import App from "../src/App.vue";
import HelloWorld from "../src/components/HelloWorld.vue";
import TheWelcome from "../src/components/TheWelcome.vue";
import WelcomeItem from "../src/components/WelcomeItem.vue";
import IconCommunity from "../src/components/icons/IconCommunity.vue";
import IconDocumentation from "../src/components/icons/IconDocumentation.vue";
import IconEcosystem from "../src/components/icons/IconEcosystem.vue";
import IconSupport from "../src/components/icons/IconSupport.vue";
import IconTooling from "../src/components/icons/IconTooling.vue";

const WELCOME_ITEMS = 5;

const ICONS = {
  community: IconCommunity,
  documentation: IconDocumentation,
  ecosystem: IconEcosystem,
  support: IconSupport,
  tooling: IconTooling,
};

describe("components", () => {
  it("renders the greeting from the message prop", () => {
    const wrapper = mount(HelloWorld, { props: { msg: "Hello matrix" } });

    expect(wrapper.get("h1").text()).toBe("Hello matrix");
  });
});

describe("welcome item", () => {
  it("renders each welcome item with its heading and icon slot", () => {
    const slots = { heading: "Heading", icon: '<span class="icon">i</span>' };
    const wrapper = mount(WelcomeItem, { slots });

    expect(wrapper.get("h3").text()).toBe("Heading");
    expect(wrapper.find(".icon").exists()).toBe(true);
  });
});

describe("welcome list", () => {
  it("lists the five welcome items", () => {
    const wrapper = mount(TheWelcome);

    expect(wrapper.findAll(".item")).toHaveLength(WELCOME_ITEMS);
    expect(wrapper.text()).toContain("Documentation");
  });
});

describe("app", () => {
  it("composes the header and the welcome section", () => {
    const wrapper = mount(App);

    expect(wrapper.text()).toContain("You did it!");
    expect(wrapper.findAll(".item")).toHaveLength(WELCOME_ITEMS);
  });
});

describe("icons", () => {
  it.each(Object.entries(ICONS))("renders the %s icon as an svg", (_name, icon) => {
    expect(mount(icon).find("svg").exists()).toBe(true);
  });
});
