import { Component, OnInit } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { interval } from 'rxjs';

@Component({ selector: 'app-timer', template: '' })
export class TimerComponent implements OnInit {
  ngOnInit(): void {
    interval(1000).pipe(takeUntilDestroyed()).subscribe();
  }
}

export class Lost {
  run(injector: Injector) {
    runInInjectionContext(injector, () => {
      setTimeout(() => source.pipe(takeUntilDestroyed()));
    });
    runInInjectionContext(injector, async () => {
      await ready;
      source.pipe(takeUntilDestroyed());
    });
  }
}
