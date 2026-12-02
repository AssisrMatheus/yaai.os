//! Replay sample-library interactions without a renderer.
//! screen: docs/screens/sample-library.screen.md

use core::num::NonZeroUsize;
use yaai_sample_library::{Effect, Key, Language, Model, Msg, Region, ResultKind, Task};
use yaai_tea::Token;

/// Three visible rows in the smallest test viewport.
const ROWS: NonZeroUsize = NonZeroUsize::MIN.saturating_add(2);

/// Navigation keeps focus, selection and the materialisation window independent.
#[test]
fn six_button_focus_scrolls_only_when_it_crosses_the_viewport() {
    let mut screen = Model::new(10_000, ROWS, Language::English);
    for (focused, first) in [(1, 0), (2, 0), (3, 1)] {
        assert_eq!(screen.update(Msg::Remote(Key::Down)), None);
        let view = screen.view();
        assert_eq!(view.focused, Some(focused));
        assert_eq!(view.first, first);
        assert_eq!(view.selected, None);
    }
    assert_eq!(screen.view().materialised(), 0..5);
    assert_eq!(
        screen.update(Msg::ActivateItem(9_999)),
        Some(Effect::Save {
            request: Token::first(),
            item: 9_999
        })
    );
    assert_eq!(screen.view().materialised(), 9_996..10_000);
    assert_eq!(screen.update(Msg::Remote(Key::Down)), None);
    assert_eq!(screen.update(Msg::Resize(NonZeroUsize::MIN)), None);
    assert_eq!((screen.view().first, screen.view().end), (9_999, 10_000));
    assert_eq!(screen.update(Msg::Remote(Key::Back)), Some(Effect::Return));
}

/// Save, cancel, rollback and retry run through the same task action and guard against stale replies.
#[test]
fn cancelled_and_failed_saves_restore_the_last_confirmation() {
    let mut screen = Model::restore(10, ROWS, Language::English, Some(6), Some(4));
    let first = Token::first();
    assert_eq!(
        screen.update(Msg::Remote(Key::Ok)),
        Some(Effect::Save {
            request: first,
            item: 6
        })
    );
    assert_eq!(screen.view().selected, Some(6));
    assert_eq!(screen.view().task, Task::Pending);
    let pending = screen.view();
    assert_eq!(screen.update(Msg::ActivateItem(2)), None);
    assert_eq!(screen.view(), pending);
    assert_eq!(screen.update(Msg::Remote(Key::Right)), None);
    assert_eq!(screen.update(Msg::Remote(Key::Down)), None);
    assert_eq!(screen.view().region, Region::Task);
    assert_eq!(
        screen.update(Msg::Remote(Key::Ok)),
        Some(Effect::Cancel { request: first })
    );
    assert_eq!(screen.view().task, Task::Cancelling);
    assert_eq!(
        screen.update(Msg::Finished {
            request: first,
            outcome: ResultKind::Cancelled
        }),
        None
    );
    assert_eq!(screen.view().selected, Some(4));
    assert_eq!(screen.view().region, Region::Language);
    assert_eq!(screen.update(Msg::Remote(Key::Left)), None);
    let second = first.following();
    assert_eq!(
        screen.update(Msg::Remote(Key::Ok)),
        Some(Effect::Save {
            request: second,
            item: 6
        })
    );
    assert_eq!(
        screen.update(Msg::Finished {
            request: first,
            outcome: ResultKind::Saved
        }),
        None
    );
    assert_eq!(screen.view().task, Task::Pending);
    assert_eq!(
        screen.update(Msg::Finished {
            request: second,
            outcome: ResultKind::Failed
        }),
        None
    );
    assert_eq!(screen.view().task, Task::Failed);
    assert_eq!(screen.view().selected, Some(4));
    assert_eq!(screen.update(Msg::Remote(Key::Right)), None);
    assert_eq!(screen.update(Msg::Remote(Key::Down)), None);
    let third = second.following();
    assert_eq!(
        screen.update(Msg::Remote(Key::Ok)),
        Some(Effect::Save {
            request: third,
            item: 6
        })
    );
    assert_eq!(
        screen.update(Msg::Finished {
            request: third,
            outcome: ResultKind::Saved
        }),
        None
    );
    assert_eq!(screen.view().selected, Some(6));
    assert_eq!(screen.view().task, Task::Saved);
}

/// An empty collection still exposes language, Back and all three locale choices.
#[test]
fn interface_locale_cycles_and_broadcasts_without_resetting_the_screen() {
    let mut screen = Model::restore(0, ROWS, Language::English, Some(99), Some(2));
    assert_eq!(screen.view().materialised(), 0..0);
    assert_eq!(screen.view().focused, None);
    assert_eq!(screen.view().region, Region::Language);
    assert_eq!(screen.update(Msg::ActivateItem(0)), None);
    for language in [
        Language::FrenchCanada,
        Language::PortugueseBrazil,
        Language::English,
    ] {
        assert_eq!(
            screen.update(Msg::Remote(Key::Ok)),
            Some(Effect::SetLanguage(language))
        );
        assert_eq!(screen.view().locale, language);
    }
    assert_eq!(
        screen.update(Msg::LanguageChanged(Language::PortugueseBrazil)),
        None
    );
    assert_eq!(screen.view().locale, Language::PortugueseBrazil);
    assert_eq!(screen.update(Msg::Remote(Key::Back)), Some(Effect::Return));
}

/// Updating focus and projecting the corresponding virtual window allocates no heap memory.
#[test]
fn repeated_focus_updates_and_projection_have_zero_heap_allocations() {
    let mut screen = Model::new(10_000, ROWS, Language::English);
    let measured = allocation_counter::measure(|| {
        for _ in 0..1_000 {
            assert_eq!(screen.update(Msg::Remote(Key::Down)), None);
            let _ = core::hint::black_box(screen.view());
        }
    });
    assert_eq!(measured.count_total, 0);
    assert_eq!(screen.view().focused, Some(1_000));
}

/// A live hosted model keeps its result address after Back and can switch locale during a save.
#[test]
fn pending_work_keeps_language_task_and_back_reachable_from_the_remote() {
    let mut hosted = Model::new(10_000, ROWS, Language::English);
    let request = Token::first();
    assert_eq!(
        hosted.update(Msg::Remote(Key::Ok)),
        Some(Effect::Save { request, item: 0 })
    );
    assert_eq!(hosted.update(Msg::Remote(Key::Right)), None);
    assert_eq!(hosted.view().region, Region::Language);
    assert_eq!(
        hosted.update(Msg::Remote(Key::Ok)),
        Some(Effect::SetLanguage(Language::FrenchCanada))
    );
    assert_eq!(hosted.update(Msg::Remote(Key::Down)), None);
    assert_eq!(hosted.view().region, Region::Task);
    assert_eq!(hosted.view().task, Task::Pending);
    assert_eq!(hosted.update(Msg::Remote(Key::Back)), Some(Effect::Return));
    assert_eq!(
        hosted.update(Msg::Finished {
            request,
            outcome: ResultKind::Saved
        }),
        None
    );
    assert_eq!(
        (hosted.view().task, hosted.view().locale),
        (Task::Saved, Language::FrenchCanada)
    );
}
