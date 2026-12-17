import { cpSync, existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const tauriDir = join(root, "src-tauri");
const androidDir = join(tauriDir, "gen", "android");
const appMain = join(androidDir, "app", "src", "main");
const manifestPath = join(appMain, "AndroidManifest.xml");

if (!existsSync(manifestPath)) {
  console.error(`[patch-android] ${manifestPath} tidak ditemukan. Jalankan "npx tauri android init" terlebih dahulu.`);
  process.exit(1);
}

const permissions = [
  ["android.permission.INTERNET"],
  ["android.permission.ACCESS_NETWORK_STATE"],
  ["android.permission.ACCESS_WIFI_STATE"],
  ["android.permission.CHANGE_WIFI_MULTICAST_STATE"],
  ["android.permission.CHANGE_WIFI_STATE"],
  ["android.permission.WAKE_LOCK"],
  ["android.permission.FOREGROUND_SERVICE"],
  ["android.permission.FOREGROUND_SERVICE_CONNECTED_DEVICE"],
  ["android.permission.POST_NOTIFICATIONS"],
  ["android.permission.CAMERA"],
  ["android.permission.VIBRATE"],
  ["android.permission.READ_EXTERNAL_STORAGE", 'android:maxSdkVersion="32"'],
  ["android.permission.WRITE_EXTERNAL_STORAGE", 'android:maxSdkVersion="29"'],
  ["android.permission.MANAGE_EXTERNAL_STORAGE", 'tools:ignore="ScopedStorage"'],
];

let manifest = readFileSync(manifestPath, "utf8");
const changes = [];

if (!manifest.includes('xmlns:tools="http://schemas.android.com/tools"')) {
  manifest = manifest.replace(
    /<manifest\b([^>]*?)>/,
    '<manifest$1\n    xmlns:tools="http://schemas.android.com/tools">',
  );
  changes.push("xmlns:tools");
}

const missing = permissions.filter(
  ([name]) => !new RegExp(`android:name="${name.replace(/\./g, "\\.")}"`).test(manifest),
);
if (missing.length > 0) {
  const lines = missing
    .map(([name, extra]) => `    <uses-permission android:name="${name}"${extra ? ` ${extra}` : ""} />`)
    .join("\n");
  manifest = manifest.replace(/(<manifest\b[^>]*>)/, `$1\n${lines}`);
  changes.push(...missing.map(([name]) => name.split(".").pop()));
}

const configChanges = [
  "orientation",
  "keyboardHidden",
  "keyboard",
  "screenSize",
  "smallestScreenSize",
  "screenLayout",
  "locale",
  "layoutDirection",
  "uiMode",
  "density",
  "fontScale",
  "fontWeightAdjustment",
  "navigation",
  "touchscreen",
  "colorMode",
  "mcc",
  "mnc",
];
const configPattern = /android:configChanges="([^"]*)"/;
const currentConfig = manifest.match(configPattern);
if (currentConfig) {
  const values = new Set(currentConfig[1].split("|").filter(Boolean));
  const missingConfig = configChanges.filter((value) => !values.has(value));
  if (missingConfig.length > 0) {
    const merged = [...values, ...missingConfig].join("|");
    manifest = manifest.replace(configPattern, `android:configChanges="${merged}"`);
    changes.push(`configChanges +${missingConfig.length}`);
  }
}

if (!manifest.includes("android:requestLegacyExternalStorage")) {
  manifest = manifest.replace(/<application\b/, '<application\n        android:requestLegacyExternalStorage="true"');
  changes.push("requestLegacyExternalStorage");
}

const openStart = "<!-- onetype-open-with:start -->";
const openEnd = "<!-- onetype-open-with:end -->";
const textTypes = ["text/markdown", "text/x-markdown", "text/plain"].map((type) => `android:mimeType="${type}"`);
const schemes = ['android:scheme="content"', 'android:scheme="file"'];
const pathPatterns = ["md", "MD", "markdown"].flatMap((ext) =>
  [0, 1, 2, 3].map((dots) => `android:pathPattern=".*${"\\\\..*".repeat(dots)}\\\\.${ext}"`),
);
const indent = "            ";
const intentFilter = (actions, data) =>
  [
    `${indent}<intent-filter>`,
    ...actions.map((action) => `${indent}    <action android:name="android.intent.action.${action}" />`),
    `${indent}    <category android:name="android.intent.category.DEFAULT" />`,
    ...data.map((attributes) => `${indent}    <data ${attributes} />`),
    `${indent}</intent-filter>`,
  ].join("\n");
