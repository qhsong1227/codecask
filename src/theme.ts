// Light or dark: the one the user chose, or the system's.
import { effect, setColorScheme } from "nsh";
import { kept } from "./kept";
import { t } from "./language";

export type ThemeChoice = "system" | "light" | "dark";

export const themes = ["system", "light", "dark"] as const satisfies readonly ThemeChoice[];
export const chosenTheme = kept<ThemeChoice>("theme", themes);

const names = { system: "settings.follow_system", light: "settings.theme_light", dark: "settings.theme_dark" } as const;
export const nameOfTheme = (choice: ThemeChoice) => t(names[choice]);

effect(() => {
  const choice = chosenTheme();
  // It writes a signal, which an effect may not do itself.
  queueMicrotask(() => setColorScheme(choice));
});
