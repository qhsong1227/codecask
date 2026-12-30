// Writes the site to dist/: English at the root, Chinese in zh-CN/. No packages needed: `node build.mjs`.
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";

process.chdir(import.meta.dirname);

const site = {
  name: { en: "Codecask", zh: "码匣" },
  repo: "https://github.com/qhsong1227/codecask",
  apk: "https://github.com/qhsong1227/codecask/releases/latest/download/codecask-android.apk",
};

const releases = JSON.parse(readFileSync("releases.json", "utf8"));

const copy = {
  en: {
    lang: "en", shots: "en", root: "", other: ["zh-CN/", "中文"],
    title: "Your sign-in codes, kept on your phone",
    intro: "Scan a QR code to add an account, then read its 6-digit code when you sign in. No sign-up, no server, no tracking.",
    android: "Download for Android", iphone: "Build for iPhone",
    need: "Needs Android 8 or iOS 15, or later.",
    nav: ["Features", "Security", "Install", "Questions"],
    alt: { home: "The account list, with no codes on it", code: "One account's code and the seconds left" },
    looks: "Open one account, see one code",
    looksText: "The list shows accounts only, so someone glancing at your screen sees no codes.",
    features: [
      ["No QR code? Type the key", "If you can't scan, add the account by entering its key by hand."],
      ["Unlock your way", "A password, a fingerprint or your face. It locks again after you leave the app."],
      ["Move to a new phone", "Turn it on and your encrypted accounts travel in the phone's system backup. Off by default."],
    ],
    security: "How your accounts are protected",
    layers: [
      ["Your password", "Argon2id turns it into a key. Five wrong tries start a wait that doubles each time."],
      ["Your phone's secure hardware", "Android Keystore or the iOS Keychain seals that key again. By default, a copied file is useless elsewhere."],
      ["Your accounts", "Encrypted with AES-256-GCM in one file on the phone."],
    ],
    install: "Install",
    steps: [
      ["Android", [`Download the <a href="${site.apk}">APK</a>.`, "Open it, and allow your browser to install apps when Android asks.", "Set a password, then scan your first QR code."]],
      ["iPhone", [`Get the <a href="${site.repo}">source code</a> on a Mac with Xcode.`, "Follow the README to build it with your own Apple account.", "The app works for 7 days with a free Apple account, or up to a year with a paid developer account.", "After that, build it again with the same account and install it over the old one. Don't delete the app first, and your accounts stay."]],
    ],
    faqTitle: "Questions",
    faq: [
      ["What if I forget my password?", "It can't be recovered. You would erase the data and add your accounts again, so keep each site's recovery codes."],
      ["Does it work with my site?", "It works with sites that offer a QR code for an authenticator app (TOTP). Counter-based codes (HOTP) and approve-a-sign-in prompts aren't supported."],
      ["Why does the Android app list the internet permission?", "The framework it is built with always adds it. The app's own code makes no network requests."],
    ],
    built: "Built with", license: "Open source",
    releases: {
      title: "Releases", latest: "Latest version", old: "A new version is out", current: "You're up to date", yours: "You have",
      keep: "Install it over the old one. Don't delete the app first, and your accounts stay.",
      isNew: "New", mine: "Yours",
      watch: `To hear about new versions, open <a href="${site.repo}">GitHub</a> and choose Watch > Custom > Releases.`,
    },
  },
  zh: {
    lang: "zh-CN", shots: "zhs", root: "../", other: ["../", "English"],
    title: "动态验证码，只留在你的手机里",
    intro: "扫描二维码添加账户，登录网站时查看 6 位验证码，每 30 秒更换一次。不用注册，没有服务器，也不追踪你。",
    android: "下载安卓版", iphone: "自行构建 iPhone 版",
    need: "需要 Android 8 或 iOS 15 及以上版本。",
    nav: ["功能", "安全", "安装", "常见问题"],
    alt: { home: "账户列表，不显示验证码", code: "一个账户的验证码和剩余秒数" },
    looks: "点开哪个账户，才显示哪个验证码",
    looksText: "列表里只有账户，旁人瞥见屏幕也看不到验证码。",
    features: [
      ["扫不了码也能添加", "手动输入网站提供的密钥即可。"],
      ["多种解锁方式", "密码、指纹或面容都可以。离开应用后会自动锁定。"],
      ["换手机也能带走", "开启后，加密的账户会随手机的系统备份迁移到新手机。默认关闭。"],
    ],
    security: "账户是怎样保护的",
    layers: [
      ["你的密码", "用 Argon2id 算出密钥。连续输错 5 次后需要等待，之后每次等待时间翻倍。"],
      ["手机的安全硬件", "再由 Android Keystore 或 iOS 钥匙串封装一层。默认情况下，文件被复制到别处也打不开。"],
      ["你的账户", "用 AES-256-GCM 加密，存成手机上的一个文件。"],
    ],
    install: "安装",
    steps: [
      ["安卓", [`下载 <a href="${site.apk}">APK 安装包</a>。`, "打开安装包，按系统提示允许浏览器安装应用。", "设置密码，然后扫描第一个二维码。"]],
      ["iPhone", [`在装有 Xcode 的 Mac 上获取<a href="${site.repo}">源代码</a>。`, "按 README 的说明，用你自己的 Apple 账号构建。", "免费 Apple 账号构建的应用 7 天后失效，付费开发者账号最长可用一年。", "到期后用同一个账号重新构建，直接覆盖安装。不要先删除应用，账户会保留。"]],
    ],
    faqTitle: "常见问题",
    faq: [
      ["忘记密码怎么办？", "密码无法找回，只能清除数据后重新添加账户。请保存好各网站提供的恢复码。"],
      ["支持哪些网站？", "只要网站提供给身份验证器扫描的二维码（TOTP）就可以用。不支持按次数生成的验证码（HOTP）和“批准登录”推送。"],
      ["安卓版为什么会列出联网权限？", "所用的开发框架会固定加上它，应用自己的代码里没有网络请求。"],
    ],
    built: "界面框架", license: "开源软件",
    releases: {
      title: "版本更新", latest: "最新版本", old: "有新版本", current: "已是最新版本", yours: "你用的是",
      keep: "直接覆盖安装，不要先卸载，账户会保留。",
      isNew: "新", mine: "你的版本",
      watch: `想及时知道新版本，可以打开 <a href="${site.repo}">GitHub</a>，选择 Watch > Custom > Releases。`,
    },
  },
};

