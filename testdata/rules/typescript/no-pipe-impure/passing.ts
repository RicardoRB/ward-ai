import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

@Pipe({ name: 'a', pure: true })
export class APipe {}

@Pipe({ name: 'b' })
export class BPipe {}

const other = { pure: false };
const text = 'pure: false';
// @Pipe({ name: 'a', pure: false })
