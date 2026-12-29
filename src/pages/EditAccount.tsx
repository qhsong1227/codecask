// How an account is called here, and removing it.
import { signal } from "nsh";
import { AlertDialog } from "nsh/base";
import { t } from "../language";
import { explain } from "../messages";
import { nav, toAccounts } from "../nav";
import { accountById, remove, rename } from "../store";
import { Button } from "../ui/Button";
import { Field } from "../ui/Field";
import { Form, Page } from "../ui/Page";
import { toast } from "../ui/toast";
import { titleOf } from "./Accounts";

export function EditAccount(props: { id: string }) {
  const account = accountById(props.id);
  const issuer = signal(account?.issuer ?? "");
  const name = signal(account?.name ?? "");
  const error = signal<string | null>(null);

  const save = async () => {
    if (!issuer().trim() && !name().trim()) return error.set(t("edit.need_name"));
    const outcome = await rename(props.id, issuer(), name());
    if (outcome.code !== "ok") return error.set(explain(outcome));
    nav.pop();
    toast(t("edit.saved"));
  };
  const confirmRemove = async () => {
    const { action } = await AlertDialog.show({
      title: t("edit.delete_title", { name: account ? titleOf(account) : "" }),
      description: t("edit.delete_text"),
      actions: [
        { id: "cancel", label: t("common.cancel"), role: "cancel" },
        { id: "remove", label: t("edit.delete_confirm"), role: "destructive" },
      ],
    });
    if (action !== "remove") return;
    const outcome = await remove(props.id);
    if (outcome.code !== "ok") return error.set(explain(outcome));
    toAccounts();
    toast(t("edit.deleted"));
  };

  return (
    <Page title={t("common.edit_account")}>
      <Form>
        <Field label={t("common.service")} value={issuer()} onChange={issuer.set} returnKeyType="next" />
        <Field label={t("edit.name")} value={name()} onChange={name.set} error={error()} verbatim returnKeyType="done" onSubmit={save} />
        <Button label={t("edit.save")} onPress={save} />
        <Button label={t("edit.delete")} icon="trash" variant="danger" onPress={confirmRemove} />
      </Form>
    </Page>
  );
}
