//! The shipped catalogue through the public interface, in every declared locale.
//! spec: docs/specs/message-catalogue.spec.md#rules
#[path = "../examples/support/mod.rs"]
mod support;

use icu_calendar::{Date, Iso};
use yaai_i18n::{Bundle, Formatters, Locale, Message, Negotiation, Owner, negotiate};

/// Keys whose text is intentionally the same as English in a locale: names, and true cognates.
const COGNATES: &[(Locale, &str)] = &[
    (Locale::FrCa, "core.dusk-filaments"),
    (Locale::FrCa, "core.dusk-dusk"),
    (Locale::FrCa, "core.dusk-palette"),
    (Locale::FrCa, "core.dusk-rotation"),
    (Locale::FrCa, "core.dusk-zoom"),
    (Locale::FrCa, "core.dusk-dunes"),
    (Locale::FrCa, "core.dusk-fresnel"),
    (Locale::FrCa, "core.dusk-aberration"),
    (Locale::FrCa, "core.dusk-saturation"),
    (Locale::PtBr, "core.dusk-dusk"),
    (Locale::PtBr, "core.dusk-zoom"),
    (Locale::PtBr, "core.dusk-fresnel"),
    (Locale::PtBr, "core.dusk-eclipse"),
    (Locale::FrCa, "you-tube.resolution"),
    (Locale::PtBr, "you-tube.resolution"),
    (Locale::FrCa, "you-tube.resolution-check"),
    (Locale::PtBr, "you-tube.resolution-check"),
    (Locale::FrCa, "tv.avatar"),
    (Locale::FrCa, "tv.brand"),
    (Locale::FrCa, "tv.color-blue"),
    (Locale::FrCa, "tv.color-lime"),
    (Locale::FrCa, "tv.color-orange"),
    (Locale::FrCa, "tv.color-violet"),
    (Locale::FrCa, "tv.dearrow"),
    (Locale::FrCa, "tv.file-version"),
    (Locale::FrCa, "tv.jellyfin"),
    (Locale::FrCa, "tv.liquid-glass"),
    (Locale::FrCa, "tv.lyric-gap"),
    (Locale::FrCa, "tv.mono"),
    (Locale::FrCa, "tv.plex"),
    (Locale::FrCa, "tv.source-m3u"),
    (Locale::FrCa, "tv.source-xtream"),
    (Locale::FrCa, "tv.rate-label"),
    (Locale::FrCa, "tv.resolution"),
    (Locale::FrCa, "tv.saver-minutes"),
    (Locale::FrCa, "tv.setting-summary"),
    (Locale::FrCa, "tv.sponsorblock"),
    (Locale::FrCa, "tv.time-pair"),
    (Locale::FrCa, "tv.time-with-skips"),
    (Locale::FrCa, "tv.track-audio"),
    (Locale::FrCa, "tv.live-guide"),
    (Locale::FrCa, "tv.streams-twitch"),
    (Locale::FrCa, "tv.youtube"),
    (Locale::PtBr, "tv.apps"),
    (Locale::PtBr, "tv.live-tv"),
    (Locale::PtBr, "tv.avatar"),
    (Locale::PtBr, "tv.brand"),
    (Locale::PtBr, "tv.color-coral"),
    (Locale::PtBr, "tv.dearrow"),
    (Locale::PtBr, "tv.jellyfin"),
    (Locale::PtBr, "tv.liquid-glass"),
    (Locale::PtBr, "tv.lyric-gap"),
    (Locale::PtBr, "tv.mono"),
    (Locale::PtBr, "tv.plex"),
    (Locale::PtBr, "tv.source-m3u"),
    (Locale::PtBr, "tv.source-xtream"),
    (Locale::PtBr, "tv.rate-label"),
    (Locale::PtBr, "tv.resolution"),
    (Locale::PtBr, "tv.saver-minutes"),
    (Locale::PtBr, "tv.setting-summary"),
    (Locale::PtBr, "tv.sponsorblock"),
    (Locale::PtBr, "tv.time-pair"),
    (Locale::PtBr, "tv.time-with-skips"),
    (Locale::PtBr, "tv.streams-twitch"),
    (Locale::PtBr, "tv.youtube"),
    (Locale::PtBr, "tv.yt-playlists"),
    (Locale::FrCa, "you-tube.timeline"),
    (Locale::PtBr, "you-tube.timeline"),
    (Locale::PtBr, "you-tube.volume-value"),
    (Locale::FrCa, "core.app-name"),
    (Locale::PtBr, "core.app-name"),
    (Locale::FrCa, "core.language-name"),
    (Locale::PtBr, "core.language-name"),
    (Locale::FrCa, "core.mode"),
    (Locale::FrCa, "core.window-title"),
    (Locale::PtBr, "core.window-title"),
    (Locale::FrCa, "vision.name"),
    (Locale::FrCa, "vision.opaque"),
    (Locale::PtBr, "vision.name"),
    (Locale::FrCa, "sample.actions"),
    (Locale::PtBr, "tv.find-kind-podcast"),
];

