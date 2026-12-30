



































































































import { Shade, readSide, settings } from './settings';

export function fromFact(): number {
  switch (readSide()) {
    case 'left':
      return 1;
  }
  return 0;
}

export function shade(value: Shade): number {
  switch (value) {
    case Shade.Light:
      return 1;
  }
  return 0;
}

export function open(): number {
  switch (settings.format) {
    case 'json':
      return 1;
  }
  return 0;
}
