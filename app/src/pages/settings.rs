//! Settings page: language, text size, theme and details. Everything applies as soon as it is chosen.

use super::{Cc, Page, PageView, msg};
use crate::request::Environment;
use crate::ui::{Control, Vc, beside, choices, enlarged, fact, frame, group_header, paragraph, scale, small};
use cleaner_core::preferences::{Language, Preferences, TEXT_SIZES, Theme};
use cleaner_i18n::tr;
use windows_reactor::*;

/// Position chosen in each list. The first one is always that of Windows.
#[derive(Clone, Copy)]
pub enum Action {
    Language(Option<usize>),
    TextSize(Option<usize>),
    Theme(Option<usize>),
    Details(bool),
}

#[derive(Default)]
pub struct SettingsPage;

fn position<T: PartialEq>(all: &[T], chosen: Option<T>) -> usize {
    chosen.and_then(|c| all.iter().position(|x| *x == c)).map_or(0, |i| i + 1)
}

fn at<T: Copy>(all: &[T], i: usize) -> Option<T> {
    i.checked_sub(1).and_then(|i| all.get(i)).copied()
}

fn choice(
    id: &'static str,
    name: &str,
    options: Vec<String>,
    selected: usize,
    e: &Environment,
    cx: &Vc,
    action: fn(Option<usize>) -> Action,
) -> View {
    let list = ComboBox::new()
        .automation_id(id)
        .automation_name(name)
        .items_source(options)
        .selected_index(selected)
        .min_width((180.0 * scale()).min(260.0))
        .on_selection_changed(cx.callback(move |i| msg::<SettingsPage>(action(i))));
    // It is created again when it changes the text, and it must not lose the keyboard.
    choices(if e.last_choice == Some(id) { list.element_ref(&e.focus) } else { list })
}

fn setting(key: &'static str, detail: &str, control: View, below: Vec<View>, e: &Environment) -> KeyedView {
    let text = StackPanel::new().children((paragraph(tr!(key)), small(detail)));
    let mut content = vec![beside(text, Some(control), e.layout().stacked())];
    content.extend(below);
    keyed(key, frame(StackPanel::new().spacing(12.0).children(content)))
}

const LANGUAGE: &str = "language";
const TEXT_SIZE: &str = "text-size";
const THEME: &str = "theme";

impl Page for SettingsPage {
    type Action = Action;

    fn page_views(&self) -> Vec<PageView> {
        vec![PageView {
            key: "settings",
            title: "settings.title",
            description: "settings.description",
            glyph: "\u{E713}",
            at_the_end: true,
            ..Default::default()
        }]
    }

    fn update(&mut self, action: Action, e: &mut Environment, _: &Cc) {
        let mut p = e.preferences();
        // A list may report "nothing chosen" while its texts are being replaced.
        match action {
            Action::Language(Some(i)) => {
                p.language = at(&Language::ALL, i);
                e.last_choice = Some(LANGUAGE);
            }
            Action::TextSize(Some(i)) => {
                p.text_size = TEXT_SIZES.get(i).copied().unwrap_or(TEXT_SIZES[0]);
                e.last_choice = Some(TEXT_SIZE);
            }
            Action::Theme(Some(i)) => {
                p.theme = at(&Theme::ALL, i);
                e.last_choice = Some(THEME);
            }
            Action::Details(on) => p.always_show_details = on,
            _ => return,
        }
        e.choose(p);
    }

    fn buttons(&self, _: &str, _: &Environment, _: &Vc) -> Vec<Control> {
        Vec::new()
    }

