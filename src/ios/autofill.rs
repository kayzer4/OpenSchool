
#[cfg(any(feature = "uikit", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CredentialTrait {
    ContentType,
    Autocorrection,
    SpellChecking,
    InlinePrediction,
    SmartQuotes,
    SmartDashes,
    SmartInsertDelete,
    GrammarChecking,
}

#[cfg(any(feature = "uikit", test))]
fn reconcile_credential_traits(
    mut matches: impl FnMut(CredentialTrait) -> Option<bool>,
    mut restore: impl FnMut(CredentialTrait),
) -> usize {
    let mut repaired = 0;
    for kind in [
        CredentialTrait::ContentType,
        CredentialTrait::Autocorrection,
        CredentialTrait::SpellChecking,
        CredentialTrait::InlinePrediction,
        CredentialTrait::SmartQuotes,
        CredentialTrait::SmartDashes,
        CredentialTrait::SmartInsertDelete,
        CredentialTrait::GrammarChecking,
    ] {
        if matches(kind) == Some(false) {
            restore(kind);
            repaired += 1;
        }
    }
    repaired
}

#[cfg(any(feature = "uikit", test))]
fn coordinate_navigation_focus(
    keyboard_visible: bool,
    interactive: bool,
    wait: impl FnOnce(Box<dyn Fn(bool)>),
    complete: impl Fn(bool) + 'static,
) {
    if keyboard_visible && !interactive {
        complete(false);
    } else {
        wait(Box::new(complete));
    }
}

#[cfg(any(feature = "uikit", test))]
fn complete_navigation_focus(
    cancelled: bool,
    keyboard_visible: bool,
    post: impl FnOnce(Box<dyn FnOnce()>),
    focus: impl FnOnce() + 'static,
) {
    if cancelled {
        return;
    }
    if keyboard_visible {
        focus();
    } else {
        post(Box::new(focus));
    }
}

