// Adding an account with the camera.
import { effect, lifecycle, nativeComponent, type NativeComponentRef, resource, signal, Text, untracked, View } from "nsh";
import { AlertDialog } from "nsh/base";
import { AppSettings } from "nsh/mobile";
import { Phone } from "vault-native";
import { t } from "../language";
import { explain } from "../messages";
import { nav, toAccounts } from "../nav";
import { addScanned } from "../store";
import { Button } from "../ui/Button";
import { Page } from "../ui/Page";
import { toast } from "../ui/toast";

/** The phone's camera, reading QR codes (`ext/vault-native/src/scanner`). */
const Scanner = nativeComponent<{}, { code: { text: string }; error: { message: string } }>("authenticator/scanner", {
  props: [],
  events: ["code", "error"],
});

export function Scan() {
  const access = resource(() => Phone.cameraAccess());
  const broken = signal(false);
  const canOpenSettings = signal(false);
  void AppSettings.available().then(canOpenSettings.set, () => {});
  // Back from the system's settings, where the user may have allowed the camera.
  let left = false;
  effect(() => {
    if (lifecycle() === "background") left = true;
    else if (left && lifecycle() === "active") {
      left = false;
      // It writes a signal, which an effect may not do itself.
      if (untracked(access) === "denied") queueMicrotask(() => access.refetch());
    }
  });
  let scanner: NativeComponentRef | undefined;
  let busy = false;

  const read = async (text: string) => {
    if (busy) return;
    busy = true;
    const outcome = await addScanned(text);
    if (outcome.code === "ok") {
      toAccounts();
      toast(t("common.account_added"));
      return;
    }
    const message = explain(outcome);
    if (message) {
      await AlertDialog.show({ title: t("scan.failed"), description: message, actions: [{ id: "ok", label: t("scan.again"), role: "cancel" }] });
    }
    busy = false;
    scanner?.command("resume");
  };

  const problem = () => {
    if (broken()) return t("scan.no_picture");
    if (access() === "denied") return t("scan.denied");
    if (access() === "unavailable" || access.error()) return t("scan.no_camera");
    return null;
  };

  return (
    <Page title={t("scan.title")}>
      <View class="flex-1 gap-5 px-5 pt-2 pb-[calc(env(safe-area-inset-bottom)+16px)]">
        <View class={`flex-1 overflow-hidden rounded-(--radius-card) ${problem() ? "bg-card" : "bg-scrim"}`}>
          <If when={access() === "granted" && !broken()}>
            <Scanner
              ref={(node) => (scanner = node)}
              onCode={({ text }) => void read(text)}
              onError={({ message }) => {
                console.error(`scanner: ${message}`);
                broken.set(true);
              }}
              accessibilityLabel={t("scan.camera")}
              class="absolute inset-0"
            />
          </If>
          <If when={problem()}>
            <View class="flex-1 justify-center gap-5 p-6">
              <Text class="text-base text-card-foreground">{problem()}</Text>
              <If when={access() === "denied" && canOpenSettings()}>
                <Button label={t("scan.open_settings")} onPress={() => void AppSettings.open().catch(() => toast(t("scan.settings_failed")))} />
              </If>
            </View>
          </If>
        </View>
        <If when={!problem()}>
          <Text class="text-center text-base text-muted-foreground">{t("scan.hint")}</Text>
        </If>
        <Button label={t("common.enter_key")} icon="keyboard" variant="secondary" onPress={() => nav.replace({ name: "type" })} />
      </View>
    </Page>
  );
}
