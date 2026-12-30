import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { Button as BaseButton, Switch } from "nsh/base";
import { Icon } from "./Icon";

/** Rows that belong together, under a name. */
export function Section(props: { title?: string; footer?: string; children: JSX.Element }) {
  return (
    <View class="gap-2">
      <If when={props.title}>
        <Text role="header" class="px-1 text-sm font-medium text-muted-foreground">
          {props.title}
        </Text>
      </If>
      <View class="overflow-hidden rounded-(--radius-card) bg-card">{props.children}</View>
      <If when={props.footer}>
        <Text class="px-1 text-sm text-muted-foreground">{props.footer}</Text>
      </If>
    </View>
  );
}

/** A row that opens or does something. */
export function ActionRow(props: { label: string; onPress: () => void; danger?: boolean; link?: boolean; value?: string }) {
  return (
    <BaseButton
      onPress={() => props.onPress()}
      accessibilityLabel={props.value ? `${props.label}, ${props.value}` : props.label}
      class="min-h-13 flex-row items-center gap-3 px-4 py-3 transition-colors duration-150 active:bg-muted"
    >
      <Text class={`flex-1 text-base ${props.danger ? "text-destructive" : "text-card-foreground"}`}>{props.label}</Text>
      <If when={props.value}>
        <Text class="text-base text-muted-foreground">{props.value}</Text>
      </If>
      {props.danger ? null : <Icon name={props.link ? "link" : "chevron-right"} size={18} tint="muted-foreground" />}
    </BaseButton>
  );
}

/** One of several choices. */
export function ChoiceRow(props: { label: string; selected: boolean; onPress: () => void }) {
  return (
    <BaseButton
      onPress={() => props.onPress()}
      role="radio"
      accessibilityLabel={props.label}
      accessibilityState={{ checked: props.selected }}
      class="min-h-13 flex-row items-center gap-3 px-4 py-3 transition-colors duration-150 active:bg-muted"
    >
      <Text class="flex-1 text-base text-card-foreground">{props.label}</Text>
      <View class={`transition-opacity duration-150 ${props.selected ? "opacity-100" : "opacity-0"}`}>
        <Icon name="check" size={20} tint="primary" />
      </View>
    </BaseButton>
  );
}

/** A setting that is on or off. */
export function SwitchRow(props: { label: string; checked: boolean; disabled?: boolean; onChange: (checked: boolean) => void }) {
  return (
    <Switch
      checked={props.checked}
      disabled={props.disabled}
      onChange={({ checked }) => props.onChange(checked)}
      accessibilityLabel={props.label}
      class="min-h-13 flex-row-reverse items-center gap-3 px-4 py-3 disabled:opacity-50"
      trackClass="h-8 w-13 rounded-full bg-input p-1 transition-colors duration-200 checked:bg-primary"
      thumbClass="size-6 rounded-full bg-card transition-transform duration-200 checked:translate-x-5"
    >
      <Text class="flex-1 text-base text-card-foreground">{props.label}</Text>
    </Switch>
  );
}
