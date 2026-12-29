// What the vault's outcomes say to the user.
import type { TranslationKey } from "nsh/i18n";
import type { Outcome } from "vault-native";
import { t } from "./language";

function waiting(ms: number): string {
  const seconds = Math.ceil(ms / 1000);
  return seconds < 60 ? t("time.seconds", { n: seconds }) : t("time.minutes", { n: Math.ceil(seconds / 60) });
}

const messages = {
  weakPassword: "outcome.weak_password",
  keyLost: "outcome.key_lost",
  lockedOut: "outcome.locked_out",
  failed: "outcome.failed",
  notOtp: "outcome.not_otp",
  vendorPush: "outcome.vendor_push",
  bulkExport: "outcome.bulk_export",
  counterBased: "outcome.counter_based",
  malformed: "outcome.malformed",
  badSecret: "outcome.bad_secret",
  duplicate: "outcome.duplicate",
  noSuchAccount: "outcome.no_such_account",
  locked: "outcome.locked",
  device: "outcome.device",
  damaged: "outcome.damaged",
  disk: "outcome.disk",
} as const satisfies Record<string, TranslationKey>;

/** The message of an outcome that is not `ok`; null for one that needs none. */
export function explain({ code, waitMs }: Outcome): string | null {
  if (code === "ok" || code === "cancelled") return null;
  if (code === "wait") return t("outcome.wait", { time: waiting(waitMs) });
  if (code === "wrongPassword") {
    return waitMs > 0 ? t("outcome.wrong_wait", { time: waiting(waitMs) }) : t("outcome.wrong_password");
  }
  return t(messages[code as keyof typeof messages] ?? "outcome.unknown");
}