#[cfg(feature = "uikit")]
pub mod ios {
    use day::prelude::Signal;
    use objc2::rc::{Retained, Weak};
    use objc2::runtime::{ProtocolObject, Sel};
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class};
    use objc2_foundation::{
        NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol, NSString,
    };
    use objc2_ui_kit::{
        UIControlEvents, UITextAutocorrectionType,
        UITextContentTypeNewPassword, UITextContentTypePassword, UITextContentTypeUsername,
        UITextField, UITextFieldDelegate, UITextInlinePredictionType,
        UITextInputTraits,
        UITextSmartDashesType, UITextSmartInsertDeleteType, UITextSmartQuotesType,
        UITextSpellCheckingType, UIView,
    };
    use std::cell::RefCell;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Role {
        Username,
        Password,
        NewPassword,
    }

    thread_local! {
        static FIELDS: RefCell<Vec<(Weak<UITextField>, Role)>> = const { RefCell::new(Vec::new()) };
        static VALUES: RefCell<Vec<(Weak<UITextField>, Signal<String>)>> = const { RefCell::new(Vec::new()) };
        static OBSERVER: RefCell<Option<Retained<InputModeObserver>>> = const { RefCell::new(None) };
    }

    const GRAMMAR_CHECKING_NO: isize = 1;

    fn grammar_checking(field: &UITextField) -> Option<isize> {
        (field.respondsToSelector(objc2::sel!(grammarCheckingType))
            && field.respondsToSelector(objc2::sel!(setGrammarCheckingType:)))
            .then(|| unsafe { objc2::msg_send![field, grammarCheckingType] })
    }

    fn credential_traits(field: &UITextField, role: Role) -> usize {
        use super::CredentialTrait::*;
        let content_type = unsafe {
            match role {
                Role::Username => UITextContentTypeUsername,
                Role::Password => UITextContentTypePassword,
                Role::NewPassword => UITextContentTypeNewPassword,
            }
        };
        super::reconcile_credential_traits(
            |kind| match kind {
                ContentType => Some(&*field.textContentType() == content_type),
                Autocorrection => Some(field.autocorrectionType() == UITextAutocorrectionType::No),
                SpellChecking => Some(field.spellCheckingType() == UITextSpellCheckingType::No),
                SmartQuotes => Some(field.smartQuotesType() == UITextSmartQuotesType::No),
                SmartDashes => Some(field.smartDashesType() == UITextSmartDashesType::No),
                SmartInsertDelete => Some(field.smartInsertDeleteType() == UITextSmartInsertDeleteType::No),
                GrammarChecking => grammar_checking(field).map(|value| value == GRAMMAR_CHECKING_NO),
                InlinePrediction => {
                    (field.respondsToSelector(objc2::sel!(inlinePredictionType))
                        && field.respondsToSelector(objc2::sel!(setInlinePredictionType:)))
                        .then(|| field.inlinePredictionType() == UITextInlinePredictionType::No)
                }
            },
            |kind| match kind {
                ContentType => field.setTextContentType(Some(content_type)),
                Autocorrection => field.setAutocorrectionType(UITextAutocorrectionType::No),
                SpellChecking => field.setSpellCheckingType(UITextSpellCheckingType::No),
                SmartQuotes => field.setSmartQuotesType(UITextSmartQuotesType::No),
                SmartDashes => field.setSmartDashesType(UITextSmartDashesType::No),
                SmartInsertDelete => field.setSmartInsertDeleteType(UITextSmartInsertDeleteType::No),
                GrammarChecking => unsafe {
                    let _: () = objc2::msg_send![field, setGrammarCheckingType: GRAMMAR_CHECKING_NO];
                },
                InlinePrediction => field.setInlinePredictionType(UITextInlinePredictionType::No),
            },
        )
    }

    fn supplemental_traits(field: &UITextField, role: Role) {
        credential_traits(field, role);
        if let Role::NewPassword = role {
            if let Some(mtm) = MainThreadMarker::new() {
                let descriptor = NSString::from_str(
                    "minlength: 12; maxlength: 15; required: lower; required: upper; required: digit; required: [!]; allowed: lower, upper, digit, [!];",
                );
                let rules = objc2_ui_kit::UITextInputPasswordRules::passwordRulesWithDescriptor(
                    &descriptor,
                    mtm,
                );
                field.setPasswordRules(Some(&rules));
            }
        }

        let assistant = field.inputAssistantItem();
        if assistant.allowsHidingShortcuts() {
            assistant.setAllowsHidingShortcuts(false);
        }
    }

    fn find_field(view: &UIView) -> Option<Retained<UITextField>> {
        if let Some(field) = view.downcast_ref::<UITextField>() {
            return Some(field.retain());
        }
        view.subviews().iter().find_map(|child| find_field(&child))
    }

    pub fn configure(view: &UIView, role: Role) {
        let Some(field) = find_field(view) else {
            return;
        };
        supplemental_traits(&field, role);
        trace_traits(&field, role, "configured");
        FIELDS.with(|all| {
            let mut all = all.borrow_mut();
            all.retain(|(weak, _)| weak.load().is_some_and(|f| !std::ptr::eq(&*f, &*field)));
            all.push((Weak::new(&*field), role));
        });
        install_observer();
    }

    fn bind_value(view: &UIView, value: Signal<String>) {
        let Some(field) = find_field(view) else {
            return;
        };
        VALUES.with(|values| {
            let mut values = values.borrow_mut();
            values.retain(|(weak, _)| weak.load().is_some_and(|old| !std::ptr::eq(&*old, &*field)));
            values.push((Weak::new(&*field), value));
        });
    }

    pub fn username(view: &UIView, value: Signal<String>) {
        configure(view, Role::Username);
        bind_value(view, value);
        if let Some(field) = find_field(view) {
            install_return_delegate(&field);
        }
    }

    pub fn capture_password(view: &UIView, value: Signal<String>) {
        configure(view, Role::Password);
        bind_value(view, value);
        view.setUserInteractionEnabled(false);
        view.setClipsToBounds(true);
        view.layer().setMasksToBounds(true);
        if let Some(field) = find_field(view) {
            field.setTextColor(Some(&objc2_ui_kit::UIColor::clearColor()));
            field.setBackgroundColor(Some(&objc2_ui_kit::UIColor::clearColor()));
            unsafe { field.setTintColor(Some(&objc2_ui_kit::UIColor::clearColor())) };
            field.setClipsToBounds(true);
            field.layer().setMasksToBounds(true);
        }
    }

    pub fn sync_values() {
        let updates = VALUES.with(|values| {
            let mut values = values.borrow_mut();
            values.retain(|(weak, _)| weak.load().is_some());
            values
                .iter()
                .filter_map(|(weak, value)| {
                    Some((
                        *value,
                        weak.load()?
                            .text()
                            .map(|s| s.to_string())
                            .unwrap_or_default(),
                    ))
                })
                .collect::<Vec<_>>()
        });
        for (value, text) in updates {
            if value.get_untracked() != text {
                value.set(text);
            }
        }
    }

    pub fn refresh_active() {
        reconcile_active_traits("app-language");
    }

    pub fn password(view: &UIView, value: Signal<String>) {
        configure(view, Role::Password);
        bind_value(view, value);
        let Some(field) = find_field(view) else {
            return;
        };
        install_return_delegate(&field);
    }

    pub fn focus_after_navigation(role: Role, allowed: impl Fn() -> bool + 'static) {
        use std::rc::Rc;
        fn enqueue(role: Role, allowed: Rc<dyn Fn() -> bool>, retry: bool) {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            if !allowed() {
                return;
            }
            let field = FIELDS.with(|fields| {
                fields.borrow().iter().rev().find_map(|(weak, known)| {
                    let field = weak.load()?;
                    (*known == role && field.isUserInteractionEnabled()).then_some(field)
                })
            });
            let bound =
                dispatch2::MainThreadBound::new((field.map(|f| Weak::new(&*f)), allowed), mtm);
            dispatch2::DispatchQueue::main().exec_async(move || {
                let Some(mtm) = MainThreadMarker::new() else {
                    return;
                };
                let (weak, allowed) = bound.get(mtm);
                if !allowed() {
                    return;
                }
                let field = weak.as_ref().and_then(Weak::load);
                let Some(field) = field.filter(|f| f.window().is_some()) else {
                    if retry {
                        enqueue(role, allowed.clone(), false);
                    }
                    return;
                };
                let weak = Weak::new(&*field);
                let allowed = allowed.clone();
                let finish = move || {
                    if !allowed() {
                        return;
                    }
                    let Some(field) = weak.load() else { return };
                    if field.window().is_none()
                        || !field.isUserInteractionEnabled()
                        || field.isFirstResponder()
                    {
                        return;
                    }
                    let mut responder = field.nextResponder();
                    while let Some(current) = responder {
                        if let Some(vc) = current.downcast_ref::<objc2_ui_kit::UIViewController>() {
                            if let Some(nav) = vc.navigationController() {
                                if !nav
                                    .topViewController()
                                    .is_some_and(|top| std::ptr::eq(&*top, vc))
                                {
                                    return;
                                }
                            }
                            break;
                        }
                        responder = current.nextResponder();
                    }
                    field.layoutIfNeeded();
                    trace_traits(&field, role, "navigation-focus-before");
                    let focus = block2::RcBlock::new(|| {
                        field.becomeFirstResponder();
                    });
                    if crate::ios::keyboard::get_keyboard_height()
                        > crate::ios::keyboard::get_safe_area_bottom()
                    {
                        UIView::performWithoutAnimation(&focus, mtm);
                        crate::ios::keyboard::sync_follower_for_responder(&field);
                    } else {
                        field.becomeFirstResponder();
                    }
                    trace_traits(&field, role, "navigation-focus-after");
                };
                let finish = Rc::new(finish);
                let complete = Rc::new(move |cancelled| {
                    let keyboard_visible = crate::ios::keyboard::get_keyboard_height()
                        > crate::ios::keyboard::get_safe_area_bottom();
                    crate::ios::nslog::nslog(&format!(
                        "[AutoFill] event=navigation-complete cancelled={cancelled} keyboard_visible={keyboard_visible}"
                    ));
                    let finish = finish.clone();
                    super::complete_navigation_focus(cancelled, keyboard_visible, move |focus| {
                        let bound = dispatch2::MainThreadBound::new(focus, mtm);
                        dispatch2::DispatchQueue::main().exec_async(move || {
                            if let Some(mtm) = MainThreadMarker::new() {
                                bound.into_inner(mtm)();
                            }
                        });
                    }, move || finish());
                });
                let mut responder = field.nextResponder();
                while let Some(current) = responder {
                    if let Some(vc) = current.downcast_ref::<objc2_ui_kit::UIViewController>() {
                        let coordinator = vc.transitionCoordinator().or_else(|| {
                            vc.navigationController()
                                .and_then(|nav| nav.transitionCoordinator())
                        });
                        if let Some(coordinator) = coordinator {
                            use objc2_ui_kit::{
                                UIViewControllerTransitionCoordinator,
                                UIViewControllerTransitionCoordinatorContext,
                            };
                            let visible = crate::ios::keyboard::get_keyboard_height()
                                > crate::ios::keyboard::get_safe_area_bottom();
                            let fallback = complete.clone();
                            super::coordinate_navigation_focus(
                                visible, coordinator.initiallyInteractive(),
                                |on_complete| {
                                    let completion = block2::RcBlock::new(
                                        move |context: std::ptr::NonNull<ProtocolObject<
                                            dyn UIViewControllerTransitionCoordinatorContext,
                                        >>| {
                                            on_complete(unsafe { context.as_ref().isCancelled() });
                                        },
                                    );
                                    if !coordinator.animateAlongsideTransition_completion(None, Some(&completion)) {
                                        fallback(false);
                                    }
                                },
                                move |cancelled| complete(cancelled),
                            );
                            return;
                        }
                        break;
                    }
                    responder = current.nextResponder();
                }
                complete(false);
            });
        }
        enqueue(role, Rc::new(allowed), true);
    }

    pub fn reset() {
        VALUES.with(|values| values.borrow_mut().clear());
        FIELDS.with(|fields| fields.borrow_mut().clear());
    }

    struct ReturnKeyIvars {
        original: Option<Retained<ProtocolObject<dyn UITextFieldDelegate>>>,
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "OpenSchoolAuthReturnDelegate"]
        #[ivars = ReturnKeyIvars]
        struct ReturnKeyDelegate;
        unsafe impl NSObjectProtocol for ReturnKeyDelegate {}
        unsafe impl UITextFieldDelegate for ReturnKeyDelegate {
            #[unsafe(method(textFieldShouldReturn:))]
            fn should_return(&self, field: &UITextField) -> bool {
                field.sendActionsForControlEvents(UIControlEvents::EditingDidEndOnExit);
                false
            }
        }
        impl ReturnKeyDelegate {
            #[unsafe(method(respondsToSelector:))]
            fn responds_to_selector(&self, selector: Sel) -> bool {
                let own: bool = unsafe {
                    objc2::msg_send![super(self), respondsToSelector: selector]
                };
                own || self.ivars().original.as_ref()
                    .is_some_and(|original| original.respondsToSelector(selector))
            }

            #[unsafe(method_id(forwardingTargetForSelector:))]
            fn forwarding_target(&self, selector: Sel)
                -> Option<Retained<ProtocolObject<dyn UITextFieldDelegate>>>
            {
                self.ivars().original.as_ref()
                    .filter(|original| original.respondsToSelector(selector))
                    .cloned()
            }
        }
    );

    static RETURN_PROXY_KEY: u8 = 0;

    fn install_return_delegate(field: &UITextField) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let key = std::ptr::from_ref(&RETURN_PROXY_KEY).cast();
        let object = std::ptr::from_ref(field).cast::<objc2::runtime::AnyObject>();
        unsafe {
            if !objc2::ffi::objc_getAssociatedObject(object, key).is_null() {
                return;
            }
            let allocated = ReturnKeyDelegate::alloc(mtm).set_ivars(ReturnKeyIvars {
                original: field.delegate(),
            });
            let delegate: Retained<ReturnKeyDelegate> =
                objc2::msg_send![super(allocated), init];
            objc2::ffi::objc_setAssociatedObject(
                object.cast_mut(), key,
                Retained::as_ptr(&delegate).cast_mut().cast(),
                objc2::ffi::OBJC_ASSOCIATION_RETAIN_NONATOMIC,
            );
            field.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        }
    }

    fn trace_traits(field: &UITextField, role: Role, event: &str) {
        let language = field
            .textInputMode()
            .and_then(|mode| mode.primaryLanguage())
            .map(|value| value.to_string())
            .unwrap_or_default();
        let prediction = if field.respondsToSelector(objc2::sel!(inlinePredictionType)) {
            field.inlinePredictionType().0.to_string()
        } else {
            "unsupported".into()
        };
        let grammar = grammar_checking(field)
            .map(|value| value.to_string())
            .unwrap_or_else(|| "unsupported".into());
        crate::ios::nslog::nslog(&format!(
            "[AutoFill] event={event} role={role:?} language={language} content_type={} secure={} focused={} keyboard_type={} autocorrection={} spellcheck={} inline_prediction={} smart_quotes={} smart_dashes={} smart_insert_delete={} grammar_checking={} allows_hiding_shortcuts={}",
            field.textContentType(),
            field.isSecureTextEntry(),
            field.isFirstResponder(),
            field.keyboardType().0,
            field.autocorrectionType().0,
            field.spellCheckingType().0,
            prediction,
            field.smartQuotesType().0,
            field.smartDashesType().0,
            field.smartInsertDeleteType().0,
            grammar,
            field.inputAssistantItem().allowsHidingShortcuts(),
        ));
    }

    fn active_field() -> Option<(Retained<UITextField>, Role)> {
        FIELDS.with(|all| {
            let mut all = all.borrow_mut();
            all.retain(|(weak, _)| weak.load().is_some());
            all.iter().find_map(|(weak, role)| {
                let field = weak.load()?;
                field.isFirstResponder().then_some((field, *role))
            })
        })
    }

    fn reconcile_active_traits(event: &str) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Some((field, role)) = active_field() else {
            crate::ios::nslog::nslog(&format!("[AutoFill] event={event} active_field=none"));
            return;
        };
        trace_traits(&field, role, &format!("{event}:received"));
        let repaired = credential_traits(&field, role);
        trace_traits(&field, role, &format!("{event}:reconciled repaired={repaired}"));

        let bound = dispatch2::MainThreadBound::new(Weak::new(&*field), mtm);
        let event = event.to_owned();
        dispatch2::DispatchQueue::main().exec_async(move || {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            let Some(field) = bound.get(mtm).load() else {
                return;
            };
            let Some((current, current_role)) = active_field() else {
                return;
            };
            if !std::ptr::eq(&*field, &*current)
                || current_role != role
                || field.window().is_none()
                || !field.isUserInteractionEnabled()
            {
                return;
            }
            trace_traits(&field, role, &format!("{event}:settled"));
            let repaired = credential_traits(&field, role);
            trace_traits(
                &field,
                role,
                &format!("{event}:settled-reconciled repaired={repaired}"),
            );
        });
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "OpenSchoolInputModeObserver"]
        struct InputModeObserver;
        unsafe impl NSObjectProtocol for InputModeObserver {}
        impl InputModeObserver {
            #[unsafe(method(textChanged:))]
            fn text_changed(&self, notification: &NSNotification) {
                let Some(object) = notification.object() else { return };
                let Some(field) = object.downcast_ref::<UITextField>() else { return };
                let value = VALUES.with(|values| values.borrow().iter().find_map(|(weak, value)| {
                    weak.load().filter(|known| std::ptr::eq(&**known, field)).map(|_| *value)
                }));
                if let Some(value) = value {
                    let text = field.text().map(|s| s.to_string()).unwrap_or_default();
                    if value.get_untracked() != text { value.set(text); }
                }
            }

            #[unsafe(method(inputModeChanged:))]
            fn input_mode_changed(&self, notification: &NSNotification) {
                let event = notification.name().to_string();
                reconcile_active_traits(&event);
            }
        }
    );

    fn install_observer() {
        OBSERVER.with(|slot| {
            if slot.borrow().is_some() {
                return;
            }
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            let observer: Retained<InputModeObserver> =
                unsafe { objc2::msg_send![InputModeObserver::alloc(mtm), init] };
            let center = NSNotificationCenter::defaultCenter();
            unsafe {
                center.addObserver_selector_name_object(
                    &observer,
                    objc2::sel!(textChanged:),
                    Some(objc2_ui_kit::UITextFieldTextDidChangeNotification),
                    None,
                );
                center.addObserver_selector_name_object(
                    &observer,
                    objc2::sel!(inputModeChanged:),
                    Some(objc2_ui_kit::UITextInputCurrentInputModeDidChangeNotification),
                    None,
                );
                center.addObserver_selector_name_object(
                    &observer,
                    objc2::sel!(inputModeChanged:),
                    Some(objc2_ui_kit::UITextFieldTextDidBeginEditingNotification),
                    None,
                );
            }
            *slot.borrow_mut() = Some(observer);
        });
    }
}

