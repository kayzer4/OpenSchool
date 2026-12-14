//! Unit tests for AutoFill trait reconciliation and navigation focus timing.

use super::*;

#[cfg(test)]
mod credential_trait_tests {
    use super::{CredentialTrait, reconcile_credential_traits};
    use std::cell::RefCell;

    #[test]
    fn repairs_smart_formatting_alongside_intact_credential_traits() {
        let writes = RefCell::new(Vec::new());
        let repaired = reconcile_credential_traits(
            |kind| match kind {
                CredentialTrait::ContentType
                | CredentialTrait::Autocorrection
                | CredentialTrait::SpellChecking
                | CredentialTrait::InlinePrediction
                | CredentialTrait::GrammarChecking => Some(true),
                _ => Some(false),
            },
            |kind| writes.borrow_mut().push(format!("{kind:?}")),
        );
        assert_eq!(
            repaired, 3,
            "all smart formatting must be disabled on layout changes"
        );
        assert_eq!(
            *writes.borrow(),
            ["SmartQuotes", "SmartDashes", "SmartInsertDelete"]
        );
    }

    #[test]
    fn repairs_supported_grammar_checking_without_touching_other_traits() {
        use CredentialTrait::*;
        let writes = RefCell::new(Vec::new());
        let repaired = reconcile_credential_traits(
            |kind| match kind {
                ContentType | Autocorrection | SpellChecking | InlinePrediction | SmartQuotes
                | SmartDashes | SmartInsertDelete => Some(true),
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
            assert_eq!(
                reconcile_credential_traits(
                    |_| Some(true),
                    |_| panic!("an intact credential session must receive no setters"),
                ),
                0
            );
        }
    }

    #[test]
    fn repairs_only_drifted_traits_and_is_idle_on_the_next_input_mode_event() {
        use CredentialTrait::*;
        let state = RefCell::new([
            Some(true),
            Some(false),
            Some(false),
            Some(false),
            Some(true),
            Some(true),
            Some(true),
            Some(true),
        ]);
        let writes = RefCell::new(Vec::new());
        let reconcile = || {
            reconcile_credential_traits(
                |kind| state.borrow()[kind as usize],
                |kind| {
                    writes.borrow_mut().push(kind);
                    state.borrow_mut()[kind as usize] = Some(true);
                },
            )
        };
        assert_eq!(reconcile(), 3);
        assert_eq!(
            *writes.borrow(),
            [Autocorrection, SpellChecking, InlinePrediction]
        );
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
        assert_eq!(
            reconcile_credential_traits(
                |kind| match kind {
                    ContentType | SpellChecking | SmartQuotes | SmartDashes | SmartInsertDelete =>
                        Some(true),
                    Autocorrection => Some(false),
                    InlinePrediction | GrammarChecking => None, // iOS 16 lacks both APIs.
                },
                |kind| writes.borrow_mut().push(kind),
            ),
            1
        );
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
    type TransitionCompletion = Rc<RefCell<Option<Box<dyn Fn(bool)>>>>;

    #[test]
    fn visible_push_handoff_precedes_completion_but_hidden_and_interactive_wait() {
        for (visible, interactive) in [(true, false), (false, false), (true, true)] {
            let waiting: TransitionCompletion = Rc::default();
            let queue = waiting.clone();
            let focused = Rc::new(Cell::new(false));
            let focus = focused.clone();
            super::coordinate_navigation_focus(
                visible,
                interactive,
                move |complete| *queue.borrow_mut() = Some(complete),
                move |cancelled| {
                    complete_navigation_focus(
                        cancelled,
                        true,
                        |_| panic!("visible delivery should be immediate"),
                        {
                            let focus = focus.clone();
                            move || focus.set(true)
                        },
                    )
                },
            );
            if visible && !interactive {
                assert!(
                    focused.get(),
                    "handoff must happen before the push finishes"
                );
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
