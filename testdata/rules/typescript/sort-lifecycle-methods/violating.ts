import { Component, OnDestroy, OnInit } from '@angular/core';

@Component({ selector: 'app-clock', template: '<p>tick</p>' })
export class ClockComponent implements OnInit, OnDestroy {
  ngOnDestroy(): void {
    this.stop();
  }

  ngOnInit(): void {
    this.start();
  }

  private start(): void {}
  private stop(): void {}
}
