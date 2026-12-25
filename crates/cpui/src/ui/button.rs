//! Buttons.

use std::fmt::Display;
use std::ops::Range;

use super::{Element, IconSource, Kind, Response, Size, Ui, Widget};
use crate::action::{Action, ActionKey};
use crate::element::Content;
use crate::input::{KeySet, Shortcut};
use crate::style::{Sizing, Style};
use crate::{Bitmap, Color};

/// The look of a button.
///
/// # Examples
///
/// ```
/// # use cpui::ButtonVariant;
/// # let destructive = true;
/// # cpui::doctest::show(move |ui| {
/// let variant = if destructive {
///     ButtonVariant::Danger
/// } else {
///     ButtonVariant::Primary
/// };
/// ui.button("Apply").variant(variant);
/// # });
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    /// The main action: accent background.
    Primary,
    /// An ordinary action: [`Theme::secondary`](crate::Theme::secondary) background.
    #[default]
    Secondary,
    /// A transparent button with a border.
    Outline,
    /// No background until hovered.
    Ghost,
    /// A destructive action: red background.
    Danger,
    /// Accent text without a background.
    Link,
}

/// Optional bitmap ornaments painted along the left and right edges of every [`Button`].
///
/// Each side image carries the top and bottom corner ornaments for that side, in
/// `[left, right]` order. When set, buttons (except link buttons) use these colors for their
/// frame and background, and draw the two side images over the full button height. Call
/// [`Ui::set_button_ornament`] with `None` to restore the default button look.
#[derive(Clone)]
pub struct ButtonOrnament {
    /// Side bitmaps in left, right order; each holds its top and bottom corner ornaments.
    pub sides: [Bitmap; 2],
    /// Side image width in logical pixels.
    pub side_width: f32,
    /// Button background.
    pub background: Color,
    /// Hovered button background.
    pub hover: Color,
    /// Pressed button background.
    pub active: Color,
    /// Button frame and corner accent border color.
    pub border: Color,
    /// Button label and icon color.
    pub text: Color,
}

impl Ui<'_> {
    /// Sets the ornaments used by every [`Button`] built after this call, or restores the
    /// default look with `None`.
    ///
    /// # Examples
    ///
    /// ```
    /// use cpui::{Bitmap, ButtonOrnament, Color};
    ///
    /// # let side = Bitmap::from_rgba(1, 1, vec![255, 215, 120, 255]).unwrap();
    /// # cpui::doctest::show(move |ui| {
    /// ui.set_button_ornament(Some(ButtonOrnament {
    ///     sides: [side.clone(), side.clone()],
    ///     side_width: 8.0,
    ///     background: Color::hex(0xa02324),
    ///     hover: Color::hex(0xb52c2c),
    ///     active: Color::hex(0x7c1519),
    ///     border: Color::hex(0xe9c57d),
    ///     text: Color::hex(0xfff4e2),
    /// }));
    /// ui.button("Save");
    /// ui.set_button_ornament(None);
    /// # });
    /// ```
    pub fn set_button_ornament(&mut self, ornament: Option<ButtonOrnament>) {
        self.ctx.button_ornament = ornament;
    }
}

/// A button made by [`Ui::button`], set up through [`Element`].
///
/// # Examples
///
/// ```
/// # use cpui::IconName;
/// # cpui::doctest::show(move |ui| {
/// ui.button("Save").primary().w_fill();
/// ui.button("Cancel").outline().small();
/// ui.button("Delete").icon(IconName::Trash).danger().disabled(true);
/// # });
/// ```
#[derive(Debug, Clone)]
pub struct Button {
    text: Range<u32>,
    width: Sizing,
    variant: ButtonVariant,
    size: Size,
    icon: Option<IconSource>,
    icon_end: Option<IconSource>,
    icon_only: bool,
    loading: bool,
    focusable_when_disabled: bool,
    /// The action triggered on click and its first key.
    action: Option<(ActionKey, Option<Shortcut>)>,
}