/// The sample date, built inside each test so a bad date fails that test.
macro_rules! due {
    () => {
        Date::try_new_iso(2026, 12, 1).expect("a valid ISO date")
    };
}

/// Renders `message` in `locale` with a fresh cache; a failure becomes text no assertion expects.
fn text(message: Message<'_>, locale: Locale) -> String {
    message
        .render(locale, &mut Formatters::new())
        .unwrap_or_else(|error| format!("<render failed: {error}>"))
}

/// Parameter-free shader inspector labels.
const DUSK: &[Message<'static>] = &[
    Message::CoreDuskAberration,
    Message::CoreDuskBend,
    Message::CoreDuskBlackPoint,
    Message::CoreDuskBloom,
    Message::CoreDuskSpeed,
    Message::CoreDuskSwirl,
    Message::CoreDuskRevolution,
    Message::CoreDuskPan,
    Message::CoreDuskZoomRate,
    Message::CoreDuskRoll,
    Message::CoreDuskBending,
    Message::CoreDuskCurrent,
    Message::CoreDuskIllumination,
    Message::CoreDuskNebula,
    Message::CoreDuskCloudScale,
    Message::CoreDuskFilaments,
    Message::CoreDuskBlue,
    Message::CoreDuskCamera,
    Message::CoreDuskContrast,
    Message::CoreDuskDunes,
    Message::CoreDuskDusk,
    Message::CoreDuskDust,
    Message::CoreDuskEclipse,
    Message::CoreDuskExposure,
    Message::CoreDuskFacets,
    Message::CoreDuskFilmGrain,
    Message::CoreDuskFinish,
    Message::CoreDuskFlares,
    Message::CoreDuskFlow,
    Message::CoreDuskFresnel,
    Message::CoreDuskGrainSize,
    Message::CoreDuskGreen,
    Message::CoreDuskLensDistortion,
    Message::CoreDuskLight,
    Message::CoreDuskMotion,
    Message::CoreDuskOrbit,
    Message::CoreDuskPalette,
    Message::CoreDuskRed,
    Message::CoreDuskRegenerate,
    Message::CoreDuskRenderFailed,
    Message::CoreDuskRibbon,
    Message::CoreDuskRotation,
    Message::CoreDuskSaturation,
    Message::CoreDuskScatter,
    Message::CoreDuskShape,
    Message::CoreDuskSphere,
    Message::CoreDuskStars,
    Message::CoreDuskVignette,
    Message::CoreDuskWarmth,
    Message::CoreDuskWhirl,
    Message::CoreDuskZoom,
];

