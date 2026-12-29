import { type InputRef, signal } from "nsh";
import { t } from "../language";
import { explain } from "../messages";
import { nav } from "../nav";
import { changePassword, checkNewPassword } from "../store";
import { Button } from "../ui/Button";
import { Field } from "../ui/Field";
import { Form, Page } from "../ui/Page";
import { toast } from "../ui/toast";

/** Replacing the password, with the one in use. */
export function Password() {
  const current = signal("");
  const next = signal("");
  const again = signal("");
  const errors = signal<{ current?: string | null; next?: string; again?: string }>({});
  const busy = signal(false);
  let nextField: InputRef | undefined;
  let againField: InputRef | undefined;

  const submit = async () => {
    if (busy()) return;
    if (!current()) return errors.set({ current: t("password.need_current") });
    const weak = explain(checkNewPassword(next()));
    if (weak) return errors.set({ next: weak });
    if (next() !== again()) return errors.set({ again: t("common.passwords_differ") });
    errors.set({});
    busy.set(true);
    const outcome = await changePassword(current(), next());
    busy.set(false);
    if (outcome.code !== "ok") return errors.set({ current: explain(outcome) });
    nav.pop();
    toast(t("password.changed"));
  };

  return (
    <Page title={t("common.change_password")}>
      <Form>
        <Field label={t("password.current")} value={current()} onChange={current.set} error={errors().current} password="current" returnKeyType="next" onSubmit={() => nextField?.focus()} />
        <Field label={t("password.new")} help={t("password.rule")} value={next()} onChange={next.set} error={errors().next} password="new" returnKeyType="next" onSubmit={() => againField?.focus()} ref={(input) => (nextField = input)} />
        <Field label={t("password.new_again")} value={again()} onChange={again.set} error={errors().again} password="new" returnKeyType="done" onSubmit={submit} ref={(input) => (againField = input)} />
        <Button label={busy() ? t("password.saving") : t("password.save")} disabled={busy()} onPress={submit} />
      </Form>
    </Page>
  );
}
