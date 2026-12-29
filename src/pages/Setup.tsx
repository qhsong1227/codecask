// The first start: choose the password, then, where the phone can, a fingerprint or face.
import { type InputRef, signal } from "nsh";
import { t } from "../language";
import { explain } from "../messages";
import { biometry, checkNewPassword, createVault, setBiometrics } from "../store";
import { Button } from "../ui/Button";
import { Field } from "../ui/Field";
import { Gate } from "../ui/Gate";
import { toast } from "../ui/toast";

export function Setup() {
  const password = signal("");
  const again = signal("");
  const errors = signal<{ password?: string | null; again?: string | null }>({});
  const busy = signal(false);
  let repeat: InputRef | undefined;

  const submit = async () => {
    if (busy()) return;
    const weak = explain(checkNewPassword(password()));
    if (weak) return errors.set({ password: weak });
    if (password() !== again()) return errors.set({ again: t("common.passwords_differ") });
    errors.set({});
    busy.set(true);
    // Asked before the vault opens: this screen goes with it.
    const offer = biometry().support === "ready";
    const outcome = await createVault(password());
    busy.set(false);
    if (outcome.code !== "ok") return errors.set({ again: explain(outcome) });
    if (offer && (await setBiometrics(true)).code === "ok") toast(t("setup.biometrics_on"));
  };

  return (
    <Gate
      icon="shield-check"
      title={t("setup.title")}
      text={t("setup.text")}
    >
      <Field
        label={t("common.password")}
        help={t("password.rule")}
        value={password()}
        onChange={password.set}
        error={errors().password}
        password="new"
        returnKeyType="next"
        onSubmit={() => repeat?.focus()}
      />
      <Field
        label={t("setup.again")}
        value={again()}
        onChange={again.set}
        error={errors().again}
        password="new"
        returnKeyType="done"
        onSubmit={submit}
        ref={(input) => (repeat = input)}
      />
      <Button label={busy() ? t("setup.busy") : t("setup.start")} disabled={busy()} onPress={submit} />
    </Gate>
  );
}