/// One value of every key, with sample arguments and `due` as the date.
fn every_message(due: Date<Iso>) -> Vec<Message<'static>> {
    let mut messages = vec![
        Message::CoreAppName,
        Message::CoreBack,
        Message::CoreCancel,
        Message::CoreGallery,
        Locale::FrCa.name_message(),
        Message::CoreMode,
        Message::CoreModeSetting { name: "Glass" },
        Message::CoreRetry,
        Message::CoreSelected,
        Message::CoreTheme,
        Message::CoreThemeSetting { name: "Vision" },
        Message::CoreWindowTitle {
            app: "yaai.os",
            page: "Vision",
        },
        Message::SampleActions,
        Message::SampleGalleryLongName,
        Message::SampleInterfaceLanguage,
        Message::SampleItemName { number: 7 },
        Message::SampleLanguageSetting { name: "English" },
        Message::SampleLibrary,
        Message::SampleLibrarySize { size: 1_234 },
        Message::SampleSampleLibrary,
        Message::SampleStatus { status: "pending" },
        Message::SampleTask,
        Message::SampleTaskCount { count: 3 },
        Message::SampleTaskDue { due },
        Message::SampleTaskRank { rank: 2 },
        Message::SampleTaskTitle { title: "Rescan" },
        Message::SampleTitle,
        Message::VisionGlass,
        Message::VisionName,
        Message::VisionOpaque,
        Message::YouTubeAccountFailed,
        Message::YouTubeAuthorizing,
        Message::YouTubeCode {
            url: "test",
            code: "test",
        },
        Message::YouTubeCollection { collection: "home" },
        Message::YouTubeCollectionTitle { collection: "home" },
        Message::YouTubeCollections,
        Message::YouTubeComment {
            author: "test",
            text: "test",
        },
        Message::YouTubeComments,
        Message::YouTubeCommentsDisabled,
        Message::YouTubeCommentsEmpty,
        Message::YouTubeCommentsLoading,
        Message::YouTubeCommentsVideo { title: "test" },
        Message::YouTubeConfiguration,
        Message::YouTubeDenied,
        Message::YouTubeDislike,
        Message::YouTubeDislikeVideo { title: "test" },
        Message::YouTubeEmpty { collection: "home" },
        Message::YouTubeExpired,
        Message::YouTubeFailed,
        Message::YouTubeHomeTitle,
        Message::YouTubeLike,
        Message::YouTubeLikeVideo { title: "test" },
        Message::YouTubeLoading { collection: "home" },
        Message::YouTubeMore,
        Message::YouTubeMoreComments,
        Message::YouTubeOpenVerification,
        Message::YouTubePause,
        Message::YouTubePlay,
        Message::YouTubePlayVideo { title: "test" },
        Message::YouTubePlaybackFailed,
        Message::YouTubePlaying,
        Message::YouTubeQuality,
        Message::YouTubeQualityValue { resolution: "720" },
        Message::YouTubeResolution { resolution: "720" },
        Message::YouTubeResolutionCheck,
        Message::YouTubeRetry,
        Message::YouTubeSeek,
        Message::YouTubeService {
            service: "dearrow",
            state: "on",
        },
        Message::YouTubeServices,
        Message::YouTubeSignIn,
        Message::YouTubeSignOut,
        Message::YouTubeTimeline {
            elapsed: "0:10",
            duration: "1:00",
        },
        Message::YouTubeTitle,
        Message::YouTubeVolumeDown,
        Message::YouTubeVolumeUp,
        Message::YouTubeVolumeValue { value: "75" },
        Message::YouTubeWatchLater,
        Message::YouTubeWatchLaterVideo { title: "test" },
        Message::YouTubeWriteFailed,
    ];
    messages.extend_from_slice(DUSK);
    messages.extend_from_slice(support::TV);
    messages.sort_by_key(Message::key);
    messages
}

#[test]
fn the_test_sample_covers_every_key() {
    let keys: Vec<&str> = every_message(due!()).iter().map(Message::key).collect();
    assert_eq!(
        keys,
        Message::KEYS,
        "coverage: add the new key to every_message in tests/catalogue.rs"
    );
}

#[test]
fn every_key_renders_non_empty_in_every_declared_locale() {
    for locale in Locale::ALL {
        for message in every_message(due!()) {
            assert!(
                !text(message, locale).trim().is_empty(),
                "render: {} in {} is empty; check messages/",
                message.key(),
                locale.tag()
            );
        }
    }
}

#[test]
fn no_label_is_left_in_english_unless_it_is_a_listed_cognate() {
    for locale in Locale::ALL
        .into_iter()
        .filter(|locale| *locale != Locale::DEFAULT)
    {
        for message in every_message(due!()) {
            let same = text(message, locale) == text(message, Locale::DEFAULT);
            let listed = COGNATES.contains(&(locale, message.key()));
            assert_eq!(
                same,
                listed,
                "untranslated: {} in {} {} English; translate it or update COGNATES",
                message.key(),
                locale.tag(),
                if same {
                    "equals"
                } else {
                    "differs from, yet is listed as equal to,"
                }
            );
        }
    }
}

