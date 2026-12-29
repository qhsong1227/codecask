import type { InputRef, ViewRef } from "nsh";
import { effect, lifecycle, signal, Text, View } from "nsh";
import { Button as BaseButton, Input } from "nsh/base";
import { t } from "../language";
import { Icon } from "./Icon";

/** A labelled text field with its help or error under it. */
export function Field(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  error?: string | null;
  help?: string;
  placeholder?: string;
  /** Shown as dots until the user asks to see it, and never learned by the keyboard. */
  password?: "current" | "new";
  /** Codes and secrets: no capitals, corrections or suggestions. */
  verbatim?: boolean;
  autoFocus?: boolean;
  returnKeyType?: "next" | "done" | "go";
  onSubmit?: () => void;
  ref?: (input: InputRef) => void;
}) {
  const line = signal<ViewRef>();
  const shown = signal(false);
  // Hidden again for whoever opens the app next. An effect may not write a
  // signal itself.
  effect(() => {
    if (lifecycle() === "background") queueMicrotask(() => shown.set(false));
  });
  const message = () => props.error || props.help;
  const verbatim = props.verbatim || !!props.password;
  return (
    <View class="gap-2">
      <Text class="text-sm font-medium text-foreground">{props.label}</Text>
      <View>
        <Input
          ref={props.ref}
          value={props.value}
          onChange={({ value }) => props.onChange(value)}
          onSubmit={() => props.onSubmit?.()}
          placeholder={props.placeholder}
          masked={!!props.password && !shown()}
          autoComplete={props.password ? `${props.password}-password` : "off"}
          autoCapitalize={verbatim ? "none" : undefined}
          autoCorrect={verbatim ? false : undefined}
          autoFocus={props.autoFocus}
          returnKeyType={props.returnKeyType}
          accessibilityLabel={props.label}
          accessibilityState={{ invalid: !!props.error }}
          accessibilityDescribedBy={message() ? (line() ?? null) : null}
          class={`h-12 rounded-(--radius) border bg-card pl-4 text-base text-foreground transition-colors duration-150 placeholder:text-muted-foreground ${props.password ? "pr-13" : "pr-4"} ${
            props.error ? "border-destructive" : "border-input focus:border-ring"
          }`}
        />
        <If when={props.password}>
          <BaseButton
            onPress={() => shown.set(!shown())}
            accessibilityLabel={shown() ? t("password.hide") : t("password.show")}
            class="absolute top-0 right-0 size-12 items-center justify-center transition-opacity duration-150 active:opacity-50"
          >
            <Icon name={shown() ? "eye-off" : "eye"} tint="muted-foreground" />
          </BaseButton>
        </If>
      </View>
      <If when={message()}>
        <Text ref={line} class={`text-sm ${props.error ? "text-destructive" : "text-muted-foreground"}`}>
          {message()}
        </Text>
      </If>
    </View>
  );
}
