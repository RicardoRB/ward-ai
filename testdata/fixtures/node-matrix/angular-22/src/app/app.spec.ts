import { TestBed } from "@angular/core/testing";
import { AppComponent } from "./app.js";

/** Declares the component under test in a fresh testing module. */
async function configure(): Promise<void> {
  await TestBed.configureTestingModule({ imports: [AppComponent] }).compileComponents();
}

describe("AppComponent creation", () => {
  beforeEach(configure);

  it("should create the app", () => {
    const fixture = TestBed.createComponent(AppComponent);
    expect(fixture.componentInstance).toBeTruthy();
  });
});

describe("AppComponent rendering", () => {
  beforeEach(configure);

  it("should render title", async () => {
    const fixture = TestBed.createComponent(AppComponent);
    await fixture.whenStable();
    const compiled = fixture.nativeElement as HTMLElement;
    expect(compiled.querySelector("h1")?.textContent).toContain("Hello, app");
  });
});
