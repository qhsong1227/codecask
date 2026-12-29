import { Canvas, Path2D, token } from "nsh";
import { type IconName, icons } from "./icons";

export type Tint = "foreground" | "muted-foreground" | "primary" | "primary-foreground" | "destructive" | "accent-foreground";

/** An icon in a theme color. It says nothing to screen readers: its control does. */
export function Icon(props: { name: IconName; size?: number; tint?: Tint }) {
  const size = () => props.size ?? 22;
  return (
    <Canvas
      style={{ width: size(), height: size() }}
      draw={(cx, { width }) => {
        cx.scale(width / 24, width / 24);
        cx.strokeStyle = token(props.tint ?? "foreground");
        cx.lineWidth = 2;
        cx.lineCap = "round";
        cx.lineJoin = "round";
        for (const path of icons[props.name]) cx.stroke(new Path2D(path));
      }}
    />
  );
}