#[test]
fn every_key_belongs_to_its_declared_bundle() {
    for message in every_message(due!()) {
        let prefix = message.key().split('.').next();
        assert_eq!(
            prefix,
            Some(message.bundle().name()),
            "bundle: {}",
            message.key()
        );
    }
    let owners: Vec<(Bundle, Owner)> = Bundle::ALL
        .iter()
        .map(|bundle| (*bundle, bundle.owner()))
        .collect();
    assert_eq!(
        owners,
        [
            (Bundle::Core, Owner::Host),
            (Bundle::Sample, Owner::Plugin),
            (Bundle::Tv, Owner::Host),
            (Bundle::Vision, Owner::Theme),
            (Bundle::YouTube, Owner::Host),
        ]
    );
}

#[test]
fn the_requested_labels_are_translated() {
    let all = |message| Locale::ALL.map(|locale| text(message, locale));
    assert_eq!(
        all(Message::SampleLibrary),
        ["Library", "Bibliothèque", "Biblioteca"]
    );
    assert_eq!(
        all(Message::SampleInterfaceLanguage),
        [
            "Interface language",
            "Langue de l’interface",
            "Idioma da interface"
        ]
    );
    assert_eq!(
        all(Message::SampleItemName { number: 7 }),
        ["Title 7", "Titre 7", "Título 7"]
    );
    assert_eq!(all(Message::CoreCancel), ["Cancel", "Annuler", "Cancelar"]);
    assert_eq!(
        all(Message::CoreRetry),
        ["Retry", "Réessayer", "Tentar novamente"]
    );
    assert_eq!(all(Message::CoreBack), ["Back", "Retour", "Voltar"]);
    assert_eq!(
        all(Message::CoreSelected),
        ["Selected", "Sélectionné", "Selecionado"]
    );
    assert_eq!(all(Message::VisionOpaque), ["Opaque", "Opaque", "Opaco"]);
    assert_eq!(all(Message::VisionGlass), ["Glass", "Verre", "Vidro"]);
}

#[test]
fn a_language_setting_shows_its_label_and_the_current_language_in_that_language() {
    let shown = |locale| {
        (
            text(Message::SampleInterfaceLanguage, locale),
            text(locale.name_message(), locale),
        )
    };
    assert_eq!(
        shown(Locale::En),
        ("Interface language".to_owned(), "English".to_owned())
    );
    assert_eq!(
        shown(Locale::FrCa),
        (
            "Langue de l’interface".to_owned(),
            "Français (Canada)".to_owned()
        )
    );
    assert_eq!(
        shown(Locale::PtBr),
        (
            "Idioma da interface".to_owned(),
            "Português (Brasil)".to_owned()
        )
    );
}

#[test]
fn ok_cycles_through_the_three_locales_and_each_renders() {
    let mut formatters = Formatters::new();
    let mut locale = Locale::DEFAULT;
    let mut visited = Vec::new();
    for _ in Locale::ALL {
        locale = locale.next();
        let label = Message::SampleInterfaceLanguage.render(locale, &mut formatters);
        assert!(label.is_ok(), "cycle: {} does not render", locale.tag());
        visited.push(locale);
    }
    assert_eq!(visited, [Locale::FrCa, Locale::PtBr, Locale::En]);
}

#[test]
fn every_task_state_has_a_name_in_every_locale() {
    let states = [
        "idle",
        "pending",
        "cancelling",
        "failed",
        "cancelled",
        "saved",
    ];
    for locale in Locale::ALL {
        let unknown = text(
            Message::SampleStatus {
                status: "unheard-of",
            },
            locale,
        );
        for status in states {
            let name = text(Message::SampleStatus { status }, locale);
            assert_ne!(
                name,
                unknown,
                "status: {status} has no name in {}",
                locale.tag()
            );
        }
    }
    assert_eq!(
        text(Message::SampleStatus { status: "saved" }, Locale::PtBr),
        "Salvo"
    );
}

#[test]
fn plural_prefers_an_exact_case_then_the_locale_category() {
    let count = |count, locale| text(Message::SampleTaskCount { count }, locale);
    assert_eq!(count(0, Locale::En), "No tasks");
    assert_eq!(count(1, Locale::En), "1 task");
    assert_eq!(count(2, Locale::En), "2 tasks");
    assert_eq!(count(0, Locale::FrCa), "Aucune tâche");
    assert_eq!(count(1, Locale::FrCa), "1 tâche");
    assert_eq!(count(2, Locale::PtBr), "2 tarefas");
    assert_eq!(count(1_000, Locale::En), "1,000 tasks");
}

