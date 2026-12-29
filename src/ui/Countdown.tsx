import { Canvas, Text, token, View } from "nsh";
import { t } from "../language";

/** Under this many seconds a code is about to change. */
export const LAST_SECONDS = 5;

/** A ring that empties as a code runs out, with the seconds left in it. */
export function Countdown(props: { remainingMs: number; period: number }) {
  const seconds = () => Math.ceil(props.remainingMs / 1000);
  const ending = () => seconds() <= LAST_SECONDS;
  return (
    <View class="size-9 items-center justify-center" accessibilityLabel={t("countdown.label", { seconds: seconds() })}>
      <Canvas
        class="absolute inset-0"
        draw={(cx, { width }) => {
          const middle = width / 2;
          const ring = (color: string, share: number) => {
            cx.strokeStyle = color;
            cx.beginPath();
            cx.arc(middle, middle, middle - 2, -Math.PI / 2, -Math.PI / 2 + share * Math.PI * 2);
            cx.stroke();
          };
          cx.lineWidth = 3;
          cx.lineCap = "round";
          ring(token("muted"), 1);
          ring(token(ending() ? "destructive" : "primary"), seconds() / props.period);
        }}
      />
      <Text class={`text-xs font-medium tabular-nums ${ending() ? "text-destructive" : "text-muted-foreground"}`}>{seconds()}</Text>
    </View>
  );
}
