import { appInfo, openUrl, platform } from "nsh";
import { AlertDialog } from "nsh/base";
import { language, t } from "./language";

const site = "https://qhsong1227.github.io/codecask/";

export const version = appInfo().version ?? "";

// Browsers don't send what follows `#`.
const releasesUrl = () => `${site}${language() === "en" ? "" : "zh-CN/"}releases/#v=${version}&os=${platform.os}`;

export async function openReleases() {
  const url = releasesUrl();
  const { opened } = await openUrl(url).catch(() => ({ opened: false }));
  if (opened) return;
  await AlertDialog.show({
    title: t("settings.no_browser"),
    description: t("settings.no_browser_text", { url: url.split("#")[0] }),
    actions: [{ id: "ok", label: t("common.ok"), role: "cancel" }],
  });
}