#[test]
fn selectordinal_uses_the_ordinal_rules_of_the_locale() {
    let rank = |rank, locale| text(Message::SampleTaskRank { rank }, locale);
    assert_eq!(rank(1, Locale::En), "1st in the queue");
    assert_eq!(rank(2, Locale::En), "2nd in the queue");
    assert_eq!(rank(3, Locale::En), "3rd in the queue");
    assert_eq!(rank(11, Locale::En), "11th in the queue");
    assert_eq!(rank(1, Locale::FrCa), "1re dans la file");
    assert_eq!(rank(2, Locale::FrCa), "2e dans la file");
    assert_eq!(rank(2, Locale::PtBr), "2ª na fila");
}

#[test]
fn numbers_and_dates_use_the_locale_conventions() {
    let size = |locale| text(Message::SampleLibrarySize { size: 1_234 }, locale);
    assert_eq!(size(Locale::En), "1,234 items in the library");
    assert_eq!(size(Locale::PtBr), "1.234 itens na biblioteca");
    let due = Date::try_new_iso(2026, 12, 1).expect("a valid ISO date");
    let due = |locale| text(Message::SampleTaskDue { due }, locale);
    assert_eq!(due(Locale::En), "Due December 1, 2026");
    assert_eq!(due(Locale::FrCa), "Échéance\u{a0}: 1 décembre 2026");
    assert_eq!(due(Locale::PtBr), "Prazo: 1 de dezembro de 2026");
}

#[test]
fn text_arguments_are_inserted_verbatim() {
    assert_eq!(
        text(
            Message::SampleTaskTitle {
                title: "<b>Rescan</b>"
            },
            Locale::En
        ),
        "Task: <b>Rescan</b>"
    );
}

#[test]
fn one_cache_serves_every_locale() {
    let mut formatters = Formatters::new();
    let mut render = |locale| {
        Message::SampleTaskCount { count: 2 }
            .render(locale, &mut formatters)
            .ok()
    };
    assert_eq!(render(Locale::En).as_deref(), Some("2 tasks"));
    assert_eq!(render(Locale::FrCa).as_deref(), Some("2 tâches"));
    assert_eq!(render(Locale::PtBr).as_deref(), Some("2 tarefas"));
    assert_eq!(render(Locale::En).as_deref(), Some("2 tasks"));
}

#[test]
fn the_locale_list_is_declared_once_with_english_first() {
    assert_eq!(Locale::ALL, [Locale::En, Locale::FrCa, Locale::PtBr]);
    assert_eq!(Locale::DEFAULT, Locale::En);
    assert_eq!(Locale::ALL.map(Locale::tag), ["en", "fr-CA", "pt-BR"]);
}

#[test]
fn negotiation_matches_region_then_language_and_falls_back_to_english_only_when_undeclared() {
    assert_eq!(negotiate("fr-CA"), Ok(Negotiation::Declared(Locale::FrCa)));
    assert_eq!(negotiate("fr-FR"), Ok(Negotiation::Declared(Locale::FrCa)));
    assert_eq!(negotiate("fr"), Ok(Negotiation::Declared(Locale::FrCa)));
    assert_eq!(negotiate("pt-PT"), Ok(Negotiation::Declared(Locale::PtBr)));
    assert_eq!(
        negotiate(" PT-br "),
        Ok(Negotiation::Declared(Locale::PtBr))
    );
    assert_eq!(negotiate("en-GB"), Ok(Negotiation::Declared(Locale::En)));
    assert_eq!(negotiate("de-DE"), Ok(Negotiation::Undeclared(Locale::En)));
    assert_eq!(
        negotiate("ja").map(Negotiation::locale),
        Ok(Locale::DEFAULT)
    );
}

#[test]
fn negotiation_rejects_a_malformed_tag() {
    for tag in ["", "12", "fr_", "not a tag"] {
        assert!(
            negotiate(tag).is_err(),
            "negotiate: {tag:?} is accepted but is not BCP 47"
        );
    }
}
