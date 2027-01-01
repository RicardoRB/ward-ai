import { Component, EventEmitter, Input, Output, model } from '@angular/core';

@Component({ selector: 'app-counter', template: '<button></button>' })
export class CounterComponent {
  readonly value = model(0);
  @Input() label = '';
  @Output() closed = new EventEmitter<void>();
  @Output() labelChanged = new EventEmitter<string>();
}

export class Plain {
  @Input() size = 1;
  @Output() sizeChange = new EventEmitter<number>();
}

// @Input() value and @Output() valueChange in a comment
export const note = '@Input() value; @Output() valueChange;';

@Component({ selector: 'app-count', template: '' })
export class CountComponent {
  @Input({ transform: numberAttribute }) count = 0;
  @Output() countChange = new EventEmitter<number>();
}
