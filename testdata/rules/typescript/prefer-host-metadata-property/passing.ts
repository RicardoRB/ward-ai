import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

@Component({ selector: 'a-c', template: '', host: { '[class.on]': 'on' } })
export class AComponent {
  on = true;
  text = '@HostBinding() on';
  // @HostListener('click') clicked() {}
}
