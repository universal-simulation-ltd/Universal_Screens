import AudioToolbox
import SwiftUI

/// How long is left of a talk, in the Clicker. Kept as the time it ends rather
/// than a count, so it is still right after a dropped connection or the app
/// closing. Matches Android's `TalkTimer`.
struct TalkTimer: Codable, Equatable {
    var minutes: Int
    /// When it runs out; nil while it is not running.
    var endsAt: Date?
    /// Seconds left while it is not running. Below zero is time over.
    var left: TimeInterval

    static let longest = 180
    private static let storageKey = "talkTimer"

    init(minutes: Int = 20) {
        self.minutes = minutes
        left = TimeInterval(minutes * 60)
    }

    var running: Bool { endsAt != nil }
    /// Never started, or put back to its full length.
    var fresh: Bool { !running && left == TimeInterval(minutes * 60) }

    func left(at now: Date) -> TimeInterval { endsAt?.timeIntervalSince(now) ?? left }

    mutating func toggle(at now: Date) {
        if running {
            left = left(at: now)
            endsAt = nil
        } else {
            endsAt = now.addingTimeInterval(left)
        }
    }

    /// How many times to buzz, going from `before` left to `after` left: once at
    /// five minutes, twice at one, three times at the end. A mark the talk
    /// started at or below is not one it reached.
    static func buzzes(before: TimeInterval, after: TimeInterval) -> Int {
        if before > 0, after <= 0 { return 3 }
        if before > 60, after <= 60 { return 2 }
        if before > 300, after <= 300 { return 1 }
        return 0
    }

    /// "19:59", "1:05:00", and "+0:12" once it is over.
    static func text(_ left: TimeInterval) -> String {
        // Rounded up, so a full 20 minutes reads 20:00 and 0:00 means none left.
        let s = left >= 0 ? Int(left.rounded(.up)) : Int(-left)
        let body = s >= 3600
            ? String(format: "%d:%02d:%02d", s / 3600, s / 60 % 60, s % 60)
            : String(format: "%d:%02d", s / 60, s % 60)
        return left < 0 && s > 0 ? "+" + body : body
    }

    static func load() -> TalkTimer {
        guard let data = UserDefaults.standard.data(forKey: storageKey),
              let saved = try? JSONDecoder().decode(TalkTimer.self, from: data),
              (1...longest).contains(saved.minutes) else { return TalkTimer() }
        return saved
    }

    func save() {
        UserDefaults.standard.set(try? JSONEncoder().encode(self), forKey: Self.storageKey)
    }
}

/// The timer's row in the Clicker: the time left (a tap sets the length), Start and Reset.
struct TalkTimerRow: View {
    @State private var timer = TalkTimer.load()
    @State private var left: TimeInterval = TalkTimer.load().left(at: Date())
    @State private var choosing = false
    @State private var minutes = 20

    var body: some View {
        HStack(spacing: 12) {
            Button {
                minutes = timer.minutes
                choosing = true
            } label: {
                Text(TalkTimer.text(left))
                    .font(.title.monospacedDigit())
                    .foregroundStyle(left <= 0 ? Color.red : Color.primary)
                    .frame(minHeight: 44)
            }
            .buttonStyle(.plain)
            .disabled(timer.running)
            .accessibilityHint("Sets the length of the talk")

            Button(timer.running ? "Pause" : "Start") {
                timer.toggle(at: Date())
                changed()
            }
            .buttonStyle(.bordered)
            .accessibilityLabel(timer.running ? "Pause timer" : "Start timer")

            if !timer.fresh {
                Button("Reset") {
                    timer = TalkTimer(minutes: timer.minutes)
                    changed()
                }
            }
        }
        // Restarts when the timer does, and stops with the screen.
        .task(id: timer) {
            while timer.running, !Task.isCancelled {
                let now = timer.left(at: Date())
                let times = TalkTimer.buzzes(before: left, after: now)
                left = now
                if times > 0 { Self.buzz(times) }
                try? await Task.sleep(for: .milliseconds(200))
            }
        }
        .sheet(isPresented: $choosing) {
            VStack(spacing: 8) {
                HStack {
                    Button("Cancel") { choosing = false }
                    Spacer()
                    Button("Set") {
                        choosing = false
                        timer = TalkTimer(minutes: minutes)
                        changed()
                    }
                    .fontWeight(.semibold)
                }
                Picker("Length in minutes", selection: $minutes) {
                    ForEach(1...TalkTimer.longest, id: \.self) { Text("\($0) min").tag($0) }
                }
                .pickerStyle(.wheel)
            }
            .padding()
            .presentationDetents([.height(280)])
            .presentationDragIndicator(.visible)
        }
    }

    private func changed() {
        left = timer.left(at: Date())
        timer.save()
    }

    private static func buzz(_ times: Int) {
        for i in 0..<times {
            DispatchQueue.main.asyncAfter(deadline: .now() + Double(i) * 0.7) {
                AudioServicesPlaySystemSound(kSystemSoundID_Vibrate)
            }
        }
    }
}