pub fn username(node: day::RNode, value: day::reactive::Signal<String>) {
    #[cfg(feature = "uikit")]
    let _ = day_uikit::with_native(node, move |view, _, _| ios::username(view, value));
    #[cfg(not(feature = "uikit"))]
    let _ = (node, value);
}

pub fn capture_password(node: day::RNode, value: day::reactive::Signal<String>) {
    #[cfg(feature = "uikit")]
    let _ = day_uikit::with_native(node, move |view, _, _| ios::capture_password(view, value));
    #[cfg(not(feature = "uikit"))]
    let _ = (node, value);
}

pub fn password(node: day::RNode, value: day::reactive::Signal<String>) {
    #[cfg(feature = "uikit")]
    let _ = day_uikit::with_native(node, move |view, _, _| ios::password(view, value));
    #[cfg(not(feature = "uikit"))]
    let _ = (node, value);
}

/// Pulls any native AutoFill value into its reactive field before the form
/// changes locale or submits. Other toolkits keep their values in Day already.
pub fn sync_values() {
    #[cfg(feature = "uikit")]
    ios::sync_values();
}

/// Reapplies the active native field's traits after a locale change.
pub fn refresh_active() {
    #[cfg(feature = "uikit")]
    ios::refresh_active();
}

pub fn new_password(node: day::RNode) {
    #[cfg(feature = "uikit")]
    let _ = day_uikit::with_native(node, |view, _, _| {
        ios::configure(view, ios::Role::NewPassword)
    });
    #[cfg(not(feature = "uikit"))]
    let _ = node;
}

