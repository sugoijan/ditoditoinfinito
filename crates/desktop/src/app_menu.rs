//! The app menu in the UI's language, with Settings… under About.
//!
//! On macOS winit makes the app menu (About, Services, Hide, Hide Others,
//! Show All, Quit) with English titles; [`follow_language`] names its
//! items as macOS names them in its own apps in the language the UI
//! speaks (`ddi_l10n::msg::shell`), and again whenever that changes (an
//! Options choice). Items are found by what they do, so the order winit
//! makes them in, and `crate::quit`'s pointing Quit at the shell, do not
//! matter. Elsewhere there is no app menu.
//!
//! Round ST1 (`docs/plans/ui-levels.md`, 21): it adds "Settings…" directly
//! under About and its separator, as Apple's order has it, with ⌘, as its
//! key equivalent. The menu takes ⌘, before the window sees it, and the
//! window's keys have no settings shortcut on macOS
//! (`ddi_ui::Ui::set_settings_key`), so the two never both fire. The item
//! is enabled only where the screen up may open Settings
//! ([`settings_enabled`], from `ddi_ui::Ui::settings_available` every turn
//! of the loop): a play, a dialog, a field typed into, Settings open
//! already disable it. Chosen, the shell opens Settings as the screen's
//! own button would ([`settings_asked`]).

/// Names the app menu's items in the UI's language, when it is not
/// named in it already, and adds Settings… where it is not there yet
/// (cheap: called from every turn of the loop).
pub fn follow_language() {
    #[cfg(target_os = "macos")]
    imp::follow_language();
}

/// Whether the app menu's Settings… is enabled: the screen up may open
/// Settings now.
pub fn settings_enabled(on: bool) {
    #[cfg(target_os = "macos")]
    imp::SETTINGS_ON.set(on);
    #[cfg(not(target_os = "macos"))]
    let _ = on;
}

/// The app menu's Settings… was chosen (or ⌘, pressed) since the last
/// call.
pub fn settings_asked() -> bool {
    #[cfg(target_os = "macos")]
    {
        imp::SETTINGS_ASKED.replace(false)
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::{Cell, RefCell};

    use ddi_l10n::msg::shell;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{NSApplication, NSMenuItem};
    use objc2_foundation::NSString;

    thread_local! {
        /// The language the menu is named in.
        static NAMED: Cell<Option<&'static str>> = const { Cell::new(None) };
        /// Settings… was chosen ([`super::settings_asked`]).
        pub static SETTINGS_ASKED: Cell<bool> = const { Cell::new(false) };
        /// Settings… is enabled ([`super::settings_enabled`]).
        pub static SETTINGS_ON: Cell<bool> = const { Cell::new(false) };
        /// The item's target, which the item does not keep; there once the
        /// item is added.
        static TARGET: RefCell<Option<Retained<SettingsTarget>>> = const { RefCell::new(None) };
    }

    define_class!(
        // SAFETY: `NSObject` has no subclassing requirements, and
        // `SettingsTarget` implements no `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "DDISettingsTarget"]
        pub struct SettingsTarget;

        impl SettingsTarget {
            /// The app menu's Settings… (⌘,).
            #[unsafe(method(openSettings:))]
            fn open_settings(&self, _sender: Option<&AnyObject>) {
                SETTINGS_ASKED.set(true);
            }

            /// AppKit asks before it shows the menu and before it takes
            /// the key equivalent: enabled only where Settings may open.
            #[unsafe(method(validateMenuItem:))]
            fn validate_menu_item(&self, _item: Option<&AnyObject>) -> bool {
                SETTINGS_ON.get()
            }
        }
    );

    impl SettingsTarget {
        fn new(mtm: MainThreadMarker) -> Retained<SettingsTarget> {
            let this = SettingsTarget::alloc(mtm).set_ivars(());
            // SAFETY: `NSObject`'s `init` on a freshly allocated object.
            unsafe { msg_send![super(this), init] }
        }
    }

    /// Adds Settings… under About and its separator, then a separator
    /// before what followed (Services), once the app's menu is there.
    fn add_settings(mtm: MainThreadMarker) {
        if TARGET.with_borrow(Option::is_some) {
            return;
        }
        let Some(menu) = NSApplication::sharedApplication(mtm).mainMenu() else {
            return;
        };
        for i in 0..menu.numberOfItems() {
            let Some(submenu) = menu.itemAtIndex(i).and_then(|item| item.submenu()) else {
                continue;
            };
            let about = (0..submenu.numberOfItems()).find(|&j| {
                submenu
                    .itemAtIndex(j)
                    .is_some_and(|it| it.action() == Some(sel!(orderFrontStandardAboutPanel:)))
            });
            let Some(about) = about else {
                continue;
            };
            let target = SettingsTarget::new(mtm);
            // SAFETY: a fresh item, its title and key equivalent strings;
            // the selector is the target's, which takes the sender.
            let item = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &NSString::from_str(&shell::menu_settings()),
                    Some(sel!(openSettings:)),
                    &NSString::from_str(","),
                )
            };
            // SAFETY: `target` answers `openSettings:` and
            // `validateMenuItem:`, and is kept for the app's life
            // (`TARGET`).
            unsafe { item.setTarget(Some(&target)) };
            // After About's separator where winit put one, else right
            // under About with one of its own.
            let after_separator = submenu
                .itemAtIndex(about + 1)
                .is_some_and(|it| it.isSeparatorItem());
            let mut at = about + 1;
            if after_separator {
                at += 1;
            } else {
                submenu.insertItem_atIndex(&NSMenuItem::separatorItem(mtm), at);
                at += 1;
            }
            submenu.insertItem_atIndex(&item, at);
            submenu.insertItem_atIndex(&NSMenuItem::separatorItem(mtm), at + 1);
            TARGET.with_borrow_mut(|kept| *kept = Some(target));
            // Named again in the language now, with the rest.
            NAMED.set(None);
            return;
        }
    }

    pub fn follow_language() {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        add_settings(mtm);
        let tag = ddi_l10n::current().tag;
        if NAMED.get() == Some(tag) {
            return;
        }
        // None before the app has finished launching: named on a later turn.
        let Some(menu) = NSApplication::sharedApplication(mtm).mainMenu() else {
            return;
        };
        for i in 0..menu.numberOfItems() {
            let Some(submenu) = menu.itemAtIndex(i).and_then(|item| item.submenu()) else {
                continue;
            };
            for j in 0..submenu.numberOfItems() {
                let Some(item) = submenu.itemAtIndex(j) else {
                    continue;
                };
                // The one item with a submenu (whose action AppKit makes
                // `submenuAction:`) is Services.
                let title = match item.action() {
                    _ if item.submenu().is_some() => shell::menu_services(),
                    Some(a) if a == sel!(orderFrontStandardAboutPanel:) => shell::menu_about(),
                    Some(a) if a == sel!(openSettings:) => shell::menu_settings(),
                    Some(a) if a == sel!(hide:) => shell::menu_hide(),
                    Some(a) if a == sel!(hideOtherApplications:) => shell::menu_hide_others(),
                    Some(a) if a == sel!(unhideAllApplications:) => shell::menu_show_all(),
                    // `quit:` once `crate::quit` points it at the shell.
                    Some(a) if a == sel!(terminate:) || a == sel!(quit:) => shell::menu_quit(),
                    _ => continue,
                };
                item.setTitle(&NSString::from_str(&title));
            }
        }
        NAMED.set(Some(tag));
    }
}