    fn list(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        let Preferences { language, theme, text_size, always_show_details, .. } = e.preferences();
        let windows = || tr!("settings.useWindows").to_string();
        // Each language in its own words, so that it can be found from any other.
        let languages = vec![windows(), "Español".into(), "English".into()];
        let themes = vec![windows(), tr!("settings.light").into(), tr!("settings.dark").into()];
        let sizes = TEXT_SIZES.iter().map(|s| tr!("settings.percent", value = s)).collect();
        let size = TEXT_SIZES.iter().position(|s| *s == text_size).unwrap_or_default();
        let sample =
            StackPanel::new().children((paragraph(tr!("settings.sample")), small(tr!("settings.sampleSmall"))));
        let details = enlarged(None, || {
            ToggleSwitch::new()
                .min_width(0.0)
                .automation_name(tr!("settings.details"))
                .is_on(always_show_details)
                .on_content(paragraph(tr!("settings.on")))
                .off_content(paragraph(tr!("settings.off")))
                .on_toggled(cx.callback(|on: bool| msg::<Self>(Action::Details(on))))
                .into()
        });
        let mut list = vec![keyed("gap", Border::new().height(8.0))];
        for (key, detail, control, below) in [
            (
                "settings.language",
                tr!("settings.languageDetail"),
                choice(
                    LANGUAGE,
                    tr!("settings.language"),
                    languages,
                    position(&Language::ALL, language),
                    e,
                    cx,
                    Action::Language,
                ),
                Vec::new(),
            ),
            (
                "settings.textSize",
                tr!("settings.textSizeDetail"),
                choice(TEXT_SIZE, tr!("settings.textSize"), sizes, size, e, cx, Action::TextSize),
                vec![sample.into()],
            ),
            (
                "settings.theme",
                tr!("settings.themeDetail"),
                choice(THEME, tr!("settings.theme"), themes, position(&Theme::ALL, theme), e, cx, Action::Theme),
                Vec::new(),
            ),
            ("settings.details", tr!("settings.detailsDetail"), details, Vec::new()),
        ] {
            list.push(setting(key, detail, control, below, e));
        }
        let version = tr!("settings.version", version = env!("CARGO_PKG_VERSION"));
        let about = [
            (tr!("app.name"), version.as_str()),
            (tr!("settings.license"), tr!("settings.licenseDetail")),
            (tr!("settings.privacy"), tr!("settings.privacyDetail")),
        ];
        let mut about: Vec<View> = about.iter().map(|(t, d)| fact(t, d)).collect();
        let links = [
            ("settings.code", "https://github.com/felagos/cleaning-app"),
            ("settings.problems", "https://github.com/felagos/cleaning-app/issues"),
        ];
        about.push(small(tr!("settings.linksDetail")).into());
        about.push(
            StackPanel::new()
                .children(
                    links
                        .into_iter()
                        .filter_map(|(key, address)| {
                            HyperlinkButton::new().navigate_uri(address).ok().map(|l| (key, l))
                        })
                        .map(|(key, link)| link.content(paragraph(tr!(key))).into())
                        .collect::<Vec<View>>(),
                )
                .into(),
        );
        let help: Vec<View> = [
            ("settings.helpStart", "settings.helpStartDetail"),
            ("settings.helpUndo", "settings.helpUndoDetail"),
            ("settings.shortcuts", "settings.shortcutsDetail"),
        ]
        .map(|(title, text)| fact(tr!(title), tr!(text)))
        .into();
        list.push(keyed("settings.help", group_header(tr!("settings.help"), "")));
        list.push(keyed("help", frame(StackPanel::new().spacing(12.0).children(help))));
        let title = group_header(tr!("settings.about"), "");
        list.push(keyed("settings.about", title));
        list.push(keyed("about", frame(StackPanel::new().spacing(12.0).children(about))));
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_option_is_that_of_windows() {
        for chosen in [None, Some(Language::Spanish), Some(Language::English)] {
            assert_eq!(at(&Language::ALL, position(&Language::ALL, chosen)), chosen);
        }
        assert_eq!(position::<Theme>(&Theme::ALL, None), 0);
        // The names in the list are written by hand, in this order.
        assert_eq!(Language::ALL, [Language::Spanish, Language::English]);
        assert_eq!(Theme::ALL, [Theme::Light, Theme::Dark]);
    }
}
