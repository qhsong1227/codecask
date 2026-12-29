// One account's code, shown only here: large, with the time it has left.
import { Clipboard, Scroll, Text, View } from "nsh";
import { Phone } from "vault-native";
import { t } from "../language";
import { nav } from "../nav";
import { accountById } from "../store";
import { Button, IconButton } from "../ui/Button";
import { Countdown, LAST_SECONDS } from "../ui/Countdown";
import { Page } from "../ui/Page";
import { toast } from "../ui/toast";
import { titleOf } from "./Accounts";

/** `123456` as `123 456`, `12345678` as `1234 5678`. */
const grouped = (code: string) => {
  const half = Math.ceil(code.length / 2);
  return `${code.slice(0, half)} ${code.slice(half)}`;
};

export function Account(props: { id: string }) {
  const account = () => accountById(props.id);
  const code = () => account()?.code ?? "";
  const remaining = () => account()?.remainingMs ?? 0;
  const ending = () => remaining() <= LAST_SECONDS * 1000;
  const name = () => (account()?.issuer ? account()?.name : "");

  const copy = async () => {
    const text = code();
    const copied = (await Phone.copySensitive(text)) || (await Clipboard.writeText(text)) !== "failed";
    toast(copied ? t("code.copied") : t("code.copy_failed"));
  };

  return (
    <Page title={t("code.title")} right={() => <IconButton icon="pencil" label={t("common.edit_account")} onPress={() => nav.push({ name: "edit", id: props.id })} />}>
      <Scroll class="flex-1">
        <View class="w-full max-w-[520px] gap-8 self-center px-5 pt-6 pb-[calc(env(safe-area-inset-bottom)+24px)]">
          <View class="gap-1">
            <Text role="header" class="text-2xl font-bold text-foreground">
              {account() ? titleOf(account()!) : ""}
            </Text>
            <If when={name()}>
              <Text class="text-base text-muted-foreground">{name()}</Text>
            </If>
          </View>
          <View class="flex-row items-center gap-4 rounded-(--radius-card) bg-card px-5 py-6">
            <Text
              accessibilityLabel={t("code.label", { code: [...code()].join(" ") })}
              class={`flex-1 text-5xl font-medium tabular-nums transition-colors duration-200 ${ending() ? "text-destructive" : "text-primary"}`}
              style={{ numberOfLines: 1 }}
            >
              {grouped(code())}
            </Text>
            <Countdown remainingMs={remaining()} period={account()?.period ?? 30} />
          </View>
          <Button label={t("code.copy")} onPress={copy} />
        </View>
      </Scroll>
    </Page>
  );
}
