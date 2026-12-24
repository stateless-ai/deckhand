//! Shows alerts through macOS, and hears when one is clicked.

use std::sync::OnceLock;

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::{NSArray, NSBundle, NSError, NSObject, NSObjectProtocol, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSettings, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use tauri::async_runtime::{Receiver, channel};

use super::{Order, Text};

type OnClick = Box<dyn Fn(&str) + Send + Sync>;

define_class!(
    // SAFETY: NSObject may be subclassed freely, and this has no `Drop`.
    #[unsafe(super(NSObject))]
    #[ivars = OnClick]
    struct Delegate;

    // SAFETY: NSObjectProtocol asks for nothing.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: the signatures are those of the protocol, and both call their
    // handler exactly once, as it asks.
    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// Asked when the app is active. It may be without its window in front.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _alert: &UNNotification,
            answer: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            answer.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn was_clicked(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            let id = response.notification().request().identifier();
            (self.ivars())(&id.to_string());
            done.call(());
        }
    }
);

/// None when this is not an app that macOS knows, such as in `tauri dev`. The
/// notification center would end the process then.
fn center() -> Option<Retained<UNUserNotificationCenter>> {
    static IS_APP: OnceLock<bool> = OnceLock::new();
    let is_app = IS_APP.get_or_init(|| {
        let bundle = NSBundle::mainBundle();
        bundle.bundleIdentifier().is_some() && bundle.bundlePath().to_string().ends_with(".app")
    });
    is_app.then(UNUserNotificationCenter::currentNotificationCenter)
}

/// Call it before the app has finished starting, or a click that starts the app
/// is missed. `on_click` gets the id of the alert.
pub fn start(on_click: impl Fn(&str) + Send + Sync + 'static) {
    let Some(center) = center() else {
        eprintln!("No alerts, because this does not run as an app");
        return;
    };
    let delegate = Delegate::alloc().set_ivars(Box::new(on_click));
    // SAFETY: this is how NSObject is initialised.
    let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
    center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // The center does not keep it alive, and it is needed until the app quits.
    std::mem::forget(delegate);
    // From an earlier run. Their sessions may be long gone.
    center.removeAllDeliveredNotifications();
}

/// Returns at once. macOS works on it in the background.
pub fn carry_out(orders: &[Order]) {
    if orders.is_empty() {
        return;
    }
    let Some(center) = center() else {
        return;
    };
    for order in orders {
        match order {
            Order::Send { id, text } => send(&center, id, text),
            Order::TakeBack { id } => {
                let ids = NSArray::from_retained_slice(&[NSString::from_str(id)]);
                center.removePendingNotificationRequestsWithIdentifiers(&ids);
                center.removeDeliveredNotificationsWithIdentifiers(&ids);
            }
        }
    }
}

fn send(center: &UNUserNotificationCenter, id: &str, text: &Text) {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&text.title));
    content.setBody(&NSString::from_str(&text.body));
    content.setSound(Some(&UNNotificationSound::defaultSound()));
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(id),
        &content,
        None,
    );
    let sent = RcBlock::new(|error: *mut NSError| {
        if let Some(problem) = describe(error) {
            eprintln!("An alert was not shown: {problem}");
        }
    });
    center.addNotificationRequest_withCompletionHandler(&request, Some(&sent));
}

fn describe(error: *mut NSError) -> Option<String> {
    // SAFETY: macOS passes null or an error that lives as long as the call.
    let error = unsafe { error.as_ref() }?;
    Some(error.localizedDescription().to_string())
}

/// Whether the user has not yet decided about alerts.
pub async fn is_undecided() -> bool {
    let Some(mut answer) = ask_status() else {
        return false;
    };
    answer.recv().await == Some(true)
}

fn ask_status() -> Option<Receiver<bool>> {
    let center = center()?;
    let (sender, receiver) = channel(1);
    let answered = RcBlock::new(move |settings: std::ptr::NonNull<UNNotificationSettings>| {
        // SAFETY: macOS passes settings that live as long as the call.
        let status = unsafe { settings.as_ref() }.authorizationStatus();
        // Only fails when nobody waits for it any more.
        let _ = sender.try_send(status == UNAuthorizationStatus::NotDetermined);
    });
    center.getNotificationSettingsWithCompletionHandler(&answered);
    Some(receiver)
}

/// Lets macOS ask the user, and waits for the answer. An error means that macOS
/// did not ask.
pub async fn ask_permission() -> Result<(), String> {
    let mut answer = request_permission().ok_or("this copy does not run as an app")?;
    let problem = answer.recv().await.flatten();
    // Saying no is reported as an error too, but then it is decided.
    if is_undecided().await {
        return Err(problem.unwrap_or_else(|| "it gave no reason".into()));
    }
    Ok(())
}

fn request_permission() -> Option<Receiver<Option<String>>> {
    let center = center()?;
    let (sender, receiver) = channel(1);
    let answered = RcBlock::new(move |_granted: Bool, error: *mut NSError| {
        // Only fails when nobody waits for it any more.
        let _ = sender.try_send(describe(error));
    });
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &answered,
    );
    Some(receiver)
}
