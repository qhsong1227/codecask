// The app opens this page with `#v=1.0.0&os=android`.
const numbers = (version) => version.split(".").map(Number);
const newer = (a, b) => {
  const [x, y] = [numbers(a), numbers(b)];
  const at = x.findIndex((n, i) => n !== y[i]);
  return at >= 0 && x[at] > y[at];
};

function show() {
  const asked = new URLSearchParams(location.hash.slice(1));
  const yours = /^\d{1,5}\.\d{1,5}\.\d{1,5}$/.test(asked.get("v") ?? "") ? asked.get("v") : null;
  const releases = [...document.querySelectorAll("[data-version]")];
  const state = !yours ? "latest" : newer(releases[0].dataset.version, yours) ? "old" : "current";
  for (const part of document.querySelectorAll("[data-state]")) part.hidden = !part.dataset.state.split(" ").includes(state);
  for (const part of document.querySelectorAll("[data-os]")) part.hidden = ["android", "ios"].includes(asked.get("os")) && part.dataset.os !== asked.get("os");
  for (const part of document.querySelectorAll(".yours")) part.textContent = yours ?? "";
  for (const release of releases) {
    release.querySelector(".new").hidden = !yours || !newer(release.dataset.version, yours);
    release.querySelector(".mine").hidden = release.dataset.version !== yours;
  }
  const other = document.querySelector("#other");
  other.href = other.getAttribute("href").split("#")[0] + location.hash;
}

addEventListener("hashchange", show);
show();
