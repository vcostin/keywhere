// Fills the Download section from the latest GitHub release. This is the site's only network
// request besides its own files. Nothing here names a version or a versioned file: release
// files are sorted into types by their file name pattern, and a file that matches no pattern
// still shows up under "Other files". The install notes only show commands for files the
// release has. Without the API (no JS, offline, rate-limited) every link points at the Releases
// page and no file is described.

const REPO = "vcostin/keywhere";
const RELEASES = `https://github.com/${REPO}/releases`;
const LATEST = `${RELEASES}/latest`;
const API = `https://api.github.com/repos/${REPO}/releases/latest`;

/**
 * Download types, in display order. `test` runs on the file name. The text is about the kind
 * of file, so it stays true from one release to the next (see packaging/release-notes.sh).
 */
const TYPES = [
  {
    id: "appimage",
    os: "linux",
    arch: "x86_64",
    test: /-x86_64\.AppImage$/i,
    kind: "AppImage",
    tag: "recommended",
    desc: "Any distribution. Updates itself from the app.",
  },
  {
    id: "deb",
    os: "linux",
    arch: "x86_64",
    test: /_amd64\.deb$/i,
    kind: ".deb",
    desc: "Debian, Ubuntu 22.04+. Install the next .deb to update.",
  },
  {
    id: "rpm",
    os: "linux",
    arch: "x86_64",
    test: /\.x86_64\.rpm$/i,
    kind: ".rpm",
    desc: "Fedora, openSUSE. Install the next .rpm to update.",
  },
  {
    id: "appimage-arm64",
    os: "linux",
    arch: "arm64",
    test: /-aarch64\.AppImage$/i,
    kind: "AppImage, ARM",
    desc: "Raspberry Pi 4 and 5 with a 64-bit system, other 64-bit ARM. Updates itself from the app.",
  },
  {
    id: "deb-arm64",
    os: "linux",
    arch: "arm64",
    test: /_arm64\.deb$/i,
    kind: ".deb, ARM",
    desc: "Raspberry Pi OS 12+ (64-bit), Debian 12+, Ubuntu 22.04+ on 64-bit ARM. Install the next .deb to update.",
  },
  {
    id: "rpm-arm64",
    os: "linux",
    arch: "arm64",
    test: /\.aarch64\.rpm$/i,
    kind: ".rpm, ARM",
    desc: "Fedora, openSUSE on 64-bit ARM. Install the next .rpm to update.",
  },
  {
    id: "mac-arm64",
    os: "macos",
    test: /-macos-arm64\.dmg$/i,
    kind: "Apple silicon",
    desc: "M1 and newer. Updates itself from the app.",
  },
  {
    id: "mac-x64",
    os: "macos",
    test: /-macos-x64\.dmg$/i,
    kind: "Intel",
    desc: "Older Intel Macs. Updates itself from the app.",
  },
  {
    id: "win-setup",
    os: "windows",
    test: /-setup\.exe$/i,
    kind: "Installer (.exe)",
    tag: "recommended",
    desc: "Installs for your user, no admin rights, with a Start menu entry and an uninstaller. Updates itself.",
  },
  {
    id: "win-portable",
    os: "windows",
    test: /-portable\.exe$/i,
    kind: "Portable .exe",
    desc: "A single program, nothing to install. Put it anywhere and run it. Updates itself.",
  },
  {
    id: "win-msi",
    os: "windows",
    test: /\.msi$/i,
    kind: "MSI",
    desc: "Installs for all users in Program Files (admin rights). Install the next MSI to update.",
  },
];

/** Files that aren't downloads for people. They're listed under "Other files" with a note. */
const SIDE_FILES = [
  { test: /\.app\.zip$/i, desc: "For the in-app updater on macOS. Download the .dmg instead." },
  { test: /^latest\.json$/i, desc: "Update manifest, read by the in-app updater." },
  { test: /^latest\.json\.minisig$/i, desc: "Signature of the update manifest." },
];
const SUMS_FILE = /^SHA256SUMS$/;

/**
 * The file the big button downloads, per OS (Linux: per CPU), first match wins. macOS needs a
 * choice, so it scrolls.
 */
const PRIMARY = { linux: ["appimage"], "linux-arm64": ["appimage-arm64"], windows: ["win-setup", "win-portable"] };
const OS_NAMES = { linux: "Linux", macos: "macOS", windows: "Windows" };

/** Only links into this repository are used; anything else keeps the static fallback. */
const SAFE_URL = /^https:\/\/github\.com\/vcostin\/keywhere\//;
const safeUrl = (u) => (typeof u === "string" && SAFE_URL.test(u) ? u : null);