const phone = (c, theme, page, extra = "") =>
  `<img class="phone ${extra}" src="${c.root}${c.shots}-${theme}-${page}.png" width="390" height="844" alt="${c.alt[page]}">`;

const head = (c, key, title, root) => `<!doctype html>
<html lang="${c.lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${site.name[key]} · ${title}</title>
<meta name="description" content="${c.intro}">
<meta property="og:title" content="${site.name[key]}">
<meta property="og:description" content="${c.intro}">
<link rel="icon" type="image/svg+xml" href="${root}icon.svg">
<link rel="stylesheet" href="${root}style.css">
</head>`;

const footer = (c, key, more = "") =>
  `<footer><div class="wrap"><span>${site.name[key]} · <a href="${site.repo}">${c.license}</a>${more}</span><span>${c.built} <a href="https://github.com/longbridge/nsh">Native Shell</a></span></div></footer>`;

const page = (c, key) => `${head(c, key, c.title, c.root)}
<body>
<div class="top">
  <header class="wrap">
    <a class="brand" href="#"><img src="${c.root}icon.svg" width="36" height="36" alt="">${site.name[key]}</a>
    <nav>${["features", "security", "install", "questions"].map((id, i) => `<a class="page" href="#${id}">${c.nav[i]}</a>`).join("")}<a href="${c.other[0]}" lang="${key === "en" ? "zh-CN" : "en"}">${c.other[1]}</a><a href="${site.repo}">GitHub</a></nav>
  </header>
  <section class="wrap hero">
    <div>
      <h1>${c.title}</h1>
      <p>${c.intro}</p>
      <div class="actions"><a class="button" href="${site.apk}">${c.android}</a><a class="button quiet" href="#install">${c.iphone}</a></div>
      <p class="need">${c.need}</p>
    </div>
    <div class="pair">${phone(c, "dark", "home", "back")}${phone(c, "light", "code", "front")}</div>
  </section>
</div>
<main>
<section id="features" class="wrap features">
  <h2>${c.looks}</h2><p>${c.looksText}</p>
  <dl>${c.features.map(([a, b]) => `<div><dt>${a}</dt><dd>${b}</dd></div>`).join("")}</dl>
</section>
<section id="security" class="band"><div class="wrap">
  <h2>${c.security}</h2>
  <ol class="layers">${c.layers.map(([a, b]) => `<li><h3>${a}</h3><p>${b}</p></li>`).join("")}</ol>
</div></section>
<section id="install" class="wrap">
  <h2>${c.install}</h2>
  <div class="two">${c.steps.map(([a, list]) => `<div><h3>${a}</h3><ol>${list.map((s) => `<li>${s}</li>`).join("")}</ol></div>`).join("")}</div>
</section>
<section id="questions" class="wrap">
  <h2>${c.faqTitle}</h2>
  <dl class="faq">${c.faq.map(([a, b]) => `<div><dt>${a}</dt><dd>${b}</dd></div>`).join("")}</dl>
</section>
</main>
${footer(c, key, ` · <a href="releases/">${c.releases.title}</a>`)}
</body>
</html>
`;