const openWith = [
  `${indent}${openStart}`,
  intentFilter(["VIEW", "EDIT"], [...schemes, ...textTypes]),
  intentFilter(["VIEW", "EDIT"], [...schemes, 'android:host="*"', 'android:mimeType="*/*"', ...pathPatterns]),
  intentFilter(["SEND", "SEND_MULTIPLE"], textTypes),
  `${indent}${openEnd}`,
].join("\n");
const openBlock = new RegExp(`[ \\t]*${openStart}[\\s\\S]*?${openEnd}`);
const mainActivity = /(<activity\b[^>]*android:name="\.MainActivity"[^>]*>[\s\S]*?)(\n[ \t]*<\/activity>)/;
if (openBlock.test(manifest)) {
  manifest = manifest.replace(openBlock, () => openWith);
} else if (mainActivity.test(manifest)) {
  manifest = manifest.replace(mainActivity, (_, head, tail) => `${head}\n${openWith}${tail}`);
} else {
  console.error("[patch-android] Elemen MainActivity tidak ditemukan di AndroidManifest.xml.");
  process.exit(1);
}
changes.push("open-with intent filters");

function findFile(dir, name) {
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry);
    if (statSync(full).isDirectory()) {
      const found = findFile(full, name);
      if (found) return found;
    } else if (entry === name && !full.includes("generated")) {
      return full;
    }
  }
  return null;
}

const activityPath = findFile(join(appMain, "java"), "MainActivity.kt");
if (!activityPath) {
  console.error("[patch-android] MainActivity.kt tidak ditemukan di gen/android.");
  process.exit(1);
}
const pkg = readFileSync(activityPath, "utf8").match(/^package\s+([\w.`]+)/m)?.[1];
if (!pkg) {
  console.error("[patch-android] Nama package MainActivity tidak terbaca.");
  process.exit(1);
}

const serviceStart = "<!-- onetype-sync-service:start -->";
const serviceEnd = "<!-- onetype-sync-service:end -->";
const serviceIndent = "        ";
const serviceEntry = [
  `${serviceIndent}${serviceStart}`,
  `${serviceIndent}<service`,
  `${serviceIndent}    android:name="${pkg.replace(/`/g, "")}.SyncService"`,
  `${serviceIndent}    android:exported="false"`,
  `${serviceIndent}    android:stopWithTask="true"`,
  `${serviceIndent}    android:foregroundServiceType="connectedDevice" />`,
  `${serviceIndent}${serviceEnd}`,
].join("\n");
const serviceBlock = new RegExp(`[ \\t]*${serviceStart}[\\s\\S]*?${serviceEnd}`);
if (serviceBlock.test(manifest)) {
  manifest = manifest.replace(serviceBlock, () => serviceEntry);
} else if (/\n[ \t]*<\/application>/.test(manifest)) {
  manifest = manifest.replace(/(\n[ \t]*<\/application>)/, (tail) => `\n${serviceEntry}${tail}`);
} else {
  console.error("[patch-android] Elemen application tidak ditemukan di AndroidManifest.xml.");
  process.exit(1);
}
changes.push("sync service");

writeFileSync(manifestPath, manifest);

const activityDir = dirname(activityPath);
for (const name of ["MainActivity.kt", "SyncService.kt"]) {
  const template = readFileSync(join(tauriDir, "android", name), "utf8");
  writeFileSync(join(activityDir, name), template.replace("__PACKAGE__", pkg));
}
changes.push(`MainActivity + SyncService (${pkg})`);

const proguardPath = join(androidDir, "app", "proguard-rules.pro");
const keepRule = "-keepclassmembers class * {\n    @android.webkit.JavascriptInterface <methods>;\n}\n-keepattributes JavascriptInterface\n";
const proguard = existsSync(proguardPath) ? readFileSync(proguardPath, "utf8") : "";
if (!proguard.includes("@android.webkit.JavascriptInterface <methods>")) {
  writeFileSync(proguardPath, `${proguard.trimEnd()}\n\n${keepRule}`);
  changes.push("proguard JavascriptInterface");
}

const iconSource = join(tauriDir, "icons", "android");
if (existsSync(iconSource)) {
  cpSync(iconSource, join(appMain, "res"), { recursive: true, force: true });
  changes.push("launcher icons");
}

console.log(`[patch-android] Selesai: ${changes.join(", ")}`);
