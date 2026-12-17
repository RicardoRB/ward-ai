import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

const forward = 1;
const other = forwardRefs(() => 1);
const text = 'forwardRef(() => AService)';
// forwardRef(() => AService)