pub fn current_password(node: day::RNode) {
    #[cfg(feature = "uikit")]
    let _ = day_uikit::with_native(node, |view, _, _| ios::configure(view, ios::Role::Password));
    #[cfg(not(feature = "uikit"))]
    let _ = node;
}

#[cfg(test)]
mod credential_trait_tests {
    use super::{CredentialTrait, reconcile_credential_traits};
    use std::cell::RefCell;

    #[test]
    fn repairs_smart_formatting_alongside_intact_credential_traits() {
        let writes = RefCell::new(Vec::new());
        let repaired = reconcile_credential_traits(
            |kind| match kind {
                CredentialTrait::ContentType | CredentialTrait::Autocorrection
                | CredentialTrait::SpellChecking | CredentialTrait::InlinePrediction
                | CredentialTrait::GrammarChecking => Some(true),
                _ => Some(false),
            },
            |kind| writes.borrow_mut().push(format!("{kind:?}")),
        );
        assert_eq!(repaired, 3, "all smart formatting must be disabled on layout changes");
        assert_eq!(*writes.borrow(), ["SmartQuotes", "SmartDashes", "SmartInsertDelete"]);
    }

    #[test]
    fn repairs_supported_grammar_checking_without_touching_other_traits() {
        use CredentialTrait::*;
        let writes = RefCell::new(Vec::new());
        let repaired = reconcile_credential_traits(
            |kind| match kind {
                ContentType | Autocorrection | SpellChecking | InlinePrediction
                | SmartQuotes | SmartDashes | SmartInsertDelete => Some(true),
                GrammarChecking => Some(false),
            },
            |kind| writes.borrow_mut().push(format!("{kind:?}")),
        );
        assert_eq!(repaired, 1);
        assert_eq!(*writes.borrow(), ["GrammarChecking"]);
    }

