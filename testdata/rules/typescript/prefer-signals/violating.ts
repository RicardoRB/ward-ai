import { Component, Input, Output, EventEmitter, ViewChild } from '@angular/core';

@Component({ selector: 'app-a', template: '' })
export class A {
  @Input() name = '';
  @Output() done = new EventEmitter<void>();
  @ViewChild('box') box: unknown;
}
