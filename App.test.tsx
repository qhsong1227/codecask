import type { App } from "nsh/test";
import { beforeEach, describe, expect, open, test } from "nsh/test";
import config from "./nsh.json";

const PASSWORD = "Correct-Horse-1";
const SECRET = "JBSWY3DPEHPK3PXP";

const press = (app: App, label: string) => app.press(`role:button[${label}]`);

async function setUp(app: App) {
  await app.type("label:密码", PASSWORD);
  await app.type("label:再次输入密码", PASSWORD);
  await press(app, "开始使用");
  await app.waitFor("text:还没有账户");
}

async function addByHand(app: App, issuer: string, name: string, secret = SECRET) {
  await app.type("label:服务名称", issuer);
  if (name) await app.type("label:账户名（选填）", name);
  await app.type("label:密钥", secret);
  await press(app, "添加账户");
}

async function lockNow(app: App) {
  await press(app, "设置");
  await press(app, "立即锁定");
  await app.waitFor("text:已锁定");
}

describe("the first start", () => {
  test("refuses a short password and one typed differently", async () => {
    const app = await open("./App.tsx", { locale: "zh-CN" });
    expect(app.shows(`v${config.version}`)).toBe(true);
    await app.type("label:密码", "Abcdefgh-");
    await press(app, "开始使用");
    expect(app.shows("密码需要至少 10 个字符，包含大小写字母、数字和特殊字符。")).toBe(true);
    await app.type("label:密码", "1");
    await app.type("label:再次输入密码", "Abcdefgh-2");
    await press(app, "开始使用");
    expect(app.shows("两次输入的密码不一致。")).toBe(true);
  });
});

describe("the system's language", () => {
  const cases = [
    ["zh-TW", "設定解鎖密碼"],
    ["zh-Hant-HK", "設定解鎖密碼"],
    ["zh-Hans-SG", "设置解锁密码"],
    ["en-GB", "Set a password"],
    ["ja-JP", "Set a password"],
  ] as const;
  for (const [locale, title] of cases) {
    test(`${locale} shows ${title}`, async () => {
      const app = await open("./App.tsx", { locale });
      expect(app.shows(title)).toBe(true);
    });
  }

  test("gives way to the one the user chose", async () => {
    const app = await open("./App.tsx", { locale: "en-US", storage: { language: "zh-Hant" } });
    expect(app.shows("設定解鎖密碼")).toBe(true);
  });
});

