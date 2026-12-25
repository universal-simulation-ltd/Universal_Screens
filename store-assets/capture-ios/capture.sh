#!/bin/bash
# Captures the iPhone app for the store pictures into raw/iphone/.
#   store-assets/capture-ios/capture.sh <simulator udid (iPhone 17 Pro Max)>
set -e
HERE="$(cd "$(dirname "$0")" && pwd)"; SA="$HERE/.."; ROOT="$SA/.."; U="$1"
W="${TMPDIR:-/tmp}/screens-store-shots"; mkdir -p "$W/ios"
rsync -a --delete --exclude build --exclude '*.xcodeproj' "$ROOT/apps/ios/" "$W/ios/"; mkdir -p "$W/ios/StoreShots"; cp "$HERE/StoreShots.swift" "$W/ios/StoreShots/"
python3 - "$W/ios/project.yml" "$ROOT" <<'P'
import sys,os
p,root=sys.argv[1],os.path.realpath(sys.argv[2]); s=open(p).read()
s=s.replace('../web/knowledge',root+'/apps/web/knowledge').replace('$(SRCROOT)/../../crates',root+'/crates')
s+='''
  StoreShots:
    type: bundle.ui-testing
    platform: iOS
    sources: [StoreShots]
    dependencies: [{target: ScreenExtender}]
    settings: {base: {PRODUCT_BUNDLE_IDENTIFIER: uk.co.unisim.screens.shots, GENERATE_INFOPLIST_FILE: YES, SWIFT_VERSION: "5.0"}}
schemes:
  StoreShots:
    build: {targets: {ScreenExtender: all, StoreShots: [test]}}
    test: {targets: [StoreShots]}
'''
open(p,'w').write(s)
P
# No Nearby list: it would show the real computers on this network.
sed -i '' 's/guard browser == nil else { return }/return/' "$W/ios/ScreenExtender/ConnectView.swift"; ! grep -q 'guard browser == nil' "$W/ios/ScreenExtender/ConnectView.swift"
(cd "$W/ios" && xcodegen generate -q)
xcrun simctl bootstatus "$U" -b >/dev/null
xcrun simctl ui "$U" appearance light
xcrun simctl status_bar "$U" override --time 9:41 --batteryState charged --batteryLevel 100 --wifiBars 3 --cellularBars 4
H="$SA/capture-host/target/release/capture-host"; "$H" "$SA/scenes" film 9200 & P1=$!; "$H" "$SA/scenes" doc 9201 & P2=$!; trap 'kill $P1 $P2' EXIT
rm -rf "$W/r.xcresult" "$W/out"
xcodebuild -project "$W/ios/ScreenExtender.xcodeproj" -scheme StoreShots -destination "id=$U" -derivedDataPath "$W/dd" -resultBundlePath "$W/r.xcresult" CODE_SIGNING_ALLOWED=NO test 2>&1 | grep -E "error:|Test Case.*(passed|failed)|TEST" || true
xcrun xcresulttool export attachments --path "$W/r.xcresult" --output-path "$W/out" >/dev/null
python3 - "$W/out" "$SA/raw/iphone" <<'P'
import json,shutil,sys,re
for t in json.load(open(sys.argv[1]+'/manifest.json')):
    for a in t['attachments']:
        n=re.sub(r'_\d+_[0-9A-F-]+\.png$','.png',a['suggestedHumanReadableName'])
        if re.match(r'\d\d-',n): shutil.copy(sys.argv[1]+'/'+a['exportedFileName'],sys.argv[2]+'/'+n); print(n)
P
# The sideways capture is stored upright with a "turn me" tag, which a browser
# obeys and the frames must not see: keep the pixels, drop every tag.
python3 - "$SA/raw/iphone/07-second-screen.png" <<'P'
import struct,sys
b=open(sys.argv[1],'rb').read(); o=b[:8]; i=8
while i<len(b):
    n=struct.unpack('>I',b[i:i+4])[0]+12
    if b[i+4:i+8] in (b'IHDR',b'PLTE',b'IDAT',b'IEND',b'sRGB',b'iCCP'): o+=b[i:i+n]
    i+=n
w,h=struct.unpack('>II',o[16:24]); assert h>w,(w,h); open(sys.argv[1],'wb').write(o)
P
