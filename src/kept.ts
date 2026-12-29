// A choice of the user's that the app remembers.
import { signal, Storage } from "nsh";

export interface Kept<T extends string> {
  (): T;
  set(next: T): void;
  /** Whether what was chosen the last time is known. */
  ready(): boolean;
}

/** One of `choices`, kept under `key`; the first until the user picks. */
export function kept<T extends string>(key: string, choices: readonly [T, ...T[]]): Kept<T> {
  const value = signal<T>(choices[0]);
  const ready = signal(false);
  Storage.getItem(key)
    .then((text) => {
      const choice = choices.find((one) => one === text);
      if (choice) value.set(choice);
    })
    .catch((error) => console.error(`${key} is not read:`, error))
    .finally(() => ready.set(true));
  const read = () => value();
  return Object.assign(read, {
    set(next: T) {
      value.set(next);
      void Storage.setItem(key, next).catch((error) => console.error(`${key} is not kept:`, error));
    },
    ready: () => ready(),
  });
}