    #[test]
    fn unchanged_credential_traits_never_invoke_native_setters() {
        for _ in 0..4 {
            assert_eq!(reconcile_credential_traits(
                |_| Some(true),
                |_| panic!("an intact credential session must receive no setters"),
            ), 0);
        }
    }

    #[test]
    fn repairs_only_drifted_traits_and_is_idle_on_the_next_input_mode_event() {
        use CredentialTrait::*;
        let state = RefCell::new([Some(true), Some(false), Some(false), Some(false), Some(true), Some(true), Some(true), Some(true)]);
        let writes = RefCell::new(Vec::new());
        let reconcile = || reconcile_credential_traits(
            |kind| state.borrow()[kind as usize],
            |kind| {
                writes.borrow_mut().push(kind);
                state.borrow_mut()[kind as usize] = Some(true);
            },
        );
        assert_eq!(reconcile(), 3);
        assert_eq!(*writes.borrow(), [Autocorrection, SpellChecking, InlinePrediction]);
        assert_eq!(reconcile(), 0);
        assert_eq!(writes.borrow().len(), 3);

        state.borrow_mut()[ContentType as usize] = Some(false);
        assert_eq!(reconcile(), 1);
        assert_eq!(writes.borrow().last(), Some(&ContentType));
    }

    #[test]
    fn unsupported_prediction_and_grammar_do_not_invoke_their_setters() {
        use CredentialTrait::*;
        let writes = RefCell::new(Vec::new());
        assert_eq!(reconcile_credential_traits(
            |kind| match kind {
                ContentType | SpellChecking | SmartQuotes | SmartDashes | SmartInsertDelete => Some(true),
                Autocorrection => Some(false),
                InlinePrediction | GrammarChecking => None, // iOS 16 lacks both APIs.
            },
            |kind| writes.borrow_mut().push(kind),
        ), 1);
        assert_eq!(*writes.borrow(), [Autocorrection]);
    }
}

