#!/bin/bash
# Captures the Android app for the store pictures into raw/android/, on an
# emulator only (it writes the app's saved computers).
#   store-assets/capture-android.sh emulator-5590 [03-keys 07-second-screen …]
S="$1"; ONLY="${*:2}"; [[ "$S" == emulator-* ]] || { echo "an emulator, never a phone"; exit 1; }
SA="$(cd "$(dirname "$0")" && pwd)"; A="$HOME/Library/Android/sdk/platform-tools/adb -s $S"; P=uk.co.unisim.screens
sh_(){ $A shell "$@"; }
prefs(){ printf "<?xml version='1.0' encoding='utf-8' standalone='yes' ?><map>$2</map>" | $A shell "run-as $P sh -c 'mkdir -p shared_prefs; cat > shared_prefs/$1.xml'"; }
hosts(){ sh_ am force-stop $P; prefs "$PREFS" "<string name=\"$KEY\">$(printf '%s' "$1" | sed 's/"/\&quot;/g')</string>"; sh_ am start -W -n $P/com.universalsim.extender.MainActivity >/dev/null; sleep 3; }
ui(){ sh_ uiautomator dump /sdcard/u.xml >/dev/null 2>&1; sh_ cat /sdcard/u.xml; }
tap(){ read -r x y < <(ui | python3 -c "import re,sys
m=re.search(r'(?:text|content-desc)=\"'+re.escape(sys.argv[1])+r'\"[^>]*bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]',sys.stdin.read()); a=list(map(int,m.groups())); print((a[0]+a[2])//2,(a[1]+a[3])//2)" "$1"); sh_ input tap $x $y; }
shot(){ $A exec-out screencap -p > "$SA/raw/android/$1.png"; echo "$1"; }
pinch(){ [ -f "$PD/classes.dex" ] || (cd "$PD" && javac -source 11 -target 11 -cp "$(ls -d ~/Library/Android/sdk/platforms/android-3* | tail -1)/android.jar" -d "$PD" "$SA/pinch/Pinch.java" 2>/dev/null; "$(ls -d ~/Library/Android/sdk/build-tools/* | tail -1)/d8" --output "$PD" "$PD/Pinch.class"); $A push -q "$PD/classes.dex" /data/local/tmp/pinch.dex; sh_ CLASSPATH=/data/local/tmp/pinch.dex app_process / Pinch 1000 200 400; sleep 2; }
joined(){ for i in $(seq 15); do sleep 2; ui | grep -q Disconnect && { sleep 4; return; }; done; echo "NOT CONNECTED"; exit 1; }   # a picture of anything else is worthless
want(){ [ -z "$ONLY" ] || [[ " $ONLY " == *" $1 "* ]]; }
one(){ echo "[{\"addr\":\"$1\",\"hostname\":\"Living room Mac\",\"os\":\"macos\",\"mode\":\"$2\",\"pin\":0,\"hidden\":false,\"lastConnected\":1,\"customName\":\"\"}]"; }
PD="${TMPDIR:-/tmp}/screens-pinch"; mkdir -p "$PD"; F=../apps/android/app/src/main/java/com/universalsim/extender/ConnectionStore.kt; cd "$SA"
PREFS=$(sed -n 's/.*val PREFS = "\(.*\)".*/\1/p' $F); KEY=$(sed -n 's/.*val KEY[A-Z_]* = "\(.*\)".*/\1/p' $F | head -1); echo "$PREFS / $KEY"
$A install -r ../apps/android/app/build/outputs/apk/debug/app-debug.apk | tail -1
$A reverse tcp:9200 tcp:9210; $A reverse tcp:9201 tcp:9211
sh_ svc wifi disable; sh_ svc data disable   # or Nearby lists the real computers on this network
sh_ settings put global hide_error_dialogs 1   # a busy Mac makes the emulator's own "isn't responding" box cover the app
prefs welcome '<boolean name="seen" value="true" />'
sh_ settings put global sysui_demo_allowed 1; D="am broadcast -a com.android.systemui.demo -e command"
sh_ "$D enter; $D clock -e hhmm 0941; $D battery -e level 100 -e plugged false; $D network -e wifi show -e level 4 -e fully true -e mobile hide; $D notifications -e visible false" >/dev/null
H=capture-host/target/release/capture-host; $H scenes film 9210 & P1=$!; $H scenes doc 9211 & P2=$!; trap 'kill $P1 $P2' EXIT
if want 01-remote; then hosts "$(one 127.0.0.1:9200 FULL_CONTROL)"; tap "Living room Mac"; joined; pinch; shot 01-remote; fi
if want 02-clicker; then hosts "$(one 127.0.0.1:9200 CLICKER)"; tap "Living room Mac"; joined; shot 02-clicker; fi
if want 03-keys; then hosts "$(one 127.0.0.1:9201 FULL_CONTROL)"; tap "Living room Mac"; joined; tap "⌨"; sleep 15; shot 03-keys; fi
if want 04-trackpad; then hosts "$(one 127.0.0.1:9200 TRACKPAD)"; tap "Living room Mac"; joined; shot 04-trackpad; fi
if want 05-connect; then hosts '[{"addr":"192.168.1.24:9000","hostname":"Living room Mac","os":"macos","mode":"FULL_CONTROL","lastConnected":3},{"addr":"192.168.1.31:9000","hostname":"Meeting room PC","os":"windows","mode":"CLICKER","lastConnected":2},{"addr":"192.168.1.40:9000","hostname":"Workshop","os":"linux","mode":"TRACKPAD","lastConnected":1}]'; shot 05-connect; fi
if want 06-modes; then hosts "$(one 192.168.1.24:9000 '')"; tap "Living room Mac"; sleep 2; tap "More options"; sleep 2; shot 06-modes; fi
if want 07-second-screen; then hosts "$(one 127.0.0.1:9200 SECOND_SCREEN)"; tap "Living room Mac"; joined; sh_ wm user-rotation lock 1; sleep 5; shot 07-second-screen; sh_ wm user-rotation lock 0; fi
if want 07-second-screen; then turn(){ ffmpeg -v error -y -i "$1" -vf transpose=1 "$1.t.png" && mv "$1.t.png" "$1"; }; turn "$SA/raw/android/07-second-screen.png"; fi   # upright, as the frames want it