function detectOs() {
  const ua = navigator.userAgent;
  const platform = navigator.userAgentData?.platform || navigator.platform || "";
  if (/Android|iPhone|iPad|iPod/i.test(ua)) return "mobile";
  if (/Win/i.test(platform) || /Windows/i.test(ua)) return "windows";
  if (/Mac/i.test(platform) || /Macintosh|Mac OS X/i.test(ua)) {
    // iPadOS reports itself as a Mac but has touch.
    return navigator.maxTouchPoints > 1 ? "mobile" : "macos";
  }
  if (/Linux|X11|CrOS/i.test(platform + ua)) return "linux";
  return "unknown";
}

/**
 * The CPU of a Linux visitor: "arm64", "x86_64", or "32bit" (32-bit x86 or ARM, e.g. 32-bit
 * Raspberry Pi OS, which none of the builds run on). Firefox names it in the user agent
 * ("X11; Linux aarch64"); Chromium freezes that to x86_64 but keeps navigator.platform
 * ("Linux aarch64", "Linux armv7l") and has client hints, read later by refineLinuxArch.
 * Unknown counts as x86_64, the common case.
 */
function detectLinuxArch() {
  const s = `${navigator.platform || ""} ${navigator.userAgent}`;
  if (/aarch64|arm64/i.test(s)) return "arm64";
  if (/armv[5-8]|armhf|\bi[3-6]86\b/i.test(s) && !/x86_64|amd64/i.test(s)) return "32bit";
  return "x86_64";
}

/** Chromium's client hints, when the browser has them: more reliable than the strings above. */
async function refineLinuxArch() {
  try {
    const h = await navigator.userAgentData?.getHighEntropyValues?.(["architecture", "bitness"]);
    if (!h?.architecture) return;
    if (h.bitness === "32") linuxArch = "32bit";
    else if (h.architecture === "arm") linuxArch = "arm64";
    else if (h.architecture === "x86") linuxArch = "x86_64";
  } catch {
    // No hints: keep what the strings said.
  }
}

function formatBytes(n) {
  if (!Number.isFinite(n) || n <= 0) return "";
  if (n < 1024 * 1024) return `${Math.max(1, Math.round(n / 1024))} KB`;
  const mb = n / (1024 * 1024);
  return mb >= 10 ? `${Math.round(mb)} MB` : `${mb.toFixed(1)} MB`;
}

function sha256Of(asset) {
  const d = String(asset.digest ?? "");
  return /^sha256:[0-9a-f]{64}$/i.test(d) ? d.slice(7).toLowerCase() : "";
}

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text) node.textContent = text;
  return node;
}

const $ = (id) => document.getElementById(id);
const primary = $("primary-download");
const primaryLabel = $("primary-label");
const primaryMeta = $("primary-meta");
const ctaStatus = $("cta-status");
const dlStatus = $("dl-status");
const dlVersion = $("dl-version");
const sumsLink = $("sums-link");
const otherFiles = $("other-files");

const os = detectOs();
// A Pi gets the ARM AppImage on the big button, and never the x86 one.
let linuxArch = os === "linux" ? detectLinuxArch() : "";
const cards = [...document.querySelectorAll(".platform[data-os]")];

function markYours() {
  const card = cards.find((c) => c.dataset.os === os);
  if (!card) return;
  card.classList.add("is-yours");
  // The visitor's platform comes first, in the DOM so focus and reading order match the screen.
  card.parentElement.prepend(card);
  card.querySelector(".platform-head").append(el("span", "tag tag-ok yours-badge", "Your system"));
}

function setStatus(text, link) {
  const parts = [text];
  if (link) {
    const a = el("a", "", link.text);
    a.href = link.href;
    parts.push(" ", a, ".");
  }
  dlStatus.replaceChildren(...parts);
}

/** One download row for a release file. */
function fileRow(type, asset) {
  const li = el("li", "file");
  li.dataset.type = type.id;
  const a = el("a", "file-link");
  a.href = safeUrl(asset.browser_download_url) ?? LATEST;
  const kind = el("span", "file-kind", type.kind);
  if (type.tag) kind.append(" ", el("span", "tag tag-accent", type.tag));
  a.append(kind, el("span", "file-desc", type.desc), el("span", "file-name", asset.name));
  const size = formatBytes(asset.size);
  if (size) a.append(el("span", "file-meta", size));
  li.append(a);
  return li;
}

/**
 * The line under the big button: text plus an in-page link. A link to a platform card also opens
 * that card's install / first-start notes, so the answer is right there after the scroll.
 */