impl<'a> Ui<'a> {
    /// A button showing `text`. It is neutral unless a variant such as
    /// [`primary`](Element::primary) is set.
    ///
    /// # Examples
    ///
    /// ```
    /// # let mut count = 0;
    /// # cpui::doctest::show(move |ui| {
    /// if ui.button("Add one").clicked() {
    ///     count += 1;
    /// }
    /// ui.text(format_args!("Clicked {count} times"));
    /// # });
    /// ```
    pub fn button(&mut self, text: impl Display) -> Element<'_, 'a, Button> {
        let text = self.push_text(text);
        self.button_from(text)
    }

    pub(crate) fn button_from(&mut self, text: Range<u32>) -> Element<'_, 'a, Button> {
        let button = Button {
            text,
            width: Sizing::Fit,
            variant: ButtonVariant::default(),
            size: Size::Medium,
            icon: None,
            icon_end: None,
            icon_only: false,
            loading: false,
            focusable_when_disabled: false,
            action: None,
        };
        Element::new(self, button)
    }
}

impl Element<'_, '_, Button> {
    /// The look.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::ButtonVariant;
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Cancel").variant(ButtonVariant::Ghost);
    /// # });
    /// ```
    pub fn variant(self, variant: ButtonVariant) -> Self {
        self.with(|b| b.variant = variant)
    }

    /// The main action: accent background.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Save").primary();
    /// # });
    /// ```
    pub fn primary(self) -> Self {
        self.variant(ButtonVariant::Primary)
    }

    /// A transparent button with a border.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Export").outline();
    /// # });
    /// ```
    pub fn outline(self) -> Self {
        self.variant(ButtonVariant::Outline)
    }

    /// No background until hovered.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("More").ghost();
    /// # });
    /// ```
    pub fn ghost(self) -> Self {
        self.variant(ButtonVariant::Ghost)
    }

    /// A destructive action.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Delete account").danger();
    /// # });
    /// ```
    pub fn danger(self) -> Self {
        self.variant(ButtonVariant::Danger)
    }

    /// Accent text without a background.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.row().children(|ui| {
    ///     ui.text("No account yet?");
    ///     ui.button("Sign up").link();
    /// });
    /// # });
    /// ```
    pub fn link(self) -> Self {
        self.variant(ButtonVariant::Link)
    }

    /// The small size.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Edit").outline().small();
    /// # });
    /// ```
    pub fn small(self) -> Self {
        self.with(|b| b.size = Size::Small)
    }

    /// The large size.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Get started").primary().large();
    /// # });
    /// ```
    pub fn large(self) -> Self {
        self.with(|b| b.size = Size::Large)
    }

    /// The size of the widget this button belongs to.
    pub(crate) fn control_size(self, size: Size) -> Self {
        self.with(|b| b.size = size)
    }

    /// The width; a plain length is a fixed width.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("OK").w(120);
    /// # });
    /// ```
    pub fn w(self, width: impl Into<Sizing>) -> Self {
        let width = width.into();
        self.with(|b| b.width = width)
    }

    /// Takes the remaining width.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.column().w(240).children(|ui| {
    ///     ui.button("Sign in").primary().w_fill();
    /// });
    /// # });
    /// ```
    pub fn w_fill(self) -> Self {
        self.w(Sizing::FILL)
    }

    /// Shows the icon `icon` before the text.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::IconName;
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("New").icon(IconName::Plus).primary();
    /// ui.button("Delete").icon(IconName::Trash).danger();
    /// # });
    /// ```
    pub fn icon(self, icon: impl Into<IconSource>) -> Self {
        self.with(|b| b.icon = Some(icon.into()))
    }

    /// Shows the icon `icon` after the text.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::IconName;
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Next").icon_end(IconName::ChevronRight);
    /// # });
    /// ```
    pub fn icon_end(self, icon: impl Into<IconSource>) -> Self {
        self.with(|b| b.icon_end = Some(icon.into()))
    }

