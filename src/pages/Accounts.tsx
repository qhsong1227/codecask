// The accounts, without their codes: press one to see its code.
import { List, safeArea, Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import type { AccountCode } from "vault-native";
import { t } from "../language";
import { nav } from "../nav";
import { accounts } from "../store";
import { Button, IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Page } from "../ui/Page";

/** What an account is called, whichever of its names it has. */
export const titleOf = (account: AccountCode) => account.issuer || account.name || t("accounts.unnamed");

function Empty() {
  return (
    <View class="w-full max-w-[520px] flex-1 justify-center gap-6 self-center px-6 pb-24">
      <View class="gap-2">
        <Text role="header" class="text-2xl font-bold text-foreground">
          {t("accounts.empty")}
        </Text>
        <Text class="text-base text-muted-foreground">
          {t("accounts.empty_text")}
        </Text>
      </View>
      <View class="gap-3">
        <Button label={t("scan.title")} icon="scan" onPress={() => nav.push({ name: "scan" })} />
        <Button label={t("common.enter_key")} icon="keyboard" variant="secondary" onPress={() => nav.push({ name: "type" })} />
      </View>
    </View>
  );
}

function AccountRow(props: { account: AccountCode }) {
  const subtitle = () => (props.account.issuer ? props.account.name : "");
  return (
    <View class="px-4 pb-3">
      <BaseButton
        onPress={() => nav.push({ name: "account", id: props.account.id })}
        accessibilityLabel={t("accounts.show_code", { account: [titleOf(props.account), subtitle()].filter(Boolean).join(", ") })}
        class="min-h-18 w-full max-w-[520px] flex-row items-center gap-3 self-center rounded-(--radius-card) bg-card px-5 py-4 transition-all duration-150 active:scale-(--press-scale) active:opacity-70"
      >
        <View class="flex-1 gap-1">
          <Text class="text-base font-semibold text-card-foreground" style={{ numberOfLines: 1 }}>
            {titleOf(props.account)}
          </Text>
          <If when={subtitle()}>
            <Text class="text-sm text-muted-foreground" style={{ numberOfLines: 1 }}>
              {subtitle()}
            </Text>
          </If>
        </View>
        <Icon name="chevron-right" size={18} tint="muted-foreground" />
      </BaseButton>
    </View>
  );
}

export function Accounts() {
  return (
    <Page
      title={t("app.title")}
      right={() => (
        <IconButton icon="settings" label={t("settings.title")} onPress={() => nav.push({ name: "settings" })} />
      )}
    >
      <If when={accounts().length > 0} else={<Empty />}>
        <List each={accounts()} keyExtractor={(account) => account.id} estimatedItemSize={88} class="flex-1 pt-3 pb-[calc(env(safe-area-inset-bottom)+104px)]">
          {(account) => <AccountRow account={account()} />}
        </List>
        <BaseButton
          onPress={() => nav.push({ name: "scan" })}
          accessibilityLabel={t("accounts.scan")}
          class="absolute end-5 size-16 items-center justify-center rounded-full bg-primary shadow-lg transition-all duration-150 active:scale-(--press-scale) active:opacity-90"
          style={{ bottom: safeArea().bottom + 20 }}
        >
          <Icon name="scan" size={28} tint="primary-foreground" />
        </BaseButton>
      </If>
    </Page>
  );
}
