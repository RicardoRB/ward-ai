import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

@Component({
  selector: 'a-c',
  template: '',
  encapsulation: ViewEncapsulation.Emulated,
})
export class AComponent {}

const other = { encapsulation: ViewEncapsulation.None };
const text = 'encapsulation: ViewEncapsulation.None';
// encapsulation: ViewEncapsulation.None
