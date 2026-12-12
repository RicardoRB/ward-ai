import { Component, EventEmitter, Output, output } from "@angular/core";

@Component({ selector: "app-a", template: "" })
export class A {
  closed = output<void>();
  @Output() forwarded = this.closed;
  other = new EventEmitter<void>();
  // @Output() x = new EventEmitter();
  text = "@Output() x = new EventEmitter()";
}
