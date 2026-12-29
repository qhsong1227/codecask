// The app's shell: which screen stands before the accounts, and the pages once they are open.
import { mount, View } from "nsh";
import { NavStack } from "nsh/base";
import { Phone } from "vault-native";
import { chosenLanguage } from "./src/language";
import { nav } from "./src/nav";
import { Account } from "./src/pages/Account";
import { Accounts } from "./src/pages/Accounts";
import { LanguagePage, ThemePage } from "./src/pages/Choose";
import { Damaged } from "./src/pages/Damaged";
import { EditAccount } from "./src/pages/EditAccount";
import { Licenses } from "./src/pages/Licenses";
import { Move } from "./src/pages/Move";
import { Password } from "./src/pages/Password";
import { Scan } from "./src/pages/Scan";
import { Settings } from "./src/pages/Settings";
import { Setup } from "./src/pages/Setup";
import { TypeAccount } from "./src/pages/TypeAccount";
import { Unlock } from "./src/pages/Unlock";
import { vaultState } from "./src/store";
import { chosenTheme } from "./src/theme";
import { Toaster } from "./src/ui/toast";

function Pages() {
  return (
    <NavStack state={nav} class="flex-1">
      {(route) => {
        switch (route.name) {
          case "accounts":
            return <Accounts />;
          case "scan":
            return <Scan />;
          case "type":
            return <TypeAccount />;
          case "account":
            return <Account id={route.id} />;
          case "edit":
            return <EditAccount id={route.id} />;
          case "settings":
            return <Settings />;
          case "language":
            return <LanguagePage />;
          case "theme":
            return <ThemePage />;
          case "move":
            return <Move />;
          case "licenses":
            return <Licenses />;
          case "password":
            return <Password />;
        }
      }}
    </NavStack>
  );
}

// Not in the wrong language or colors first.
const ready = () => chosenLanguage.ready() && chosenTheme.ready();

function App() {
  void Phone.protectScreen();
  return (
    <View class="flex-1 bg-background">
      <If when={ready() && vaultState() === "new"}>
        <Setup />
      </If>
      <If when={ready() && vaultState() === "locked"}>
        <Unlock />
      </If>
      <If when={ready() && vaultState() === "damaged"}>
        <Damaged />
      </If>
      <If when={vaultState() === "unlocked"}>
        <Pages />
      </If>
      <Toaster />
    </View>
  );
}

mount(App);
