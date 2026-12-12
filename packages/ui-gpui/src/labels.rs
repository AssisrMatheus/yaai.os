//! Localised strings for the GPUI window.
//! spec: docs/specs/message-catalogue.spec.md

use gpui::SharedString;
use vision_components::Mode;
use yaai_i18n::{Formatters, Locale, Message, RenderError};
use yaai_sample_library::{Language, Task};

/// Catalogue locale for the environment message.
pub(super) const fn locale(language: Language) -> Locale {
    match language {
        Language::English => Locale::En,
        Language::FrenchCanada => Locale::FrCa,
        Language::PortugueseBrazil => Locale::PtBr,
    }
}

/// Route titles available to the shell and its native window.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Page {
    /// Component gallery.
    Gallery,
    /// Registered library.
    Library,
    /// Theme home.
    Home,
}

/// Both titles for one route in one locale.
pub(super) struct Titles {
    /// Heading drawn by the theme.
    pub(super) page: SharedString,
    /// Full title exposed by the native window.
    pub(super) window: SharedString,
}

/// The actual labels for a theme's settings and home.
pub(super) struct ThemeLabels {
    /// Display and native window titles.
    home: Titles,
    /// Full setting for translucent panels.
    glass: SharedString,
    /// Full setting for solid panels.
    opaque: SharedString,
}

impl ThemeLabels {
    /// Select the preformatted setting matching the active mode.
    pub(super) fn mode(&self, mode: Mode) -> SharedString {
        match mode {
            Mode::Glass => &self.glass,
            Mode::Opaque => &self.opaque,
        }
        .clone()
    }
}

/// All static shell labels, validated and formatted once for one locale.
pub(super) struct Strings {
    /// Active catalogue locale.
    pub(super) locale: Locale,
    /// Generic title for an unavailable item name.
    pub(super) item_title: SharedString,
    /// Return action.
    pub(super) back: SharedString,
    /// Cancellation action.
    pub(super) cancel: SharedString,
    /// Retry action.
    pub(super) retry: SharedString,
    /// Full language setting including the locale autonym.
    pub(super) language_setting: SharedString,
    /// Gallery fixture name.
    pub(super) gallery_long_name: SharedString,
    /// Title pair for the component gallery.
    gallery: Titles,
    /// Title pair for the contributed screen.
    library: Titles,
    /// Vision labels in this locale.
    pub(super) vision: ThemeLabels,
    /// Translated task states in the order destructured by `status`.
    statuses: [SharedString; 6],
}

/// Bind a locale and the ICU formatter while warming the cache.
struct Localiser<'a> {
    /// Target locale.
    locale: Locale,
    /// Formatter cache.
    formats: &'a mut Formatters,
}

impl Localiser<'_> {
    /// Format the complete typed message and share the result across views.
    fn text(&mut self, key: Message<'_>) -> Result<SharedString, RenderError> {
        Ok(key.render(self.locale, self.formats)?.into())
    }
    /// Cache the route heading and its complete OS window title.
    fn titles(&mut self, key: Message<'_>, app: &str) -> Result<Titles, RenderError> {
        let page = self.text(key)?;
        let window = self.text(Message::CoreWindowTitle { app, page: &page })?;
        Ok(Titles { page, window })
    }
    /// Resolve a theme's own catalogue first, then pass the names into the shell's sentences.
    fn theme(&mut self, app: &str) -> Result<ThemeLabels, RenderError> {
        let glass = self.text(Message::VisionGlass)?;
        let opaque = self.text(Message::VisionOpaque)?;
        Ok(ThemeLabels {
            home: self.titles(Message::VisionName, app)?,
            glass: self.text(Message::CoreModeSetting { name: &glass })?,
            opaque: self.text(Message::CoreModeSetting { name: &opaque })?,
        })
    }
}

impl Strings {
    /// Validate the arguments and preformat every finite shell label at startup.
    pub(super) fn new(locale: Locale, formats: &mut Formatters) -> Result<Self, RenderError> {
        let mut render = Localiser { locale, formats };
        let app = render.text(Message::CoreAppName)?;
        let name = render.text(locale.name_message())?;
        let mut status = |status| render.text(Message::SampleStatus { status });
        let statuses = [
            status("idle")?,
            status("pending")?,
            status("cancelling")?,
            status("failed")?,
            status("cancelled")?,
            status("saved")?,
        ];
        Ok(Self {
            locale,
            statuses,
            item_title: render.text(Message::SampleTitle)?,
            back: render.text(Message::CoreBack)?,
            cancel: render.text(Message::CoreCancel)?,
            retry: render.text(Message::CoreRetry)?,
            gallery_long_name: render.text(Message::SampleGalleryLongName)?,
            language_setting: render.text(Message::SampleLanguageSetting { name: &name })?,
            gallery: render.titles(Message::CoreGallery, &app)?,
            library: render.titles(Message::SampleLibrary, &app)?,
            vision: render.theme(&app)?,
        })
    }
    /// Look up a title pair by its exhaustive route type.
    pub(super) fn titles(&self, page: Page) -> &Titles {
        match page {
            Page::Gallery => &self.gallery,
            Page::Library => &self.library,
            Page::Home => &self.vision.home,
        }
    }
    /// Borrow the translated branch for the exact current task state.
    pub(super) fn status(&self, task: Task) -> &SharedString {
        let [idle, pending, cancelling, failed, cancelled, saved] = &self.statuses;
        match task {
            Task::Idle => idle,
            Task::Pending => pending,
            Task::Cancelling => cancelling,
            Task::Failed => failed,
            Task::Cancelled => cancelled,
            Task::Saved => saved,
        }
    }
}
