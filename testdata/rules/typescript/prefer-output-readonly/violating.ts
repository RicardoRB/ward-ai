import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

@Component({ selector: 'a-c', template: '' })
export class AComponent {
  @Output() saved = new EventEmitter<void>();
  @Output() public closed = new EventEmitter<void>();
}
