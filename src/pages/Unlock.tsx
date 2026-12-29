// The lock: a fingerprint or face when it is on, asked at once, or the password.
import { effect, lifecycle, signal, untracked } from "nsh";
import { AlertDialog } from "nsh/base";
import { t } from "../language";
import { explain } from "../messages";
import { biometry, erase, unlock, unlockWithBiometrics } from "../store";
import { Button } from "../ui/Button";
import { Field } from "../ui/Field";
import { Gate } from "../ui/Gate";
import { toast } from "../ui/toast";

/** Asks, then deletes everything on this phone. */
export async function confirmErase() {
  const { action } = await AlertDialog.show({
    title: t("erase.title"),
    description: t("erase.text"),
    actions: [
      { id: "cancel", label: t("common.cancel"), role: "cancel" },
      { id: "erase", label: t("erase.confirm"), role: "destructive" },
    ],
  });
  if (action !== "erase") return;
  const outcome = await erase();
  toast(explain(outcome) ?? t("erase.done"));
}

export function Unlock() {
  const password = signal("");
  const error = signal<string | null>(null);
  const busy = signal(false);
  const canAsk = () => biometry().enabled && biometry().support === "ready";

  const withBiometrics = async () => {
    if (busy()) return;
    busy.set(true);
    error.set(null);
    const outcome = await unlockWithBiometrics();
    busy.set(false);
    error.set(explain(outcome));
  };
  const withPassword = async () => {
    if (busy()) return;
    if (!password()) return error.set(t("unlock.need_password"));
    busy.set(true);
    error.set(null);
    const outcome = await unlock(password());
    busy.set(false);
    password.set("");
    error.set(explain(outcome));
  };

  // Once, as soon as the app is in front.
  let asked = false;
  effect(() => {
    if (asked || !canAsk() || lifecycle() !== "active") return;
    asked = true;
    untracked(() => void withBiometrics());
  });

  return (
    <Gate icon="lock" title={t("unlock.title")} text={t("unlock.text")}>
      <Field
        label={t("common.password")}
        value={password()}
        onChange={password.set}
        error={error()}
        password="current"
        returnKeyType="go"
        onSubmit={withPassword}
      />
      <Button label={busy() ? t("unlock.busy") : t("unlock.action")} disabled={busy()} onPress={withPassword} />
      <If when={canAsk()}>
        <Button label={t("unlock.biometrics")} icon="fingerprint" variant="secondary" disabled={busy()} onPress={withBiometrics} />
      </If>
      <Button label={t("unlock.forgot")} variant="ghost" onPress={confirmErase} />
    </Gate>
  );
}