    /// Shows only the icon; the text stays the accessible name. Without an icon the text shows.
    ///
    /// Add a [`tooltip`](Element::tooltip): debug builds check for one.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::IconName;
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Refresh").icon(IconName::Refresh).ghost().icon_only().tooltip("Refresh");
    /// # });
    /// ```
    pub fn icon_only(self) -> Self {
        self.with(|b| b.icon_only = true)
    }

    /// While `loading`, shows a spinner in place of the icon and ignores clicks.
    ///
    /// # Examples
    ///
    /// ```
    /// # let saving = true;
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Save").primary().loading(saving);
    /// # });
    /// ```
    pub fn loading(self, loading: bool) -> Self {
        self.with(|b| b.loading = loading).disabled(loading)
    }

    /// Keeps this button focusable while disabled, without allowing activation. Use this when
    /// the user needs to find an unavailable action and read its explanation. A tooltip still
    /// shows on keyboard focus, and [`tab_stop(false)`](Element::tab_stop) still skips it.
    /// A disabled enclosing container still prevents focus.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Stop reading")
    ///     .disabled(true)
    ///     .focusable_when_disabled(true)
    ///     .tooltip("Nothing is playing");
    /// # });
    /// ```
    pub fn focusable_when_disabled(self, on: bool) -> Self {
        self.with(|button| button.focusable_when_disabled = on)
    }

    /// Triggers `action` on click; handle it in [`Ui::action`], together with the action's keys.
    /// The button is disabled while the action is ([`Ui::set_action_enabled`]).
    ///
    /// The tooltip shows the action's first key, using the button's text if it has none. A later
    /// [`tooltip`](Element::tooltip) replaces both.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::IconName;
    /// cpui::actions! {
    ///     enum Command {
    ///         Rescan = "rescan",
    ///     }
    /// }
    ///
    /// # cpui::doctest::show(move |ui| {
    /// if ui.action(Command::Rescan) {
    ///     // Scan again.
    /// }
    /// ui.button("Rescan").icon(IconName::Refresh).action(Command::Rescan);
    /// # });
    /// ```
    pub fn action<A: Action>(mut self, action: A) -> Self {
        let action = ActionKey::of(action);
        let key = self.ui.ctx.keymap().first_key(action);
        let enabled = self.ui.ctx.action_enabled(action);
        if key.is_some() && self.tooltip.is_none() {
            self.tooltip = Some(self.spec().text.clone());
        }
        self.tooltip_key = key;
        self.with(|b| b.action = Some((action, key))).disabled(!enabled)
    }
}

