import { Component, DestroyRef, inject, OnInit } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { interval } from 'rxjs';

@Component({ selector: 'app-timer', template: '' })
export class TimerComponent implements OnInit {
  private readonly destroyRef = inject(DestroyRef);
  private readonly ticks = interval(1000).pipe(takeUntilDestroyed());

  constructor() {
    interval(500).pipe(takeUntilDestroyed()).subscribe();
  }

  ngOnInit(): void {
    interval(1000).pipe(takeUntilDestroyed(this.destroyRef)).subscribe();
    this.ticks.subscribe();
    // takeUntilDestroyed() inside a comment
    console.log('takeUntilDestroyed()');
  }
}

export function watch(): void {
  interval(10).pipe(takeUntilDestroyed()).subscribe();
}

export class Deferred {
  run(injector: Injector) {
    runInInjectionContext(injector, () => {
      source.pipe(takeUntilDestroyed()).subscribe();
    });
  }
  static providers() {
    return [{ provide: TOKEN, useFactory: () => source.pipe(takeUntilDestroyed()) }];
  }
}
