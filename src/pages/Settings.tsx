import { chosenLanguage, nameOfLanguage, t } from "../language";
import { explain } from "../messages";
import { nav } from "../nav";
import { openReleases, version } from "../release";
import { autoLockSeconds, biometry, keepHere, lock, portable, setAutoLock, setBiometrics } from "../store";
import { chosenTheme, nameOfTheme } from "../theme";
import { Form, Page } from "../ui/Page";
import { ActionRow, ChoiceRow, Section, SwitchRow } from "../ui/Row";
import { toast } from "../ui/toast";
import { confirmErase } from "./Unlock";

const delays = [
  { seconds: 0, label: "settings.at_once" },
  { seconds: 60, label: "settings.after_1" },
  { seconds: 300, label: "settings.after_5" },
] as const;

export function Settings() {
  const footer = () => {
    switch (biometry().support) {
      case "ready":
        return t("settings.bio_ready");
      case "notEnrolled":
        return t("settings.bio_enroll");
      default:
        return t("settings.bio_unsupported");
    }
  };
  const toggle = async (enabled: boolean) => {
    const outcome = await setBiometrics(enabled);
    const message = outcome.code === "failed" || outcome.code === "lockedOut" ? t("settings.bio_failed") : explain(outcome);
    if (message) toast(message);
  };
  const delay = async (seconds: number) => {
    const message = explain(await setAutoLock(seconds));
    if (message) toast(message);
  };
  // Turning it on takes the password; the switch follows once it is on.
  const move = async (enabled: boolean) => {
    if (enabled) return nav.push({ name: "move" });
    toast(explain(await keepHere()) ?? t("move.off"));
  };
  return (
    <Page title={t("settings.title")}>
      <Form>
        <Section title={t("settings.unlocking")} footer={footer()}>
          <SwitchRow
            label={t("settings.biometrics")}
            checked={biometry().enabled}
            disabled={biometry().support !== "ready" && !biometry().enabled}
            onChange={(checked) => void toggle(checked)}
          />
          <ActionRow label={t("common.change_password")} onPress={() => nav.push({ name: "password" })} />
        </Section>
        <Section title={t("settings.auto_lock")}>
          <Each of={delays}>
            {(choice) => (
              <ChoiceRow label={t(choice().label)} selected={autoLockSeconds() === choice().seconds} onPress={() => void delay(choice().seconds)} />
            )}
          </Each>
        </Section>
        <Section title={t("settings.appearance")}>
          <ActionRow label={t("settings.language")} value={nameOfLanguage(chosenLanguage())} onPress={() => nav.push({ name: "language" })} />
          <ActionRow label={t("settings.theme")} value={nameOfTheme(chosenTheme())} onPress={() => nav.push({ name: "theme" })} />
        </Section>
        <Section title={t("settings.data")} footer={t("settings.data_text")}>
          <SwitchRow label={t("settings.move")} checked={portable()} onChange={move} />
          <ActionRow label={t("settings.lock_now")} onPress={lock} />
          <ActionRow label={t("common.erase_all")} danger onPress={confirmErase} />
        </Section>
        <Section title={t("settings.about")} footer={t("settings.releases_text")}>
          <ActionRow label={t("settings.releases")} value={version} link onPress={() => void openReleases()} />
          <ActionRow label={t("common.licenses")} onPress={() => nav.push({ name: "licenses" })} />
        </Section>
      </Form>
    </Page>
  );
}
