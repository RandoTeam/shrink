#!/usr/bin/env bash
# G5.6: release UI E2E на собственном AVD shrink_api37.
# Ставит подписанный release APK, сеет реальные фото/видео, проходит UI-сценарий
# (onboarding → scoped → library → plan → conversion), проверяет результаты через
# MediaStore и ffprobe (JPEG XL + AV1 10-bit), очищает тестовые строки/файлы.
# Требует собранный app/build/outputs/apk/release/app-release.apk и SHRINK_RELEASE_* при сборке.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

APK="${RELEASE_UI_APK:-app/build/outputs/apk/release/app-release.apk}"
[ -s "$APK" ] || { echo "verify-release-ui: нет $APK (соберите :app:assembleRelease с SHRINK_RELEASE_*)" >&2; exit 1; }
if [ -z "${SHRINK_RELEASE_STORE_FILE:-}" ]; then
  echo "verify-release-ui: задайте внешнюю подпись SHRINK_RELEASE_* (соберите подписанный release APK)" >&2
  exit 1
fi
bash scripts/emulator-up.sh >/dev/null

sdk_dir() {
  if [ -n "${ANDROID_HOME:-}" ]; then echo "$ANDROID_HOME"; return; fi
  if [ -n "${ANDROID_SDK_ROOT:-}" ]; then echo "$ANDROID_SDK_ROOT"; return; fi
  if [ -f local.properties ]; then sed -nE 's/^sdk\.dir=(.*)$/\1/p' local.properties | tail -n 1; fi
}
SDK="$(sdk_dir)"
ADB="${ADB:-$(command -v adb 2>/dev/null || true)}"
if [ -z "$ADB" ] && [ -n "$SDK" ] && [ -x "$SDK/platform-tools/adb" ]; then ADB="$SDK/platform-tools/adb"; fi
ADB="${ADB:-adb}"
SERIAL="$(sed -nE 's/.*"serial"[[:space:]]*:[[:space:]]*"([^"]+)".*/\1/p' .runtime/project-emulator.json | tail -n 1)"
[ -n "$SERIAL" ] || { echo "verify-release-ui: нет serial собственного эмулятора" >&2; exit 1; }
FFPROBE="${SHRINK_FFPROBE:-native/host/bin/ffprobe}"
[ -x "$FFPROBE" ] || FFPROBE="$(command -v ffprobe || true)"
[ -n "$FFPROBE" ] && [ -x "$FFPROBE" ] || { echo "verify-release-ui: нет ffprobe" >&2; exit 1; }

PKG=dev.randoteam.shrink
TMP="$(mktemp -d "${TMPDIR:-/tmp}/shrink-release-ui.XXXXXX")"
cleanup() {
  local s="$SERIAL"
  python3 - "$ADB" "$s" <<'PY' || true
import re, subprocess, sys
adb, serial = sys.argv[1], sys.argv[2]
def sh(*args, timeout=10):
    try:
        return subprocess.run([adb, "-s", serial, "shell", *args], text=True, capture_output=True, timeout=timeout).stdout
    except Exception:
        return ""
for uri in ["content://media/external/images/media", "content://media/external/video/media"]:
    out = sh("content", "query", "--uri", uri, "--projection", "_id:_display_name:relative_path")
    for line in out.splitlines():
        if "ShrinkReleaseE2E" in line or "release-photo" in line or "release-video" in line:
            m = re.search(r"_id=(\d+)", line)
            if m:
                sh("content", "delete", "--uri", f"{uri}/{m.group(1)}")
PY
  timeout 10 "$ADB" -s "$s" shell rm -rf /sdcard/Pictures/ShrinkReleaseE2E /sdcard/Movies/ShrinkReleaseE2E >/dev/null 2>&1 || true
  timeout 10 "$ADB" -s "$s" shell rm -rf /sdcard/Pictures/Shrink/ShrinkReleaseE2E /sdcard/Movies/Shrink/ShrinkReleaseE2E >/dev/null 2>&1 || true
  timeout 10 "$ADB" -s "$s" uninstall "$PKG" >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap cleanup EXIT

timeout 30 "$ADB" -s "$SERIAL" uninstall "$PKG" >/dev/null 2>&1 || true
timeout 60 "$ADB" -s "$SERIAL" install "$APK" >/dev/null
timeout 15 "$ADB" -s "$SERIAL" shell pm grant "$PKG" android.permission.READ_MEDIA_IMAGES >/dev/null 2>&1 || true
timeout 15 "$ADB" -s "$SERIAL" shell pm grant "$PKG" android.permission.READ_MEDIA_VIDEO >/dev/null 2>&1 || true

# Чистая MediaStore-сцена собственного AVD: удаляем прежние тестовые строки.
python3 - "$ADB" "$SERIAL" <<'PY'
import re, subprocess, sys
adb, serial = sys.argv[1], sys.argv[2]
def sh(*args):
    return subprocess.run([adb, "-s", serial, "shell", *args], text=True, capture_output=True).stdout
for uri in ["content://media/external/images/media", "content://media/external/video/media"]:
    out = sh("content", "query", "--uri", uri, "--projection", "_id")
    ids = re.findall(r"_id=(\d+)", out)
    for row_id in ids:
        sh("content", "delete", "--uri", f"{uri}/{row_id}")
PY

timeout 20 "$ADB" -s "$SERIAL" shell mkdir -p /sdcard/Pictures/ShrinkReleaseE2E /sdcard/Movies/ShrinkReleaseE2E >/dev/null
timeout 30 "$ADB" -s "$SERIAL" push app/src/androidTest/assets/fixtures/photo64.png /sdcard/Pictures/ShrinkReleaseE2E/release-photo.png >/dev/null
timeout 30 "$ADB" -s "$SERIAL" push app/src/androidTest/assets/fixtures/tiny-video.mp4 /sdcard/Movies/ShrinkReleaseE2E/release-video.mp4 >/dev/null
timeout 15 "$ADB" -s "$SERIAL" shell am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Pictures/ShrinkReleaseE2E/release-photo.png >/dev/null
timeout 15 "$ADB" -s "$SERIAL" shell am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Movies/ShrinkReleaseE2E/release-video.mp4 >/dev/null
python3 - "$ADB" "$SERIAL" <<'PY'
import subprocess, sys, time
adb, serial = sys.argv[1], sys.argv[2]
def sh(*args):
    return subprocess.run([adb, "-s", serial, "shell", *args], text=True, capture_output=True).stdout
deadline = time.time() + 15
while time.time() < deadline:
    img = sh("content", "query", "--uri", "content://media/external/images/media", "--projection", "_display_name")
    vid = sh("content", "query", "--uri", "content://media/external/video/media", "--projection", "_display_name")
    if "release-photo.png" in img and "release-video.mp4" in vid:
        break
    time.sleep(0.5)
else:
    raise SystemExit("verify-release-ui: seeded media not indexed")
PY

timeout 10 "$ADB" -s "$SERIAL" logcat -c
timeout 10 "$ADB" -s "$SERIAL" shell am start -n "$PKG/.MainActivity" >/dev/null

# UI-сценарий через UiAutomator dump (EN/RU тексты, скролл при необходимости).
python3 - "$ADB" "$SERIAL" "$TMP" <<'PY'
import re, subprocess, sys, time, xml.etree.ElementTree as ET
adb, serial, tmp = sys.argv[1], sys.argv[2], sys.argv[3]
def sh(*args, timeout=15):
    return subprocess.run([adb, "-s", serial, "shell", *args], text=True, capture_output=True, timeout=timeout).stdout
def dump():
    for _ in range(4):
        sh("uiautomator", "dump", "/sdcard/shrink-ui.xml")
        out = sh("cat", "/sdcard/shrink-ui.xml")
        if "<hierarchy" in out:
            try:
                return ET.fromstring(out)
            except ET.ParseError:
                pass
        time.sleep(0.4)
    return None
def nodes(root):
    if root is None: return []
    out = []
    for n in root.iter("node"):
        txt = n.attrib.get("text", "") or ""
        desc = n.attrib.get("content-desc", "") or ""
        out.append((txt + " " + desc, n.attrib, n))
    return out
def find(pattern, root=None, enabled_only=False):
    rx = re.compile(pattern, re.I)
    root = root if root is not None else dump()
    for label, attr, n in nodes(root):
        if rx.search(label.strip()):
            if enabled_only and attr.get("enabled") == "false":
                continue
            return attr, n
    return None
def tap(attr):
    b = attr.get("bounds", "[0,0][0,0]")
    m = re.findall(r"-?\d+", b)
    if len(m) != 4: raise RuntimeError(f"bad bounds {b}")
    x1,y1,x2,y2 = map(int, m)
    sh("input", "tap", str((x1+x2)//2), str((y1+y2)//2))
def wait(pattern, timeout=20, enabled_only=False, scroll=False):
    deadline = time.time() + timeout
    while time.time() < deadline:
        root = dump()
        found = find(pattern, root, enabled_only)
        if found: return found
        if scroll:
            sh("input", "swipe", "540", "1900", "540", "700", "250")
        time.sleep(0.6)
    raise SystemExit(f"verify-release-ui: UI element not found: {pattern}")

# 1) onboarding -> scoped mode
if find(r"(continue in scoped|продолжить в scoped)"):
    tap(wait(r"(continue in scoped|продолжить в scoped)", timeout=15)[0]); time.sleep(1.2)
# 2) home -> library
tap(wait(r"(open library|открыть библиотеку)", timeout=20, scroll=True)[0]); time.sleep(1.5)
# 3) library: select found and open plan
tap(wait(r"(select found|выбрать найденные)", timeout=25, enabled_only=True)[0]); time.sleep(0.8)
tap(wait(r"(to plan|к плану)", timeout=15, enabled_only=True)[0]); time.sleep(2.0)
# 4) plan: wait for probe and enabled Start conversion; scroll to button
start = wait(r"(start conversion|начать конвертацию)", timeout=45, enabled_only=True, scroll=True)
tap(start[0]); time.sleep(1.5)
# 5) progress screen is active; conversion verified via MediaStore below.
print("UI scenario reached conversion; app package:", sh("dumpsys", "activity", "activities").split("topResumedActivity")[1][:150] if "topResumedActivity" in sh("dumpsys", "activity", "activities") else "?")
PY

# Ожидание публикации результатов в MediaStore (до 150 с) и проверка ffprobe.
python3 - "$ADB" "$SERIAL" "$FFPROBE" "$TMP" <<'PY'
import os, re, subprocess, sys, time
adb, serial, ffprobe, tmp = sys.argv[1:5]
def sh(*args, timeout=20):
    return subprocess.run([adb, "-s", serial, "shell", *args], text=True, capture_output=True, timeout=timeout).stdout
def pull(src, dst):
    subprocess.run([adb, "-s", serial, "pull", src, dst], check=True, text=True, capture_output=True)
def probe(path):
    out = subprocess.run([ffprobe, "-v", "error", "-show_entries", "stream=codec_name,pix_fmt", "-of", "json", path], text=True, capture_output=True)
    return out.stdout
deadline = time.time() + 150
while True:
    imgs = sh("content", "query", "--uri", "content://media/external/images/media", "--projection", "_display_name:relative_path:_size")
    vids = sh("content", "query", "--uri", "content://media/external/video/media", "--projection", "_display_name:relative_path:_size")
    jxl = re.findall(r"_display_name=([^,\n]+\.(?:jxl)), relative_path=([^,\n]+), _size=(\d+)", imgs, re.I)
    mp4 = re.findall(r"_display_name=([^,\n]+\.(?:mp4|mkv|webm)), relative_path=([^,\n]+), _size=(\d+)", vids, re.I)
    jxl = [x for x in jxl if "ShrinkReleaseE2E" in x[1] and x[1].startswith("Pictures/Shrink/")]
    mp4 = [x for x in mp4 if "ShrinkReleaseE2E" in x[1] and x[1].startswith("Movies/Shrink/")]
    if jxl and mp4:
        break
    if time.time() > deadline:
        raise SystemExit(f"verify-release-ui: outputs not published (jxl={jxl}, mp4={mp4})")
    time.sleep(2)
name_j, rel_j, size_j = jxl[0]
name_v, rel_v, size_v = mp4[0]
jxl_local = os.path.join(tmp, "out.jxl")
mp4_local = os.path.join(tmp, "out.mp4")
pull(f"/sdcard/{rel_j}{name_j}", jxl_local)
pull(f"/sdcard/{rel_v}{name_v}", mp4_local)
assert int(size_j) > 0 and int(size_v) > 0
pj = probe(jxl_local)
if not re.search(r'"codec_name":\s*"(jxl|jpegxl)"', pj):
    raise SystemExit(f"verify-release-ui: host ffprobe does not see JPEG XL: {pj}")
pv = probe(mp4_local)
if not re.search(r'"codec_name":\s*"av1"', pv) or "10" not in pv:
    raise SystemExit(f"verify-release-ui: host ffprobe does not see AV1 10-bit: {pv}")
print(f"RELEASE UI OK: {rel_j}{name_j} ({size_j} B, jxl) + {rel_v}{name_v} ({size_v} B, av1 10-bit)")
PY

if timeout 10 "$ADB" -s "$SERIAL" logcat -d -b crash | grep -q 'FATAL EXCEPTION'; then
  timeout 10 "$ADB" -s "$SERIAL" logcat -d -b crash | tail -40
  exit 1
fi
echo "RELEASE UI OK"
