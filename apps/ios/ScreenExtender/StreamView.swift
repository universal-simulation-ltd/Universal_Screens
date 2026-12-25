import AVFoundation
import SwiftUI
import UIKit

/// Streams the host's screen (Mirror / Remote control / Second screen), at parity
/// with the Android `StreamScreen`:
///
///  • the picture is **letterboxed** to the host's aspect ratio (learned from the
///    Start event) instead of stretched;
///  • **Mirror** supports pinch-to-zoom (1–5×) + drag-to-pan, and a tap toggles the
///    top bar so the picture can fill the screen;
///  • **Remote control** lays a trackpad over the picture (`RemoteSurfaceView`):
///    one finger moves the pointer, a quick tap clicks, two fingers zoom and pan
///    the picture on the phone (or scroll the host at 1×) without ever clicking,
///    and Left / Right buttons sit along the bottom — double-tap Left to hold it
///    down for selecting text. A dim press-and-hold handle toggles the top bar;
///  • a `ConnectedHeader` (mode chip → re-pick, + Disconnect) overlays the top when
///    shown, floating over the video on a translucent gradient (matching Android).
struct StreamView: View {
    let session: ExtenderSession
    let addr: String
    let mode: Mode
    let forwardInput: Bool
    let onDisconnect: () -> Void
    var onSwitchMode: (() -> Void)? = nil

    /// Whether the top bar is shown (a tap in Mirror / a hold on the handle in Control).
    @State private var chrome = true
    /// The host's screen aspect ratio (w/h), learned from Start, so we letterbox.
    @State private var videoAspect: CGFloat?
    /// The stream's size in pixels, also from Start: Remote control turns a
    /// finger's travel across the picture into that many host pixels.
    @State private var videoSize: CGSize = .zero
    /// Committed zoom + pan. Mirror layers its live gesture deltas on top; in
    /// Remote control `RemoteSurfaceView` writes them directly.
    @State private var scale: CGFloat = 1
    @State private var offset: CGSize = .zero
    @GestureState private var pinch: CGFloat = 1
    @GestureState private var pan: CGSize = .zero
    /// Remote control: the left button is being held (double-tap Left), so a
    /// one-finger move drags — for selecting text or moving a window.
    @State private var leftHeld = false
    /// A single tap on Left waits briefly for a second tap before it clicks.
    @State private var pendingLeft: DispatchWorkItem?
    /// The gesture hint above the buttons, shown for the first few seconds.
    @State private var showHint = true
    /// Remote control: the phone's keyboard is up, typing on the computer.
    @State private var typing = false
    /// Cmd, Shift and the rest, tapped and waiting for their key.
    @State private var modifiers = RemoteModifiers()
    /// Several lines copied on this phone, waiting for how to type them.
    @State private var pasting: PastedText?
    /// The computer's system, for the key row's names: what it was last time,
    /// then what it says on connecting.
    @State private var hostOs = ""
    /// Where typing lands on the computer (0...1 of the picture), from the
    /// host; nil when it doesn't say (an older host, or nothing focused).
    @State private var focusRect: CGRect?
    /// Remote control's picture area, kept to zoom to `focusRect` in it.
    @State private var pictureArea: CGSize = .zero
    /// Remote control: the host places its pointer on an absolute move (v13),
    /// so a quick tap clicks where the finger is, not where the pointer was.
    @State private var pointerFollows = false
    /// The zoom and pan last chosen by hand, and the picture area they were
    /// chosen in. The keyboard only borrows the space: the picture is placed
    /// from this as the area shrinks, and goes back to it as the area grows.
    @State private var chosen = RemotePlacement()
    /// The keyboard came up on an unzoomed picture: zoom to the field, once.
    @State private var zoomToField = false

    /// Remote control keeps this much above the bottom safe area for its
    /// buttons: 56 pt high, 8 pt above and below (see `buttonBar`).
    /// While typing the key row's own 44 pt go on top, and the picture meets
    /// them with no gap (James, 2026-12-23).
    private var barSpace: CGFloat { typing ? 116 : 72 }

