//! "Easy connect was used" as a macOS notification (2026-12-17, James: "Even
//! with easy connect, can we send a notification to say Easy Connect was used
//! on this device, click here to manage authorisations").
//!
//! Each time a device comes in by easy connect (by key, with no code), the
//! host posts a notification. Clicking it brings the app forward (the window
//! comes back from the Dock as for a Dock click, see `background`) and opens
//! Paired devices, where its tick can be taken off.
//!
//! Only the installed app does this: the notification centre needs a bundle,
//! and asking for permission from a `cargo run` binary throws. macOS asks the
//! person once whether to allow notifications from Universal Screens.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{declare_class, msg_send_id, mutability, ClassType, DeclaredClass};
use objc2_foundation::{NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification, UNNotificationPresentationOptions,
    UNNotificationRequest, UNNotificationResponse, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};

declare_class!(
    /// Shows our notification even while the window is in front, and turns a
    /// click on it into "open Paired devices".
    struct Delegate;

    unsafe impl ClassType for Delegate {
        type Super = NSObject;
        type Mutability = mutability::InteriorMutable;
        const NAME: &'static str = "UniversalScreensNotificationDelegate";
    }

    impl DeclaredClass for Delegate {}

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        #[method(userNotificationCenter:willPresentNotification:withCompletionHandler:)]
        unsafe fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            handler: &block2::Block<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            handler.call((UNNotificationPresentationOptions::UNNotificationPresentationOptionBanner | UNNotificationPresentationOptions::UNNotificationPresentationOptionList,));
        }

        #[method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:)]
        unsafe fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            _response: &UNNotificationResponse,
            handler: &block2::Block<dyn Fn()>,
        ) {
            extender_host_ui::request_manage_paired();
            handler.call(());
        }
    }
);

impl Delegate {
    fn new() -> Retained<Self> {
        unsafe { msg_send_id![Self::alloc(), init] }
    }
}

/// Set up notifications: the delegate, the one-time permission question, and
/// the hook the accept loop calls. Call once, from the main thread, in the
/// installed app only.
pub fn init() {
    let center = unsafe { UNUserNotificationCenter::currentNotificationCenter() };
    let delegate = Delegate::new();
    unsafe { center.setDelegate(Some(ProtocolObject::from_ref(&*delegate))) };
    // The centre holds its delegate weakly: keep ours for the app's life.
    std::mem::forget(delegate);
    let done = RcBlock::new(|_granted: Bool, _err: *mut NSError| {});
    unsafe {
        center.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::UNAuthorizationOptionAlert | UNAuthorizationOptions::UNAuthorizationOptionSound,
            &done,
        );
    }
    extender_host_ui::set_easy_connect_notifier(post);
}

/// Post "Easy connect was used" for `label`.
fn post(label: &str) {
    let (title, body) = extender_host_ui::easy_connect_used_text(label);
    unsafe {
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&title));
        content.setBody(&NSString::from_str(&body));
        let id = NSString::from_str(&format!(
            "easy-connect-{}",
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())
        ));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, None);
        UNUserNotificationCenter::currentNotificationCenter().addNotificationRequest_withCompletionHandler(&request, None);
    }
}
