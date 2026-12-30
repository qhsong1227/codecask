import type { JSX } from "nsh";
import { safeArea, Scroll, Text, View } from "nsh";
import { version } from "../release";
import { Icon } from "./Icon";
import type { IconName } from "./icons";

/** A screen outside the pages: what stands between the user and the accounts. */
export function Gate(props: { icon: IconName; title: string; text?: string; children: JSX.Element }) {
  return (
    <View class="flex-1 bg-background">
      <Scroll class="flex-1" keyboardShouldPersistTaps="handled">
        <View class="w-full max-w-[520px] self-center gap-6 px-6 pt-[calc(env(safe-area-inset-top)+72px)] pb-6">
          <View class="gap-3">
            <Icon name={props.icon} size={40} tint="primary" />
            <Text role="header" class="text-3xl font-bold text-foreground">
              {props.title}
            </Text>
            <If when={props.text}>
              <Text class="text-base text-muted-foreground">{props.text}</Text>
            </If>
          </View>
          {props.children}
        </View>
      </Scroll>
      <Text class="pt-2 text-center text-xs text-muted-foreground" style={{ paddingBottom: safeArea().bottom + 8 }}>
        v{version}
      </Text>
    </View>
  );
}