const releasesPage = (c, key) => {
  const r = c.releases;
  const root = `../${c.root}`;
  return `${head(c, key, r.title, root)}
<body>
<div class="top">
  <header class="wrap">
    <a class="brand" href="../"><img src="${root}icon.svg" width="36" height="36" alt="">${site.name[key]}</a>
    <nav><a id="other" href="../${c.other[0]}releases/" lang="${key === "en" ? "zh-CN" : "en"}">${c.other[1]}</a><a href="${site.repo}">GitHub</a></nav>
  </header>
  <section class="wrap status">
    <h1><span data-state="latest">${r.latest} ${releases[0].version}</span><span data-state="old" hidden>${r.old} ${releases[0].version}</span><span data-state="current" hidden>${r.current}</span></h1>
    <p data-state="old current" hidden>${r.yours} <span class="yours"></span></p>
    <div data-state="latest old">
      <div class="actions"><a class="button" data-os="android" href="${site.apk}">${c.android}</a><a class="button quiet" data-os="ios" href="../#install">${c.iphone}</a></div>
      <p class="need">${r.keep}</p>
    </div>
  </section>
</div>
<main>
<section class="wrap">
  <h2>${r.title}</h2>
  <ol class="releases">${releases.map((release) => `<li data-version="${release.version}">
    <div><h3>${release.version} <span class="tag new" hidden>${r.isNew}</span><span class="tag mine" hidden>${r.mine}</span></h3><time datetime="${release.date}">${release.date}</time></div>
    <ul>${release[key].map((note) => `<li>${note}</li>`).join("")}</ul></li>`).join("")}</ol>
  <p class="watch">${r.watch}</p>
</section>
</main>
${footer(c, key)}
<script src="${root}releases.js"></script>
</body>
</html>
`;
};

rmSync("dist", { recursive: true, force: true });
mkdirSync("dist/releases", { recursive: true });
mkdirSync("dist/zh-CN/releases", { recursive: true });
cpSync("public", "dist", { recursive: true });
writeFileSync("dist/index.html", page(copy.en, "en"));
writeFileSync("dist/zh-CN/index.html", page(copy.zh, "zh"));
writeFileSync("dist/releases/index.html", releasesPage(copy.en, "en"));
writeFileSync("dist/zh-CN/releases/index.html", releasesPage(copy.zh, "zh"));