#[cfg(test)]
mod navigation_focus_tests {
    use super::complete_navigation_focus;
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };
    type Pending = Rc<RefCell<Vec<Box<dyn FnOnce()>>>>;

    #[test]
    fn visible_push_handoff_precedes_completion_but_hidden_and_interactive_wait() {
        for (visible, interactive) in [(true, false), (false, false), (true, true)] {
            let waiting: Rc<RefCell<Option<Box<dyn Fn(bool)>>>> = Rc::default();
            let queue = waiting.clone();
            let focused = Rc::new(Cell::new(false));
            let focus = focused.clone();
            super::coordinate_navigation_focus(visible, interactive,
                move |complete| *queue.borrow_mut() = Some(complete),
                move |cancelled| complete_navigation_focus(cancelled, true,
                    |_| panic!("visible delivery should be immediate"),
                    { let focus = focus.clone(); move || focus.set(true) }));
            if visible && !interactive {
                assert!(focused.get(), "handoff must happen before the push finishes");
                assert!(waiting.borrow().is_none());
            } else {
                assert!(!focused.get(), "hidden or interactive navigation must wait");
                let complete = waiting.borrow_mut().take().expect("transition completion");
                complete(interactive);
                assert_eq!(focused.get(), !interactive, "cancelled pop must not focus");
            }
        }
    }

    #[test]
    fn first_keyboard_focus_waits_until_after_completion_and_rechecks_route() {
        let queue: Pending = Rc::default();
        let deliveries = queue.clone();
        let allowed = Rc::new(Cell::new(true));
        let guard = allowed.clone();
        let focused = Rc::new(Cell::new(false));
        let focus = focused.clone();
        complete_navigation_focus(
            false,
            false,
            move |f| deliveries.borrow_mut().push(f),
            move || {
                if guard.get() {
                    focus.set(true);
                }
            },
        );
        assert!(
            !focused.get(),
            "initial focus must not run inside transition completion"
        );
        assert_eq!(queue.borrow().len(), 1);
        allowed.set(false); // Navigation/logout happened before the queued delivery.
        let callback = queue.borrow_mut().pop().unwrap();
        callback();
        assert!(!focused.get(), "stale route must not receive delayed focus");

        let queue: Pending = Rc::default();
        let deliveries = queue.clone();
        let focus = focused.clone();
        complete_navigation_focus(
            false,
            false,
            move |f| deliveries.borrow_mut().push(f),
            move || focus.set(true),
        );
        let callback = queue.borrow_mut().pop().unwrap();
        callback();
        assert!(
            focused.get(),
            "a valid request must receive focus after completion"
        );
    }

    #[test]
    fn visible_keyboard_handoff_is_immediate_and_cancelled_navigation_never_focuses() {
        let focused = Rc::new(Cell::new(0));
        let focus = focused.clone();
        complete_navigation_focus(
            false,
            true,
            |_| panic!("visible keyboard handoff must not be delayed"),
            move || focus.set(focus.get() + 1),
        );
        assert_eq!(focused.get(), 1);
        complete_navigation_focus(
            true,
            false,
            |_| panic!("cancelled navigation must not enqueue focus"),
            || panic!("cancelled navigation must not focus"),
        );
    }
}
