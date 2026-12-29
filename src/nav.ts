// The pages of the open vault. It starts over each time the app is unlocked.
import { createNavStack } from "nsh/base";

export type Route =
  | { name: "accounts" }
  | { name: "scan" }
  | { name: "type" }
  | { name: "account"; id: string }
  | { name: "edit"; id: string }
  | { name: "settings" }
  | { name: "language" }
  | { name: "theme" }
  | { name: "move" }
  | { name: "licenses" }
  | { name: "password" };

export const nav = createNavStack<Route>([{ name: "accounts" }]);

/** Back to the list, from however deep. */
export function toAccounts() {
  nav.setRoutes([{ name: "accounts" }]);
}
