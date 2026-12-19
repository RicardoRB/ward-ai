import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

@Directive({ selector: '[a]' })
export class AHighlightDirective {}

@Component({ selector: 'b-c', template: '' })
export class BComponent {}

const text = '@Directive() class AHighlight {}';
// @Directive() class AHighlight {}
