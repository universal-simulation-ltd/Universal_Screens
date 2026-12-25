import XCTest
/// The store pictures of the real iPhone app, driven against capture-host.
/// Run by capture.sh, never part of the app's own project.
final class StoreShots: XCTestCase {
  override func setUp() { continueAfterFailure = false }
  func open(_ hosts: String) -> XCUIApplication {
    let a = XCUIApplication()
    a.launchArguments = ["-savedConnections", "<" + Data(hosts.utf8).map { String(format: "%02x", $0) }.joined() + ">", "-seenWelcome", "YES"]
    a.launch(); return a
  }
  func host(_ port: Int, _ mode: String) -> String {
    #"[{"addr":"127.0.0.1:\#(port)","hostname":"Living room Mac","os":"macos","mode":"\#(mode)","pin":0,"hidden":false,"lastConnected":1,"customName":""}]"#
  }
  func connect(_ port: Int, _ mode: String) -> XCUIApplication {
    let a = open(host(port, mode)); let row = a.staticTexts["Living room Mac"].firstMatch
    XCTAssertTrue(row.waitForExistence(timeout: 15)); sleep(2); row.tap(); sleep(5)
    XCTAssertTrue(a.buttons["Disconnect"].exists); return a
  }
  func shot(_ n: String) { let t = XCTAttachment(screenshot: XCUIScreen.main.screenshot()); t.name = n; t.lifetime = .keepAlways; add(t) }

  func test01Remote() { let a = connect(9200, "control"); a.pinch(withScale: 1.15, velocity: 1); sleep(2); shot("01-remote") }
  func test02Clicker() { _ = connect(9200, "clicker"); shot("02-clicker") }
  func test03Keys() { let a = connect(9201, "control"); a.buttons["Type on the computer"].tap(); sleep(3)
    let tip = a.buttons["Continue"]; if tip.exists { tip.tap(); sleep(2) }
    shot("03-keys") }
  func test04Trackpad() { _ = connect(9200, "trackpad"); shot("04-trackpad") }
  func test05Connect() {
    _ = open(#"[{"addr":"192.168.1.24:9000","hostname":"Living room Mac","os":"macos","mode":"control","pin":0,"hidden":false,"lastConnected":3,"customName":""},{"addr":"192.168.1.31:9000","hostname":"Meeting room PC","os":"windows","mode":"clicker","pin":0,"hidden":false,"lastConnected":2,"customName":""},{"addr":"192.168.1.40:9000","hostname":"Workshop","os":"linux","mode":"trackpad","pin":0,"hidden":false,"lastConnected":1,"customName":""}]"#)
    sleep(3); shot("05-connect")
  }
  func test06Modes() { let a = open(host(9200, "").replacingOccurrences(of: "127.0.0.1:9200", with: "192.168.1.24:9000")); sleep(2); a.staticTexts["Living room Mac"].firstMatch.tap(); sleep(2); a.buttons["More options"].firstMatch.tap(); sleep(2); shot("06-modes") }
  // Held sideways, top edge to the left; capture.sh turns the picture upright.
  func test07SecondScreen() { XCUIDevice.shared.orientation = .landscapeLeft; _ = connect(9200, "secondScreen"); sleep(3); shot("07-second-screen"); XCUIDevice.shared.orientation = .portrait }
}