impl Widget for Button {
    fn show(self, ui: &mut Ui<'_>) -> Response {
        let id = ui.next_id(Kind::Button);
        let disabled = ui.disabled;
        let focus_only = disabled && !ui.disabled_by_parent && self.focusable_when_disabled;
        let mut response = ui.respond_with_focus(id, !disabled || focus_only);
        let (focused, ring) = if focus_only {
            ui.focus_state(id, KeySet::ACTIVATE)
        } else {
            ui.take_focus(id, KeySet::ACTIVATE)
        };
        if !disabled && ui.activated(focused) {
            response.activate();
        }
        if response.clicked
            && let Some((action, _)) = self.action
        {
            ui.ctx.trigger(action);
        }
        let t = ui.ctx.theme;
        let hover = ui.ctx.animate(id, 0, if response.hovered { 1.0 } else { 0.0 });
        let clear = t.muted.alpha(0.0);
        let ornament =
            ui.ctx.button_ornament.clone().filter(|_| self.variant != ButtonVariant::Link);
        // (background, hover, pressed, text, border).
        let (mut bg, mut over, mut down, mut text, mut border) = match self.variant {
            ButtonVariant::Primary => (
                t.accent,
                t.accent_hover,
                t.accent_active,
                t.accent_foreground,
                None,
            ),
            ButtonVariant::Danger => (
                t.danger,
                t.danger_hover,
                t.danger_active,
                t.danger_foreground,
                None,
            ),
            ButtonVariant::Secondary => (
                t.secondary,
                t.secondary.mix(t.secondary_foreground, 0.05),
                t.secondary.mix(t.secondary_foreground, 0.1),
                t.secondary_foreground,
                None,
            ),
            ButtonVariant::Outline => (
                t.surface,
                t.muted,
                t.muted.mix(t.foreground, 0.06),
                t.foreground,
                Some(t.border_strong),
            ),
            ButtonVariant::Ghost => (
                clear,
                t.muted,
                t.muted.mix(t.foreground, 0.06),
                t.foreground,
                None,
            ),
            ButtonVariant::Link => (
                clear,
                clear,
                clear,
                t.accent.mix(t.accent_hover, hover),
                None,
            ),
        };
        if let Some(ornament) = ornament.as_ref() {
            match self.variant {
                ButtonVariant::Primary | ButtonVariant::Danger => {
                    border = Some(ornament.border);
                }
                _ => {
                    bg = ornament.background;
                    over = ornament.hover;
                    down = ornament.active;
                    text = ornament.text;
                    border = Some(ornament.border);
                }
            }
        }
        let background = if response.pressed {
            down
        } else {
            bg.mix(over, hover)
        };
        let (height, px, size) = (
            self.size.height(&t),
            self.size.padding(&t),
            self.size.font(&t),
        );
        let px = if self.variant == ButtonVariant::Link {
            2.0
        } else {
            px
        };
        let mut style = Style::row()
            .w(self.width)
            .h(height)
            .px(px)
            .rounded(t.radius)
            .bg(background)
            .center();
        if let Some(border) = border {
            style = style.border(1, border);
        }
        style = style.dimmed(&t, disabled && !self.loading);
        style = style.focus_ring(&t, ring);
        let icon_size = size + 2.0;
        let icon = if self.loading { None } else { self.icon };
        let has_icon = self.loading || icon.is_some();
        let icon_only = self.icon_only && has_icon;
        debug_assert!(
            !icon_only || ui.tooltip_pending,
            "an icon-only button needs a tooltip"
        );
        if icon_only {
            style = style.w(height).p(0);
        } else if has_icon || self.icon_end.is_some() {
            style = style.gap(t.spacing * 0.75);
        }
        let node = ui.open(style, Content::Box);
        ui.interactive(id, node);
        if focus_only {
            ui.widget(id, node, true);
            ui.ctx.focusables.push((id, node));
        }
        if self.loading {
            ui.spinner_leaf(icon_size, text);
        } else if let Some(icon) = icon {
            ui.icon_slot(&icon, icon_size, text);
        }
        if !icon_only {
            ui.text_leaf_range(self.text.clone(), size, text, false);
            if let Some(icon) = self.icon_end {
                ui.icon_slot(&icon, icon_size, text);
            }
        }
        if let Some(ornament) = ornament.as_ref() {
            let side_width = ornament.side_width.clamp(4.0, height * 0.45);
            let side_height = (height - 2.0).max(1.0);
            for (index, left) in [(0, true), (1, false)] {
                let mut side_style =
                    Style::default().absolute().w(side_width).h(side_height).top(1.0);
                side_style = if left {
                    side_style.left(1.0)
                } else {
                    side_style.right(1.0)
                };
                ui.leaf(
                    side_style,
                    (side_width, side_height),
                    Content::Image(ornament.sides[index].clone()),
                );
            }
        }
        ui.ctx.tree.close();
        let access = ui.describe(id, node, accesskit::Role::Button);
        (access.label, access.disabled) = (self.text, disabled);
        access.focus_only = focus_only;
        access.shortcut = self.action.and_then(|(_, key)| key);
        response
    }
}
