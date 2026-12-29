// Letting the accounts move to a new phone with the system's backup.
import { signal, Text } from "nsh";
import { t } from "../language";
import { explain } from "../messages";
import { nav } from "../nav";
import { makePortable } from "../store";
import { Button } from "../ui/Button";
import { Field } from "../ui/Field";
import { Form, Page } from "../ui/Page";
import { toast } from "../ui/toast";

export function Move() {
  const password = signal("");
  const error = signal<string | null>(null);
  const busy = signal(false);

  const submit = async () => {
    if (busy()) return;
    if (!password()) return error.set(t("password.need_current"));
    error.set(null);
    busy.set(true);
    const outcome = await makePortable(password());
    busy.set(false);
    if (outcome.code !== "ok") return error.set(explain(outcome));
    nav.pop();
    toast(t("move.on"));
  };

  return (
    <Page title={t("settings.move")}>
      <Form>
        <Text class="text-base text-foreground">{t("move.text")}</Text>
        <Text class="text-base text-muted-foreground">{t("move.warning")}</Text>
        <Field label={t("password.current")} help={t("move.password_help")} value={password()} onChange={password.set} error={error()} password="current" returnKeyType="done" onSubmit={submit} />
        <Button label={busy() ? t("move.busy") : t("move.turn_on")} disabled={busy()} onPress={submit} />
        <Button label={t("common.change_password")} variant="ghost" onPress={() => nav.push({ name: "password" })} />
      </Form>
    </Page>
  );
}
