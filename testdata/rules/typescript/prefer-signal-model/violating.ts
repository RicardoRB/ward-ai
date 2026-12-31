import { Component, EventEmitter, Input, Output } from '@angular/core';

@Component({ selector: 'app-counter', template: '<button></button>' })
export class CounterComponent {
  @Input() value = 0;
  @Output() valueChange = new EventEmitter<number>();
  @Input() label = '';
}

@Component({ selector: 'app-size', template: '' })
export class SizeComponent {
  @Input({ required: true }) size = 0;
  @Output() sizeChange = new EventEmitter<number>();
}