function setCta(text, linkText, target) {
  if (!linkText) return ctaStatus.replaceChildren(text);
  const a = el("a", "", linkText);
  a.href = `#${target}`;
  opensHowto(a, target);
  ctaStatus.replaceChildren(text, a, ".");
}

/** A link to a platform card also opens that card's install / first-start notes. */
function opensHowto(link, target) {
  const card = document.getElementById(target);
  const howto = card?.classList.contains("platform") ? card.querySelector(".howto") : null;
  if (howto) link.addEventListener("click", () => (howto.open = true));
}

/** Without release data the cards keep their plain link to GitHub Releases and no commands show. */
function fallback(message) {
  setCta(`${message} `, "See all downloads", "download");
  setStatus(message + " All files are on ", { text: "GitHub Releases", href: LATEST });
}

/** Sorts a release's files into download types, the checksum file and everything else. */
function classify(assets) {
  const byType = new Map(TYPES.map((t) => [t.id, []]));
  const other = [];
  let sums = null;
  for (const asset of assets) {
    const name = String(asset.name ?? "");
    if (SUMS_FILE.test(name)) {
      sums = asset;
      continue;
    }
    const side = SIDE_FILES.find((s) => s.test.test(name));
    const type = side ? null : TYPES.find((t) => t.test.test(name));
    if (type) byType.get(type.id).push(asset);
    else other.push({ asset, desc: side?.desc ?? "" });
  }
  for (const list of byType.values()) list.sort((a, b) => a.name.localeCompare(b.name));
  other.sort((a, b) => a.asset.name.localeCompare(b.asset.name));
  return { byType, other, sums };
}

function renderCards(byType, version) {
  for (const card of cards) {
    const types = TYPES.filter((t) => t.os === card.dataset.os);
    const rows = types.flatMap((t) => byType.get(t.id).map((asset) => fileRow(t, asset)));
    const list = card.querySelector(".files");

    if (!rows.length) {
      const note = el("p", "platform-note", `Version ${version} has no ${OS_NAMES[card.dataset.os]} build. `);
      const a = el("a", "", "See all releases");
      a.href = RELEASES;
      note.append(a, ".");
      list.replaceWith(note);
      continue;
    }
    list.replaceChildren(...rows);

    // This platform's checksums (GitHub's asset digests), folded away under the file list.
    const withSums = types.flatMap((t) => byType.get(t.id)).filter((asset) => sha256Of(asset));
    if (withSums.length) {
      const details = el("details", "sums");
      details.append(el("summary", "", "SHA-256 checksums"));
      const dl = el("dl");
      for (const asset of withSums) dl.append(el("dt", "", asset.name), el("dd", "", sha256Of(asset)));
      details.append(dl);
      list.after(details);
    }
  }
}

/**
 * Install notes and checks only describe files the release has. Every element with data-types
 * stays hidden until the release has a file of one of those types ("sums" is SHA256SUMS). A
 * <pre data-types> with <code data-template> gets one command per matching file, with {name}
 * and {sha256} filled in; extra copies are clones of the <pre>, so they keep its copy button
 * (site.js handles copy clicks by delegation).
 */
function showCommands(byType, sums) {
  const assetsOf = (node) =>
    node.dataset.types.split(/\s+/).flatMap((id) => (id === "sums" ? (sums ? [sums] : []) : byType.get(id) ?? []));

  for (const pre of document.querySelectorAll("pre[data-types]")) {
    const code = pre.querySelector("code[data-template]");
    const template = code.dataset.template;
    const needsSum = template.includes("{sha256}");
    const assets = assetsOf(pre).filter((asset) => !needsSum || sha256Of(asset));
    pre.hidden = !assets.length;
    if (!assets.length) continue;
    // Function replacers: a "$" in a file name must not act as a replacement pattern.
    const text = (asset) =>
      template.replaceAll("{name}", () => asset.name).replaceAll("{sha256}", () => sha256Of(asset));
    code.textContent = text(assets[0]);
    let last = pre;
    for (const asset of assets.slice(1)) {
      const copy = pre.cloneNode(true);
      copy.querySelector("code").textContent = text(asset);
      last.after(copy);
      last = copy;
    }
  }
  // A wrapper shows when one of its commands did (a {sha256} command needs digests), or, if it
  // has no filled commands, when the release has a file of one of its types.
  for (const node of document.querySelectorAll("[data-types]:not(pre)")) {
    const pres = node.querySelectorAll("pre[data-types]");
    node.hidden = pres.length ? ![...pres].some((pre) => !pre.hidden) : !assetsOf(node).length;
  }
}

