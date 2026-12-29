import { Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Icon, type Tint } from "./Icon";
import type { IconName } from "./icons";

const looks = {
  primary: { box: "bg-primary", text: "text-primary-foreground", tint: "primary-foreground" },
  secondary: { box: "bg-secondary", text: "text-secondary-foreground", tint: "foreground" },
  ghost: { box: "bg-transparent active:bg-muted", text: "text-primary", tint: "primary" },
  danger: { box: "bg-transparent active:bg-muted", text: "text-destructive", tint: "destructive" },
} as const satisfies Record<string, { box: string; text: string; tint: Tint }>;

/** A labelled action, as wide as its place gives it. */
export function Button(props: {
  label: string;
  onPress: () => void;
  variant?: keyof typeof looks;
  icon?: IconName;
  disabled?: boolean;
}) {
  const look = () => looks[props.variant ?? "primary"];
  return (
    <BaseButton
      onPress={() => props.onPress()}
      disabled={props.disabled}
      accessibilityLabel={props.label}
      class={`min-h-12 flex-row items-center justify-center gap-2 rounded-(--radius) px-4 py-3 transition-all duration-150 active:scale-(--press-scale) active:opacity-90 disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-ring ${look().box}`}
    >
      {props.icon ? <Icon name={props.icon} size={20} tint={look().tint} /> : null}
      <Text class={`text-base font-semibold ${look().text}`}>{props.label}</Text>
    </BaseButton>
  );
}

/** An icon alone, for a page's header. */
export function IconButton(props: { icon: IconName; label: string; onPress: () => void }) {
  return (
    <BaseButton
      onPress={() => props.onPress()}
      accessibilityLabel={props.label}
      class="size-11 items-center justify-center rounded-full transition-opacity duration-150 active:opacity-50 focus-visible:ring-2 focus-visible:ring-ring"
    >
      <View>
        <Icon name={props.icon} size={24} tint="primary" />
      </View>
    </BaseButton>
  );
}