    /// How long a tap on Left waits for a second tap, which would hold it instead.
    private let doubleTapWindow: TimeInterval = 0.3

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .top) {
                Color.black.ignoresSafeArea()
                if forwardInput {
                    // Remote control lays the picture out ABOVE the bottom
                    // buttons (and the keyboard when it is up), so no part of
                    // the computer's screen sits under them, zoomed or not
                    // (James, 2026-12-19: "Always show the screen above the
                    // bottom bar so you can still interact with it, even when
                    // zoomed in"). Clipped, so a zoomed picture never draws
                    // under the bar either.
                    let area = CGSize(width: geo.size.width,
                                      height: max(1, geo.size.height + geo.safeAreaInsets.top - barSpace))
                    VStack(spacing: 0) {
                        ZStack {
                            picture(in: area)
                            RemoteSurface(session: session, videoSize: videoSize, videoAspect: videoAspect,
                                          scale: scale, offset: offset, leftHeld: leftHeld,
                                          pointerFollows: pointerFollows, typing: typing) { s, o in
                                choose(scale: s, offset: o)
                            }
                        }
                        .frame(width: area.width, height: area.height)
                        .clipped()
                        Spacer(minLength: 0)
                    }
                    .ignoresSafeArea(.container, edges: .top)
                    // The area shrinks as the keyboard comes up and grows as it
                    // goes: the picture's bottom edge rides on the bar.
                    .onChange(of: area, initial: true) { _, now in
                        pictureArea = now
                        if chosen.area == .zero { chosen.area = now }
                        placePicture()
                    }
                    RemoteKeyboard(session: session, modifiers: modifiers, active: $typing)
                        .frame(width: 1, height: 1)
                        .opacity(0.01)
                        .accessibilityHidden(true)
                        .allowsHitTesting(false)
                    controlHandle
                    buttonBar
                } else {
                    picture(in: geo.size).ignoresSafeArea()
                }
                if chrome { header }
            }
        }
        // Dark clock on a black ground could not be read: the picture has the screen.
        .statusBarHidden()
        .onAppear {
            if hostOs.isEmpty { hostOs = ConnectionStore.load().first { $0.addr == addr }?.os ?? "" }
        }
        .onChange(of: typing) { _, on in
            modifiers.clear()
            zoomToField = on && scale <= 1.01
            placePicture()
        }
        .onChange(of: focusRect) { _, _ in
            // Typing moves the caret a little each key: only move the picture
            // when it has gone out of sight (a new field, a new line).
            if typing { showField() }
        }
        // Asked before several lines, because Enter sends a message in a chat
        // and runs a command in a terminal.
        .alert(pasting.map { $0.tooLong ? "Too long to paste" : "Paste \($0.lines.count) lines" } ?? "",
               isPresented: Binding(get: { pasting != nil }, set: { if !$0 { pasting = nil } }),
               presenting: pasting) { text in
            if text.tooLong {
                Button("OK", role: .cancel) {}
            } else {
                Button("Press Enter") { type(text, enter: true) }
                Button("All on one line") { type(text, enter: false) }
                Button("Cancel", role: .cancel) {}
            }
        } message: { text in
            Text(text.tooLong
                 ? "Up to 10,000 characters can be typed on the computer at a time."
                 : "Press Enter on the computer after each line? In a chat that sends each one.")
        }
        .onDisappear {
            // Safety net: never leave the left button stuck down on the host.
            pendingLeft?.cancel()
            if leftHeld { session.sendMouseButton(button: 0, pressed: false) }
        }
    }

    // MARK: - Paste

    private func paste(_ copied: String) {
        modifiers.clear()
        guard let text = PastedText(copied) else { return }
        if text.tooLong || text.lines.count > 1 { pasting = text } else { type(text, enter: true) }
    }

    private func type(_ text: PastedText, enter: Bool) {
        for piece in text.pieces(enter: enter) {
            if let piece { session.sendText(piece) } else { session.tapKey(HidKeys.enter) }
        }
    }

    // MARK: - Video

    @ViewBuilder private func picture(in size: CGSize) -> some View {
        let effScale = forwardInput ? scale : clampScale(scale * pinch)
        let effOffset = forwardInput ? offset
            : clampOffset(CGSize(width: offset.width + pan.width, height: offset.height + pan.height),
                          scale: effScale, container: size)

        let layer = VideoLayerView(session: session, onStart: { w, h in
                videoSize = CGSize(width: w, height: h)
                videoAspect = CGFloat(w) / CGFloat(h)
            }, onFocus: { focusRect = $0 }, onOpenKeyboard: {
                // A tap clicked into a text field on the computer: bring the
                // keyboard up, as tapping a field on the phone itself does
                // (James, 2026-12-20). The zoom to the field follows from it.
                if forwardInput, !typing { typing = true }
            }, onPointerFollowsTaps: { pointerFollows = true }, onHostInfo: { os, name in
                hostOs = os
                ConnectionStore.setIdentity(addr: addr, os: os, hostname: name)
            })
            .aspectRatio(videoAspect, contentMode: .fit)
            .scaleEffect(effScale)
            .offset(effOffset)
            .frame(maxWidth: .infinity, maxHeight: .infinity)

        if forwardInput {
            // Control: RemoteSurfaceView, laid over the top, takes every touch.
            layer.allowsHitTesting(false)
        } else {
            // Mirror: pinch-zoom + drag-pan; a clean tap toggles the top bar.
            layer
                .contentShape(Rectangle())
                .gesture(zoomPanGesture(container: size))
                .onTapGesture { withAnimation(.easeInOut(duration: 0.2)) { chrome.toggle() } }
        }
    }

    private func zoomPanGesture(container: CGSize) -> some Gesture {
        let magnify = MagnificationGesture()
            .updating($pinch) { value, state, _ in state = value }
            .onEnded { value in
                scale = clampScale(scale * value)
                if scale <= 1 { offset = .zero }
            }
        let drag = DragGesture()
            .updating($pan) { value, state, _ in state = value.translation }
            .onEnded { value in
                offset = clampOffset(
                    CGSize(width: offset.width + value.translation.width,
                           height: offset.height + value.translation.height),
                    scale: scale, container: container)
            }
        return magnify.simultaneously(with: drag)
    }

    private func clampScale(_ s: CGFloat) -> CGFloat { min(max(s, 1), 5) }

    /// A zoom or pan made by hand in Remote control: the one to come back to.
    private func choose(scale s: CGFloat, offset o: CGSize) {
        scale = s
        offset = o
        chosen = RemotePlacement(area: pictureArea, scale: s, offset: o)
        zoomToField = false
    }

    /// Lay the picture out for the area there is now: the chosen zoom, with
    /// whatever was at the bottom edge still there, so it slides up and down
    /// with the bar and nothing else moves (James, 2026-12-23: opening the
    /// keyboard "makes the screen jump far too much, it should meet the top of
    /// the keys bar").
    private func placePicture() {
        guard forwardInput, let aspect = videoAspect, pictureArea.width > 1, pictureArea.height > 1 else { return }
        let o = chosen.offset(in: pictureArea, aspect: aspect, typing: typing)
        withAnimation(.easeInOut(duration: 0.25)) { scale = chosen.scale; offset = o }
        if typing { showField() }
    }

    /// While typing, keep the field in sight (James, 2026-12-20: "focus on the
    /// input field it will type into so that it doesn't go behind the osk"):
    /// moves only when it is out of sight, and only as far as it takes. The
    /// zoom is left alone, except that an unzoomed picture is brought up to a
    /// readable size once, when the keyboard opens.
    private func showField() {
        guard forwardInput, let f = focusRect, let aspect = videoAspect,
              pictureArea.width > 1, pictureArea.height > 1 else { return }
        let area = pictureArea
        let fitted = RemotePlacement.fitted(aspect: aspect, in: area)
        // The field's middle, from the picture's middle, before any zoom.
        let mid = CGSize(width: (f.midX - 0.5) * fitted.width, height: (f.midY - 0.5) * fitted.height)
        var at = CGPoint(x: area.width / 2 + mid.width * scale + offset.width,
                         y: area.height / 2 + mid.height * scale + offset.height)
        var s = scale
        if zoomToField, scale <= 1.01 {
            // A line of text about 22 pt tall on the phone, the field's width
            // still fitting across, between 1.5× and 4×.
            s = 22 / max(f.height * fitted.height, 1)
            if f.width * fitted.width > 0 { s = min(s, area.width * 0.9 / (f.width * fitted.width)) }
            s = min(max(s, 1.5), 4)
        }
        // All of the field, if it fits, clear of the edges and the top bar. When
        // it isn't, it comes in a little further than that, so the next few
        // letters or the next line don't move it again.
        func into(_ v: CGFloat, length: CGFloat, from: CGFloat, to: CGFloat, more: CGFloat) -> CGFloat {
            let half = min(length * s, to - from) / 2
            let lo = from + half, hi = max(from + half, to - half)
            if s == scale, v >= lo - 0.5, v <= hi + 0.5 { return v }
            let inset = min(more, (hi - lo) / 3)
            return min(max(v, lo + inset), hi - inset)
        }
        let was = at
        let top = RemotePlacement.topBar
        at.x = into(at.x, length: f.width * fitted.width, from: 24, to: max(24, area.width - 24), more: 48)
        at.y = into(at.y, length: f.height * fitted.height, from: top, to: max(top, area.height - 24), more: 24)
        if s == scale, at == was { return }
        let o = RemotePlacement.clamp(CGSize(width: at.x - area.width / 2 - mid.width * s,
                                             height: at.y - area.height / 2 - mid.height * s),
                                      scale: s, fitted: fitted, area: area, typing: true)
        guard s != scale || o != offset else { return }
        withAnimation(.easeInOut(duration: 0.25)) { scale = s; offset = o }
    }

    /// Keep the panned picture within the zoomed bounds (mirrors the Android clamp:
    /// `size * (scale - 1) / 2`). No pan when not zoomed.
    private func clampOffset(_ o: CGSize, scale: CGFloat, container: CGSize) -> CGSize {
        guard scale > 1 else { return .zero }
        let maxX = container.width * (scale - 1) / 2
        let maxY = container.height * (scale - 1) / 2
        return CGSize(width: min(max(o.width, -maxX), maxX),
                      height: min(max(o.height, -maxY), maxY))
    }

    // MARK: - Overlays

    private var header: some View {
        ConnectedHeader(mode: mode, onSwitchMode: onSwitchMode, onDisconnect: onDisconnect, overPicture: true)
            .background(
                LinearGradient(colors: [.black.opacity(0.55), .clear],
                               startPoint: .top, endPoint: .bottom)
            )
            .transition(.opacity)
    }

    /// Remote control turns touches into pointer input, so the bar can't be toggled
    /// by tapping the picture. This dim, always-present handle does it: press and
    /// hold to show/hide the bar. Only the handle itself captures touches — the rest
    /// of the screen still drives the host. In the middle, between the bar's two
    /// buttons: at the right-hand end it covered Disconnect.
    private var controlHandle: some View {
        VStack {
            HStack {
                Spacer()
                Image(SuiteTheme.shared.logoName)
                    .resizable().scaledToFit()
                    .frame(width: 34, height: 34)
                    .opacity(0.5)
                    .padding(10)
                    .contentShape(Rectangle())
                    .onLongPressGesture(minimumDuration: 0.4) {
                        withAnimation(.easeInOut(duration: 0.2)) { chrome.toggle() }
                    }
                    .accessibilityLabel("Press and hold to show or hide the controls")
                Spacer()
            }
            Spacer()
        }
    }

    /// Left / Right mouse buttons, plus a zoom chip while zoomed. Empty space in
    /// this stack isn't hit-testable, so touches there still reach the surface.
    private var buttonBar: some View {
        VStack(spacing: 8) {
            Spacer()
            if scale > 1.01 { zoomChip }
            if showHint && !leftHeld && !typing {
                Text(pointerFollows
                     ? "Tap to click there · drag to move the pointer · two fingers to zoom or scroll"
                     : "Drag to move · tap to click · two fingers to zoom or scroll")
                    .font(.caption2)
                    .foregroundStyle(.white.opacity(0.8))
                    .padding(.horizontal, 10).padding(.vertical, 4)
                    .background(Color.black.opacity(0.45), in: Capsule())
                    .allowsHitTesting(false)
                    .transition(.opacity)
            }
            if typing { RemoteKeyRow(session: session, modifiers: modifiers, os: hostOs, onPaste: paste).transition(.opacity) }
            HStack(spacing: 8) {
                findPointerButton
                mouseButton(leftHeld ? "Left held" : "Left",
                            hint: leftHeld ? "Tap to let go" : "Double-tap to hold",
                            active: leftHeld, action: leftTap)
                mouseButton("Right", hint: nil, active: false) { click(1) }
                keyboardButton
            }
        }
        .padding(.horizontal, 8)
        .padding(.bottom, 8)
        .onAppear {
            DispatchQueue.main.asyncAfter(deadline: .now() + 6) {
                withAnimation(.easeInOut(duration: 0.4)) { showHint = false }
            }
        }
    }

    /// How far the picture is zoomed, at the far left out of the picture's way;
    /// a tap goes back to 1× (James, 2026-12-23).
    private var zoomChip: some View {
        Button {
            withAnimation(.easeInOut(duration: 0.2)) {
                choose(scale: 1, offset: RemotePlacement.clamp(
                    .zero, scale: 1, fitted: RemotePlacement.fitted(aspect: videoAspect, in: pictureArea),
                    area: pictureArea, typing: typing))
            }
        } label: {
            Text(zoomLabel)
                .font(.footnote.weight(.semibold).monospacedDigit())
                .foregroundStyle(.white)
                .padding(.horizontal, 12).padding(.vertical, 6)
                .background(Color.black.opacity(0.6), in: Capsule())
                .frame(minWidth: 44, minHeight: 44, alignment: .bottomLeading)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(zoomLabel), reset zoom")
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// "5×", "3.1×".
    private var zoomLabel: String {
        let tenths = (scale * 10).rounded() / 10
        return tenths == tenths.rounded() ? String(format: "%.0f×", tenths) : String(format: "%.1f×", tenths)
    }

    /// Finds the pointer (James, 2026-12-19: "a button left of left click to
    /// locate where the pointer is"). The phone only ever moves the pointer by
    /// relative steps, so it can't know where it is; instead the pointer is
    /// shaken quickly side to side and left exactly where it was. The movement
    /// catches the eye on the picture, and a Mac (whose "Shake mouse pointer
    /// to locate" is on by default) briefly shows it large.
    private var findPointerButton: some View {
        Button {
            UIImpactFeedbackGenerator(style: .light).impactOccurred()
            shakePointer()
        } label: {
            Image(systemName: "scope")
                .font(.title3.weight(.semibold))
                .foregroundStyle(.white)
                .frame(width: 64, height: 56)
                .background(Color.black.opacity(0.6), in: RoundedRectangle(cornerRadius: 12))
                .contentShape(RoundedRectangle(cornerRadius: 12))
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Find the pointer")
    }

    /// Ten quick strokes, right and left by turn, 30 ms apart, ending where it began.
    private func shakePointer() {
        let strokes: [Float] = [90, -180, 180, -180, 180, -180, 180, -180, 180, -90]
        for (i, dx) in strokes.enumerated() {
            DispatchQueue.main.asyncAfter(deadline: .now() + Double(i) * 0.03) {
                session.sendMouseMoveRelative(dx: dx, dy: 0)
            }
        }
    }

    /// Opens (or puts away) the phone's keyboard; what's typed goes to the
    /// computer's focused field. Narrower than Left / Right.
    private var keyboardButton: some View {
        Button {
            UIImpactFeedbackGenerator(style: .light).impactOccurred()
            typing.toggle()
        } label: {
            Image(systemName: typing ? "keyboard.chevron.compact.down" : "keyboard")
                .font(.title3.weight(.semibold))
                .foregroundStyle(.white)
                .frame(width: 64, height: 56)
                .background(typing ? Color.brandFill : Color.black.opacity(0.6),
                            in: RoundedRectangle(cornerRadius: 12))
                .contentShape(RoundedRectangle(cornerRadius: 12))
        }
        .buttonStyle(.plain)
        .accessibilityLabel(typing ? "Hide the keyboard" : "Type on the computer")
    }

    private func mouseButton(_ title: String, hint: String?, active: Bool,
                             action: @escaping () -> Void) -> some View {
        Button(action: action) {
            VStack(spacing: 2) {
                Text(title).font(.body.weight(.semibold))
                if let hint { Text(hint).font(.caption2).opacity(0.8) }
            }
            .foregroundStyle(.white)
            .frame(maxWidth: .infinity, minHeight: 56)
            .background(active ? Color.brandFill : Color.black.opacity(0.6),
                        in: RoundedRectangle(cornerRadius: 12))
            .contentShape(RoundedRectangle(cornerRadius: 12))
        }
        .buttonStyle(.plain)
    }

    // MARK: - Mouse buttons

    private func click(_ button: Int32) {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        session.sendMouseButton(button: button, pressed: true)
        session.sendMouseButton(button: button, pressed: false)
    }

    private func setLeftHeld(_ on: Bool) {
        guard on != leftHeld else { return }
        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        session.sendMouseButton(button: 0, pressed: on)
        leftHeld = on
    }

    /// One tap clicks — held back a moment in case a second tap follows, because
    /// click-then-press would reach the host as a double-click (which maximises a
    /// window you meant to drag). A second tap in time holds the button instead,
    /// and a tap while it's held lets go.
    private func leftTap() {
        if leftHeld {
            setLeftHeld(false)
        } else if let pending = pendingLeft {
            pending.cancel()
            pendingLeft = nil
            setLeftHeld(true)
        } else {
            let work = DispatchWorkItem {
                pendingLeft = nil
                click(0)
            }
            pendingLeft = work
            DispatchQueue.main.asyncAfter(deadline: .now() + doubleTapWindow, execute: work)
        }
    }
}

/// Where Remote control's picture sits: aspect-fit into `area`, scaled about the
/// area's centre, then moved by `offset`.
struct RemotePlacement {
    var area: CGSize = .zero
    var scale: CGFloat = 1
    var offset: CGSize = .zero

    /// The picture's size at 1×.
    static func fitted(aspect: CGFloat?, in area: CGSize) -> CGSize {
        guard let aspect, aspect > 0, area.height > 0 else { return area }
        return area.width / area.height > aspect
            ? CGSize(width: area.height * aspect, height: area.height)
            : CGSize(width: area.width, height: area.width / aspect)
    }

    /// The status bar and the bar under it: a zoomed picture may come down clear
    /// of them, so what is at the top of the computer's screen can be seen.
    static let topBar: CGFloat = 116

    /// Never pan past the picture's own edge, but for `topBar`. Along an axis it doesn't fill it
    /// is centred, except that while typing it stands on the keys.
    static func clamp(_ o: CGSize, scale: CGFloat, fitted: CGSize, area: CGSize, typing: Bool) -> CGSize {
        let overX = (fitted.width * scale - area.width) / 2
        let overY = (fitted.height * scale - area.height) / 2
        return CGSize(width: overX > 0 ? min(max(o.width, -overX), overX) : 0,
                      height: overY > 0 ? min(max(o.height, -overY), overY + topBar) : (typing ? -overY : 0))
    }

    /// The offset in another area that keeps the same part of the picture at
    /// the bottom edge.
    func offset(in now: CGSize, aspect: CGFloat, typing: Bool) -> CGSize {
        let was = Self.fitted(aspect: aspect, in: area)
        let fit = Self.fitted(aspect: aspect, in: now)
        guard was.width > 0, was.height > 0 else { return .zero }
        let k = fit.height / was.height
        let o = CGSize(width: offset.width * k,
                       height: now.height / 2 - (area.height / 2 - offset.height) * k)
        return Self.clamp(o, scale: scale, fitted: fit, area: now, typing: typing)
    }
}

/// Bridges the `AVSampleBufferDisplayLayer`-backed UIView into SwiftUI, starts the
/// event pump feeding the decoder, and reports the host's stream size on Start.
private struct VideoLayerView: UIViewRepresentable {
    let session: ExtenderSession
    /// Called on the main queue with the stream's width/height once it starts.
    let onStart: (Int, Int) -> Void
    /// Called on the main queue when where typing lands moves (or goes).
    var onFocus: (CGRect?) -> Void = { _ in }
    /// Called on the main queue when a click put the cursor in a text field.
    var onOpenKeyboard: () -> Void = {}
    /// Called on the main queue when the host says a tap may place its pointer.
    var onPointerFollowsTaps: () -> Void = {}
    /// Called on the main queue with the computer's system and name.
    var onHostInfo: (String, String) -> Void = { _, _ in }

    func makeUIView(context: Context) -> SampleBufferView {
        let view = SampleBufferView()
        // The picture never takes touches: Mirror's gestures are SwiftUI's, laid
        // over it, and Remote control has its own surface on top.
        view.isUserInteractionEnabled = false

        var sink = ExtenderSession.Sink()
        sink.onStart = { [weak view] w, h, codec, csd in
            // Layer work must be on the main thread.
            DispatchQueue.main.async {
                if w > 0, h > 0 { onStart(Int(w), Int(h)) }
                view?.makeDecoder(codec: codec, csd: csd)
            }
        }
        sink.onFocus = onFocus
        sink.onOpenKeyboard = onOpenKeyboard
        sink.onPointerFollowsTaps = onPointerFollowsTaps
        sink.onHostInfo = onHostInfo
        sink.onFrame = { [weak view] data, keyframe, pts in
            view?.decoder?.decode(annexB: data, keyframe: keyframe, ptsValue: pts)
        }
        session.startPump(sink)
        return view
    }

    func updateUIView(_ uiView: SampleBufferView, context: Context) {}
}

/// A UIView whose backing layer is an `AVSampleBufferDisplayLayer`.
final class SampleBufferView: UIView {
    override class var layerClass: AnyClass { AVSampleBufferDisplayLayer.self }
    private var displayLayer: AVSampleBufferDisplayLayer { layer as! AVSampleBufferDisplayLayer }

    var decoder: VideoDecoder?

    func makeDecoder(codec: Int, csd: Data) {
        displayLayer.videoGravity = .resizeAspect
        let decoder = VideoDecoder(layer: displayLayer, codec: codec)
        decoder.setParameterSets(csd)
        self.decoder = decoder
    }
}

// MARK: - Remote control surface

private struct RemoteSurface: UIViewRepresentable {
    let session: ExtenderSession
    let videoSize: CGSize
    let videoAspect: CGFloat?
    let scale: CGFloat
    let offset: CGSize
    let leftHeld: Bool
    let pointerFollows: Bool
    let typing: Bool
    let onTransform: (CGFloat, CGSize) -> Void

    func makeUIView(context: Context) -> RemoteSurfaceView {
        let view = RemoteSurfaceView()
        view.session = session
        update(view)
        return view
    }

    func updateUIView(_ uiView: RemoteSurfaceView, context: Context) { update(uiView) }

    private func update(_ view: RemoteSurfaceView) {
        view.videoSize = videoSize
        view.videoAspect = videoAspect
        view.leftHeld = leftHeld
        view.pointerFollows = pointerFollows
        view.typing = typing
        view.onTransform = onTransform
        // Mid-gesture the view's own zoom is the truth (SwiftUI's copy lags a
        // frame behind); otherwise take SwiftUI's, e.g. after "Reset zoom".
        if !view.inGesture {
            view.scale = scale
            view.offset = offset
        }
    }
}

/// Remote control over the streamed picture. Nothing a finger does here clicks
/// unless it is meant to:
///
///  • **one finger** moves the pointer — relative, like a trackpad laid over the
///    picture, scaled so the pointer crosses as much of the host's screen as the
///    finger crosses of the picture (so it gets finer as you zoom in);
///  • a **quick tap** left-clicks (skipped while Left is held), a quick
///    **two-finger tap** right-clicks. From a v13 host on (`pointerFollows`)
///    the tap first puts the pointer where the finger landed (James,
///    2026-12-21: he kept tapping a field as if it were the phone's own); a
///    tap on the black bars beside the picture clicks nothing;
///  • **two fingers** pinch to zoom and drag to pan the picture on the phone only
///    — or, at 1×, drag to scroll the host. Nothing is clicked while zooming or
///    panning. Which one a gesture is gets decided early and kept.
///
/// Otherwise it is relative motion, buttons and scroll, which every host
/// injects; an absolute move is sent only to a host that said it places it.
final class RemoteSurfaceView: UIView {
    var session: ExtenderSession?
    var videoSize: CGSize = .zero
    var videoAspect: CGFloat?
    var leftHeld = false
    var pointerFollows = false
    /// The keyboard is up: the picture stands on the keys (`RemotePlacement`).
    var typing = false
    var onTransform: ((CGFloat, CGSize) -> Void)?
    var scale: CGFloat = 1
    var offset: CGSize = .zero
    /// True while any finger is down.
    private(set) var inGesture = false

    private enum TwoFinger { case undecided, view, scroll }

    private let tapSlop: CGFloat = 16
    private let tapMaxDuration: CFTimeInterval = 0.3
    /// Span change (as a fraction) that makes a two-finger gesture a zoom.
    private let zoomThreshold: CGFloat = 0.06
    /// Finger travel that makes a two-finger gesture a pan / scroll.
    private let travelThreshold: CGFloat = 24
    private let scrollDivisor: CGFloat = 40

    private var lastPositions: [UITouch: CGPoint] = [:]
    /// Where the gesture's first finger landed: a tap clicks there.
    private var startPoint: CGPoint = .zero
    private var startTime: CFTimeInterval = 0
    private var moved: CGFloat = 0
    private var maxPointers = 0
    private var twoFinger = TwoFinger.undecided
    private var zoomSoFar: CGFloat = 1
    private var travel: CGFloat = 0
    /// Sub-pixel remainders, so slow or zoomed-in motion isn't rounded away (the
    /// Windows and Linux hosts inject whole pixels).
    private var carryX: CGFloat = 0
    private var carryY: CGFloat = 0

    override init(frame: CGRect) {
        super.init(frame: frame)
        isMultipleTouchEnabled = true
        backgroundColor = .clear
    }

    required init?(coder: NSCoder) { fatalError() }

    private func active(_ event: UIEvent?) -> [UITouch] {
        (event?.allTouches ?? []).filter { $0.phase != .ended && $0.phase != .cancelled }
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        let before = active(event).filter { !touches.contains($0) }.count
        if before == 0 {
            // First finger of a new gesture.
            lastPositions.removeAll()
            startPoint = touches.first?.location(in: self) ?? .zero
            startTime = CACurrentMediaTime()
            moved = 0
            maxPointers = 0
            twoFinger = .undecided
            zoomSoFar = 1
            travel = 0
            inGesture = true
        }
        for touch in touches { lastPositions[touch] = touch.location(in: self) }
        maxPointers = max(maxPointers, active(event).count)
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        let live = active(event).filter { lastPositions[$0] != nil }
        maxPointers = max(maxPointers, live.count)
        defer { for touch in live { lastPositions[touch] = touch.location(in: self) } }

        if maxPointers >= 2 {
            // Once a second finger has landed, the gesture is about the picture
            // (or scrolling) until every finger lifts — never pointer motion.
            guard live.count >= 2 else { return }
            let now = centroidAndSpan(live.map { $0.location(in: self) })
            let before = centroidAndSpan(live.compactMap { lastPositions[$0] })
            let pan = CGSize(width: now.centroid.x - before.centroid.x,
                             height: now.centroid.y - before.centroid.y)
            let zoom = before.span > 0 ? now.span / before.span : 1
            zoomSoFar *= zoom
            travel += hypot(pan.width, pan.height)
            moved += abs(pan.width) + abs(pan.height)
            if twoFinger == .undecided {
                if abs(zoomSoFar - 1) > zoomThreshold {
                    twoFinger = .view
                } else if travel > travelThreshold {
                    twoFinger = scale > 1 ? .view : .scroll
                }
            }
            switch twoFinger {
            case .view:
                zoomPan(zoom: zoom, pan: pan, focus: now.centroid)
            case .scroll:
                // Natural direction, like the Trackpad mode.
                session?.sendScroll(dx: Float(pan.width / scrollDivisor),
                                    dy: Float(-pan.height / scrollDivisor))
            case .undecided:
                break
            }
        } else if let touch = live.first, let last = lastPositions[touch] {
            let pos = touch.location(in: self)
            let dx = pos.x - last.x
            let dy = pos.y - last.y
            moved += abs(dx) + abs(dy)
            movePointer(dx: dx, dy: dy)
        }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches { lastPositions.removeValue(forKey: touch) }
        guard active(event).isEmpty else { return }
        inGesture = false
        // A quick, near-stationary touch that never became a zoom/pan/scroll is a
        // click: two fingers = right. Left is skipped while it's held down.
        let quick = CACurrentMediaTime() - startTime < tapMaxDuration
        if quick, moved < tapSlop, twoFinger == .undecided {
            if maxPointers >= 2 {
                click(1)
            } else if !leftHeld {
                guard pointerFollows else { return click(0) }
                // On the picture: the pointer there, then the click. On the
                // black bars beside it: nothing.
                guard let at = pictureSpot(startPoint) else { return }
                session?.sendMouseMove(x: Float(at.x), y: Float(at.y))
                carryX = 0
                carryY = 0
                click(0)
            }
        }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches { lastPositions.removeValue(forKey: touch) }
        if active(event).isEmpty {
            lastPositions.removeAll()
            inGesture = false
        }
    }

    private func click(_ button: Int32) {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        session?.sendMouseButton(button: button, pressed: true)
        session?.sendMouseButton(button: button, pressed: false)
    }

    /// Where `point` falls on the picture, 0...1 from its top left, at the
    /// current zoom and pan; nil off the picture. The picture is aspect-fit
    /// into this view, scaled about the view's centre and moved by `offset`.
    private func pictureSpot(_ point: CGPoint) -> CGPoint? {
        let fit = fittedSize()
        let w = fit.width * scale
        let h = fit.height * scale
        guard w > 0, h > 0 else { return nil }
        let x = (point.x - (bounds.midX + offset.width - w / 2)) / w
        let y = (point.y - (bounds.midY + offset.height - h / 2)) / h
        guard (0...1).contains(x), (0...1).contains(y) else { return nil }
        return CGPoint(x: x, y: y)
    }

    /// The picture's on-screen size at 1× — aspect-fit into this view, which covers
    /// the same area as the picture's container.
    private func fittedSize() -> CGSize {
        RemotePlacement.fitted(aspect: videoAspect, in: bounds.size)
    }

    private func movePointer(dx: CGFloat, dy: CGFloat) {
        // Host pixels per point of finger travel at the current zoom.
        let shown = fittedSize().width * scale
        let k = videoSize.width > 0 && shown > 0 ? videoSize.width / shown : 1
        carryX += dx * k
        carryY += dy * k
        let ix = carryX.rounded(.towardZero)
        let iy = carryY.rounded(.towardZero)
        guard ix != 0 || iy != 0 else { return }
        carryX -= ix
        carryY -= iy
        session?.sendMouseMoveRelative(dx: Float(ix), dy: Float(iy))
    }

    /// Zoom by `zoom` about `focus` (so the point under the fingers stays put), pan
    /// by `pan`, and keep the picture covering the screen along any axis where it
    /// overflows it.
    private func zoomPan(zoom: CGFloat, pan: CGSize, focus: CGPoint) {
        let s0 = scale
        let s1 = min(max(s0 * zoom, 1), 5)
        let f = CGSize(width: focus.x - bounds.midX, height: focus.y - bounds.midY)
        let ratio = s1 / s0
        var o = CGSize(width: f.width - (f.width - offset.width) * ratio + pan.width,
                       height: f.height - (f.height - offset.height) * ratio + pan.height)
        o = RemotePlacement.clamp(o, scale: s1, fitted: fittedSize(), area: bounds.size, typing: typing)
        scale = s1
        offset = o
        onTransform?(s1, o)
    }

    /// The centroid of `points` and their mean distance from it.
    private func centroidAndSpan(_ points: [CGPoint]) -> (centroid: CGPoint, span: CGFloat) {
        guard !points.isEmpty else { return (.zero, 0) }
        let n = CGFloat(points.count)
        let c = CGPoint(x: points.map(\.x).reduce(0, +) / n, y: points.map(\.y).reduce(0, +) / n)
        let span = points.map { hypot($0.x - c.x, $0.y - c.y) }.reduce(0, +) / n
        return (c, span)
    }
}