function renderOther(other) {
  if (!other.length) return;
  const list = otherFiles.querySelector("ul");
  for (const { asset, desc } of other) {
    const li = el("li");
    const a = el("a", "", asset.name);
    a.href = safeUrl(asset.browser_download_url) ?? LATEST;
    li.append(a);
    const size = formatBytes(asset.size);
    if (size) li.append(el("span", "file-meta", ` ${size}`));
    if (desc) li.append(el("span", "other-desc", desc));
    list.append(li);
  }
  otherFiles.hidden = false;
}

function renderPrimary(byType, version) {
  if (os === "mobile" || os === "unknown") {
    if (os === "mobile") setCta(`Keywhere is a desktop app for Linux, macOS and Windows. Latest: ${version}.`);
    else setCta(`Latest: ${version}. `, "Pick your platform", "download");
    return;
  }
  if (os === "linux" && linuxArch === "32bit") {
    primary.href = "#dl-linux";
    primaryLabel.textContent = "See Linux requirements";
    primaryMeta.textContent = `Version ${version}`;
    setCta("Keywhere needs a 64-bit system. On a Raspberry Pi, install the 64-bit Raspberry Pi OS. ", "Linux downloads", "dl-linux");
    return;
  }
  const arm = os === "linux" && linuxArch === "arm64";
  const name = arm ? "Linux (ARM)" : OS_NAMES[os];
  const pick = (PRIMARY[arm ? "linux-arm64" : os] ?? []).map((id) => [TYPES.find((t) => t.id === id), byType.get(id)[0]]).find(([, a]) => a);
  const mine = (t) => t.os === os && (os !== "linux" || t.arch === (arm ? "arm64" : "x86_64"));
  const hasAny = TYPES.some((t) => mine(t) && byType.get(t.id).length);
  if (pick) {
    const [type, asset] = pick;
    primary.href = safeUrl(asset.browser_download_url) ?? LATEST;
    primaryLabel.textContent = `Download for ${name}`;
    primaryMeta.textContent = [type.kind, version, formatBytes(asset.size)].filter(Boolean).join(" · ");
    if (os === "linux") setCta("Prefer a .deb or .rpm? ", "All Linux downloads", "dl-linux");
    else setCta("Unsigned preview: ", "other Windows files and first start", "dl-windows");
  } else if (hasAny) {
    primary.href = `#dl-${os}`;
    opensHowto(primary, `dl-${os}`);
    primaryLabel.textContent = `Download for ${name}`;
    primaryMeta.textContent = os === "macos" ? `Apple silicon or Intel · ${version}` : `Version ${version}`;
    if (os === "linux") setCta("", "All Linux downloads", "dl-linux");
    else setCta("Unsigned preview: ", `${name} files and first start`, `dl-${os}`);
  } else {
    primary.href = "#download";
    primaryLabel.textContent = "See all downloads";
    primaryMeta.textContent = `Version ${version}`;
    if (os === "linux") setCta(`Version ${version} has no ${arm ? "ARM" : "x86"} build. `, "All Linux downloads", "dl-linux");
    else setCta(`Version ${version} has no ${name} build. `, "See all downloads", "download");
  }
}

async function main() {
  markYours();

  let release;
  try {
    const res = await fetch(API, { headers: { Accept: "application/vnd.github+json" }, referrerPolicy: "no-referrer" });
    if (res.status === 404) return fallback("No release has been published yet.");
    if (!res.ok) return fallback("Couldn't read the latest release from GitHub.");
    release = await res.json();
  } catch {
    return fallback("Couldn't reach GitHub.");
  }

  const version = String(release?.tag_name ?? "").replace(/^v/, "");
  if (!/^\d+\.\d+\.\d+$/.test(version)) return fallback("Couldn't read the latest release from GitHub.");
  const releaseUrl = safeUrl(release.html_url) ?? LATEST;
  const assets = (Array.isArray(release.assets) ? release.assets : []).filter(
    (a) => a && typeof a.name === "string" && safeUrl(a.browser_download_url),
  );
  const { byType, other, sums } = classify(assets);

  dlVersion.textContent = ` ${version}`;
  const date = release.published_at ? new Date(release.published_at) : null;
  const when =
    date && !Number.isNaN(date.valueOf())
      ? date.toLocaleDateString("en", { year: "numeric", month: "long", day: "numeric" })
      : "";
  setStatus(`Version ${version}${when ? `, released ${when}` : ""}. Release notes and older versions are on `, {
    text: "GitHub Releases",
    href: releaseUrl,
  });
  if (sums) sumsLink.href = safeUrl(sums.browser_download_url) ?? LATEST;

  if (os === "linux") await refineLinuxArch();
  renderCards(byType, version);
  showCommands(byType, sums);
  renderOther(other);
  renderPrimary(byType, version);
}

main();
