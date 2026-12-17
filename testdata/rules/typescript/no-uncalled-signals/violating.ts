import { Component, computed, signal } from '@angular/core';

@Component({ selector: 'app-count', template: '' })
export class CountComponent {
  count = signal(0);
  double = computed(() => this.count() * 2);

  show(): string {
    if (this.count) {
      return 'has';
    }
    const none = !this.double;
    return this.count ? 'yes' : none ? 'no' : 'maybe';
  }

  both(): boolean {
    return !!(this.count && this.double);
  }
}
