import { readKind, type Kind } from './kinds';

export function fromCall(): number {
  switch (readKind()) {
    case 'a':
      return 1;
  }
  return 0;
}

export function fromImport(kind: Kind): number {
  switch (kind) {
    case 'a':
      return 1;
  }
  return 0;
}

export function fromMember(event: MouseLike): number {
  switch (event.button) {
    case 0:
      return 1;
  }
  return 0;
}

export function fromTypeParameter<T extends string>(kind: T): number {
  switch (kind) {
    case 'a':
      return 1;
  }
  return 0;
}
