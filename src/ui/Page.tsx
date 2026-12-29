import type { JSX } from "nsh";
import { Scroll, Text, View } from "nsh";
import { Button as BaseButton, NavPage } from "nsh/base";
import { t } from "../language";
import { nav } from "../nav";
import { Icon } from "./Icon";

/** A page of the stack: the system's header on phones, a drawn one on the desktops (development). */
export function Page(props: { title: string; right?: () => JSX.Element; children: JSX.Element }) {
  return (
    <NavPage
      title={props.title}
      headerClass="bg-background text-foreground tint-primary"
      headerShadowVisible={false}
      headerBackTitle={t("common.back")}
      headerRight={props.right?.()}
      header={
        <View class="h-14 flex-row items-center gap-1 bg-background px-3">
          <If when={nav.routes().length > 1}>
            <BaseButton onPress={() => nav.pop()} accessibilityLabel={t("common.back")} class="size-11 items-center justify-center active:opacity-50">
              <Icon name="chevron-left" size={24} tint="primary" />
            </BaseButton>
          </If>
          <Text role="header" class="flex-1 text-lg font-semibold text-foreground">
            {props.title}
          </Text>
          {props.right?.()}
        </View>
      }
      class="flex-1 bg-background"
    >
      {props.children}
    </NavPage>
  );
}

/** A page's scrolling form: one column, clear of the keyboard and the home indicator. */
export function Form(props: { children: JSX.Element }) {
  return (
    <Scroll class="flex-1" keyboardShouldPersistTaps="handled">
      <View class="w-full max-w-[520px] self-center gap-5 px-5 pt-4 pb-[calc(env(safe-area-inset-bottom)+24px)]">
        {props.children}
      </View>
    </Scroll>
  );
}