describe("an open vault", () => {
  let app: App;
  beforeEach(async () => {
    app = await open("./App.tsx", { locale: "zh-CN" });
    await setUp(app);
  });

  test("adds an account by hand and copies its code", async () => {
    await press(app, "手动输入密钥");
    await addByHand(app, "GitHub", "dana@example.com");
    await app.waitFor("text:GitHub");
    expect(app.shows("dana@example.com")).toBe(true);
    // The list names the accounts and shows no code.
    expect(app.texts().some((text) => /\d{3} \d{3}/.test(text))).toBe(false);
    await app.press("text:GitHub");
    expect(app.texts().some((text) => /^\d{3} \d{3}$/.test(text))).toBe(true);
    await press(app, "复制验证码");
    expect(app.clipboard()).toMatch(/^\d{6}$/);
  });

  test("says what is wrong with a secret", async () => {
    await press(app, "手动输入密钥");
    await addByHand(app, "GitHub", "", "not-a-secret-1890");
    expect(app.shows("密钥只包含字母 A–Z 和数字 2–7，请检查是否输错。")).toBe(true);
  });

  test("keeps the accounts behind the password", async () => {
    await press(app, "手动输入密钥");
    await addByHand(app, "GitHub", "dana");
    await lockNow(app);
    expect(app.shows("GitHub")).toBe(false);
    await app.type("label:密码", "wrong password");
    await press(app, "解锁");
    await app.waitFor("text:密码不正确。");
    await app.type("label:密码", PASSWORD);
    await press(app, "解锁");
    await app.waitFor("text:GitHub");
  });

  test("shows the password while asked to, and hides it in the background", async () => {
    await lockNow(app);
    await press(app, "显示密码");
    await press(app, "隐藏密码");
    await press(app, "显示密码");
    await app.setLifecycle("background");
    await app.setLifecycle("active");
    await app.waitFor("role:button[显示密码]");
  });

  test("makes the user wait after five wrong passwords", async () => {
    await lockNow(app);
    for (let n = 0; n < 5; n++) {
      await app.type("label:密码", "wrong password");
      await press(app, "解锁");
      await app.waitFor("role:button[解锁]");
    }
    await app.waitFor("text:密码不正确，请在 30 秒后再试。");
    await app.type("label:密码", PASSWORD);
    await press(app, "解锁");
    expect(app.shows("已锁定")).toBe(true);
    expect(app.texts().some((text) => text.startsWith("错误次数过多"))).toBe(true);
  });

  test("locks at once in the background when asked to", async () => {
    await press(app, "设置");
    await app.press("role:radio[立即]");
    await app.setLifecycle("background");
    await app.setLifecycle("active");
    await app.waitFor("text:已锁定");
  });

  test("stays open for a short look elsewhere", async () => {
    await app.setLifecycle("background");
    await app.setLifecycle("active");
    expect(app.shows("还没有账户")).toBe(true);
  });

  test("renames and removes an account", async () => {
    await press(app, "手动输入密钥");
    await addByHand(app, "GitHub", "dana");
    await app.waitFor("role:button[扫码添加账户]");
    await app.press("text:GitHub");
    await press(app, "编辑账户");
    await app.clear("label:服务名称");
    await app.type("label:服务名称", "GitLab");
    await press(app, "保存");
    await app.waitFor("text:GitLab");
    await press(app, "编辑账户");
    app.onDialog(() => "取消");
    await press(app, "删除账户");
    expect(app.shows("编辑账户")).toBe(true);
    app.onDialog(() => "删除");
    await press(app, "删除账户");
    await app.waitFor("text:还没有账户");
  });

  test("changes the password", async () => {
    await press(app, "设置");
    await press(app, "修改密码");
    await app.type("label:当前密码", PASSWORD);
    await app.type("label:新密码", "Battery-Staple-2");
    await app.type("label:再次输入新密码", "Battery-Staple-2");
    await press(app, "保存新密码");
    await app.waitFor("role:button[立即锁定]");
    await press(app, "立即锁定");
    await app.type("label:密码", "Battery-Staple-2");
    await press(app, "解锁");
    await app.waitFor("text:还没有账户");
  });

  test("starts over when the password is forgotten", async () => {
    await lockNow(app);
    app.onDialog(() => "清除");
    await press(app, "忘记密码");
    await app.waitFor("text:设置解锁密码");
  });

  test("shows the open-source licences", async () => {
    await press(app, "设置");
    await press(app, "开源许可");
    expect(app.shows("Apache License 2.0")).toBe(true);
  });

  test("shows its version where it unlocks and in Settings", async () => {
    expect(app.shows(`v${config.version}`)).toBe(false);
    await lockNow(app);
    expect(app.shows(`v${config.version}`)).toBe(true);
    await app.type("label:密码", PASSWORD);
    await press(app, "解锁");
    await press(app, "设置");
    await app.waitFor(`role:button[版本, ${config.version}]`);
  });

  test("opens the page of releases in the browser, in the app's language", async () => {
    await press(app, "设置");
    await press(app, `版本, ${config.version}`);
    const [url] = app.openedUrls();
    expect(url.startsWith(`https://qhsong1227.github.io/codecask/zh-CN/releases/#v=${config.version}&os=`)).toBe(true);
    expect(app.requests()).toEqual([]);
    expect(app.dialogs()).toEqual([]);
  });

  test("says where the releases are when no browser opens", async () => {
    await app.failOpenUrls("*");
    await press(app, "设置");
    await press(app, `版本, ${config.version}`);
    expect(app.dialogs().map((dialog) => dialog.title)).toEqual(["无法打开浏览器"]);
  });

  test("changes the language at once", async () => {
    await press(app, "设置");
    await app.press("text:语言");
    await app.press("role:radio[繁體中文]");
    expect(app.shows("語言")).toBe(true);
    await app.press("role:radio[English]");
    expect(app.shows("Language")).toBe(true);
    await app.press("role:radio[System default]");
    expect(app.shows("语言")).toBe(true);
    expect(app.storage()["language"]).toBe("system");
  });

  test("changes the theme at once", async () => {
    await press(app, "设置");
    await app.press("text:主题");
    await app.press("role:radio[经典黑]");
    const dark = app.spanStyle("text:经典黑")?.color;
    await app.press("role:radio[简洁白]");
    expect(app.spanStyle("text:经典黑")?.color === dark).toBe(false);
  });

  test("lets the accounts move with a backup, for the right password", async () => {
    await press(app, "设置");
    await app.press("role:switch[随系统备份迁移]");
    await app.type("label:当前密码", "wrong password");
    await press(app, "开启");
    await app.waitFor("text:密码不正确。");
    await app.clear("label:当前密码");
    await app.type("label:当前密码", PASSWORD);
    await press(app, "开启");
    await app.waitFor("text:已开启随系统备份迁移");
    await app.press("role:switch[随系统备份迁移]");
    await app.waitFor("text:已关闭，新的备份无法在其他手机上打开");
  });

  test("offers typing where there is no camera", async () => {
    await press(app, "扫描二维码");
    await app.waitFor("text:这台设备没有可用的相机，请手动输入密钥。");
    await press(app, "手动输入密钥");
    expect(app.shows("手动添加")).toBe(true);
  });
});

describe("the camera", () => {
  const modules = { "vault-native": { "Phone.cameraAccess": async () => "granted" } };

  test("adds the account a QR code holds", async () => {
    const app = await open("./App.tsx", { locale: "zh-CN", modules });
    await setUp(app);
    await press(app, "扫描二维码");
    await app.nativeEvent("label:相机画面，对准二维码自动识别", "code", {
      text: `otpauth://totp/Example:dana?secret=${SECRET}&issuer=Example`,
    });
    await app.waitFor("text:Example");
    expect(app.shows("dana")).toBe(true);
  });

  test("says how to allow a camera that was refused, and tries again", async () => {
    let answer = "denied";
    const app = await open("./App.tsx", {
      locale: "zh-CN",
      modules: { "vault-native": { "Phone.cameraAccess": async () => answer } },
    });
    await setUp(app);
    await press(app, "扫描二维码");
    await app.waitFor("text:/没有相机权限/");
    answer = "granted";
    await app.setLifecycle("background");
    await app.setLifecycle("active");
    await app.waitFor("label:相机画面，对准二维码自动识别");
  });

  test("explains a code that is no account and scans on", async () => {
    const app = await open("./App.tsx", { locale: "zh-CN", modules });
    await setUp(app);
    await press(app, "扫描二维码");
    const camera = "label:相机画面，对准二维码自动识别";
    await app.nativeEvent(camera, "code", { text: "https://example.com" });
    expect(app.dialogs().map((dialog) => dialog.title)).toEqual(["无法添加"]);
    expect(app.nativeCommands(camera)?.map((command) => command.name)).toEqual(["resume"]);
  });
});
