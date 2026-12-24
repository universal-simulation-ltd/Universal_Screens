#!/bin/bash
# Captures the Android app for the store pictures into raw/android/, on an
# emulator only (it writes the app's saved computers).
#   store-assets/capture-android.sh emulator-5590
S="$1"; [[ "$S" == emulator-* ]] || { echo "an emulator, never a phone"; exit 1; }
SA="$(cd "$(dirname "$0")" && pwd)"; A="$HOME/Library/Android/sdk/platform-tools/adb -s $S"; P=uk.co.unisim.screens
sh_(){ $A shell "$@"; }
prefs(){ printf "<?xml version='1.0' encoding='utf-8' standalone='yes' ?><map>$2</map>" | $A shell "run-as $P sh -c 'mkdir -p shared_prefs; cat > shared_prefs/$1.xml'"; }
hosts(){ sh_ am force-stop $P; prefs "$PREFS" "<string name=\"$KEY\">$(printf '%s' "$1" | sed 's/"/\&quot;/g')</string>"; sh_ am start -W -n $P/com.universalsim.extender.MainActivity >/dev/null; sleep 3; }
ui(){ sh_ uiautomator dump /sdcard/u.xml >/dev/null 2>&1; sh_ cat /sdcard/u.xml; }
tap(){ read -r x y < <(ui | python3 -c "import re,sys
m=re.search(r'(?:text|content-desc)=\"'+re.escape(sys.argv[1])+r'\"[^>]*bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]',sys.stdin.read()); a=list(map(int,m.groups())); print((a[0]+a[2])//2,(a[1]+a[3])//2)" "$1"); sh_ input tap $x $y; }
shot(){ $A exec-out screencap -p > "$SA/raw/android/$1.png"; echo "$1"; }
one(){ echo "[{\"addr\":\"$1\",\"hostname\":\"Living room Mac\",\"os\":\"macos\",\"mode\":\"$2\",\"pin\":0,\"hidden\":false,\"lastConnected\":1,\"customName\":\"\"}]"; }
F=../apps/android/app/src/main/java/com/universalsim/extender/ConnectionStore.kt; cd "$SA"
PREFS=$(sed -n 's/.*val PREFS = "\(.*\)".*/\1/p' $F); KEY=$(sed -n 's/.*val KEY[A-Z_]* = "\(.*\)".*/\1/p' $F | head -1); echo "$PREFS / $KEY"
$A install -r ../apps/android/app/build/outputs/apk/debug/app-debug.apk | tail -1
$A reverse tcp:9200 tcp:9210; $A reverse tcp:9201 tcp:9211
sh_ svc wifi disable; sh_ svc data disable   # or Nearby lists the real computers on this network
prefs welcome '<boolean name="seen" value="true" />'
sh_ settings put global sysui_demo_allowed 1; D="am broadcast -a com.android.systemui.demo -e command"
sh_ "$D enter; $D clock -e hhmm 0941; $D battery -e level 100 -e plugged false; $D network -e wifi show -e level 4 -e mobile hide; $D notifications -e visible false" >/dev/null
H=capture-host/target/release/capture-host; $H scenes film 9210 & P1=$!; $H scenes doc 9211 & P2=$!; trap 'kill $P1 $P2' EXIT
hosts "$(one 127.0.0.1:9200 FULL_CONTROL)"; tap "Living room Mac"; sleep 6; shot 01-remote
hosts "$(one 127.0.0.1:9200 CLICKER)"; tap "Living room Mac"; sleep 6; shot 02-clicker
hosts "$(one 127.0.0.1:9201 FULL_CONTROL)"; tap "Living room Mac"; sleep 6; tap "⌨"; sleep 4; shot 03-keys
hosts "$(one 127.0.0.1:9200 TRACKPAD)"; tap "Living room Mac"; sleep 6; shot 04-trackpad
hosts '[{"addr":"192.168.1.24:9000","hostname":"Living room Mac","os":"macos","mode":"FULL_CONTROL","lastConnected":3},{"addr":"192.168.1.31:9000","hostname":"Meeting room PC","os":"windows","mode":"CLICKER","lastConnected":2},{"addr":"192.168.1.40:9000","hostname":"Workshop","os":"linux","mode":"TRACKPAD","lastConnected":1}]'; shot 05-connect
hosts "$(one 192.168.1.24:9000 '')"; tap "Living room Mac"; sleep 2; shot 06-modes
