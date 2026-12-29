// Adding an account from the secret a site shows beside its QR code.
import { type InputRef, signal } from "nsh";
import { t } from "../language";
import { explain } from "../messages";
import { toAccounts } from "../nav";
import { addTyped } from "../store";
import { Button } from "../ui/Button";
import { Field } from "../ui/Field";
import { Form, Page } from "../ui/Page";
import { toast } from "../ui/toast";

export function TypeAccount() {
  const issuer = signal("");
  const name = signal("");
  const secret = signal("");
  const errors = signal<{ issuer?: string; secret?: string | null }>({});
  let nameField: InputRef | undefined;
  let secretField: InputRef | undefined;

  const submit = async () => {
    if (!issuer().trim()) return errors.set({ issuer: t("type.need_service") });
    if (!secret().trim()) return errors.set({ secret: t("type.need_secret") });
    const outcome = await addTyped(issuer(), name(), secret());
    if (outcome.code !== "ok") return errors.set({ secret: explain(outcome) });
    toAccounts();
    toast(t("common.account_added"));
  };

  return (
    <Page title={t("type.title")}>
      <Form>
        <Field label={t("common.service")} placeholder={t("type.service_example")} value={issuer()} onChange={issuer.set} error={errors().issuer} returnKeyType="next" onSubmit={() => nameField?.focus()} />
        <Field label={t("type.name")} placeholder={t("type.name_example")} value={name()} onChange={name.set} verbatim returnKeyType="next" onSubmit={() => secretField?.focus()} ref={(input) => (nameField = input)} />
        <Field
          label={t("type.secret")}
          help={t("type.secret_help")}
          value={secret()}
          onChange={secret.set}
          error={errors().secret}
          verbatim
          returnKeyType="done"
          onSubmit={submit}
          ref={(input) => (secretField = input)}
        />
        <Button label={t("type.add")} onPress={submit} />
      </Form>
    </Page>
  );
}
