import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

@Component({ selector: 'a-c', template: '' })
export class AComponent {
  @Output() readonly saved = new EventEmitter<void>();
  @Output() public readonly closed = new EventEmitter<void>();
  plain = new EventEmitter<void>();
  text = '@Output() saved';
  // @Output() saved = new EventEmitter<void>();
}
