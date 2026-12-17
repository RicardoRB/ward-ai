import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

@Component({ selector: 'a-c', template: '', host: { queries: 'x' } })
export class AComponent {}

@Directive({ selector: '[b]' })
export class BDirective {}

const text = '@Component({ queries: {} })';
// @Directive({ queries: { second: 2 } })
