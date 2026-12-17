import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

@Component({ selector: 'a-c', template: '' })
export class AComponent {
  @Attribute('title') field = '';
  constructor(title: string) {}
}

const text = "@Attribute('title')";
// constructor(@Attribute('title') title: string) {}
