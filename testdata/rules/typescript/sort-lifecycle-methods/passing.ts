import { Component, OnDestroy, OnInit } from '@angular/core';

@Component({ selector: 'app-clock', template: '<p>tick</p>' })
export class ClockComponent implements OnInit, OnDestroy {
  ngOnInit(): void {
    this.start();
  }

  private start(): void {}
  private stop(): void {}

  ngOnDestroy(): void {
    this.stop();
  }
}

export class Plain {
  ngOnDestroy(): void {}
  ngOnInit(): void {}
}

// ngOnDestroy before ngOnInit in a comment
export const note = 'ngOnDestroy(): void {} ngOnInit(): void {}';
