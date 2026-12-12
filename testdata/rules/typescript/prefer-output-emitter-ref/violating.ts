import { Component, EventEmitter, Output } from "@angular/core";

@Component({ selector: "app-a", template: "" })
export class A {
  @Output() closed = new EventEmitter<void>();
  @Output() changed: EventEmitter<string> = new EventEmitter();
}
