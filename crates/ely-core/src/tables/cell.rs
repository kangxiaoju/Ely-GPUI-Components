use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, Rems, SharedString, Styled, div,
};

use crate::{
    data_display::{Avatar, Badge, Sparkline, Tone},
    motion::ProgressBar,
    theme::{ActiveTheme, AvatarSize},
    typography::{Ellipsis, ExternalLink, format, tabular},
};

/// What a right press on a column header runs, with the press.
pub(crate) type HeaderContext =
    std::rc::Rc<dyn Fn(&gpui::MouseDownEvent, &mut gpui::Window, &mut gpui::App)>;

/// What a cell holds; its column says how numbers read.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    /// Nothing.
    Empty,
    /// A missing database value: shown as `label`, edited as empty.
    Null(SharedString),
    /// Text the owner changed and has not saved: cut to the column, never past it.
    Emphasis(SharedString),
    /// Text.
    Text(SharedString),
    /// A number, read as its column says.
    Number(f64),
    /// A tag in a tint.
    Tag(SharedString, Tone),
    /// A share from 0 to 1, drawn as a bar with its percent.
    Progress(f32),
    /// A small line through the values.
    Spark(Vec<f32>),
    /// A person's name beside their initials.
    Person(SharedString),
    /// A label, and the address it opens.
    Link(SharedString, SharedString),
    /// A length of time in seconds, read in its two largest units; it sorts by length.
    Duration(u64),
}

impl Cell {
    /// The words a filter looks through and a sort compares.
    pub(crate) fn words(&self) -> SharedString {
        match self {
            Self::Text(text)
            | Self::Emphasis(text)
            | Self::Tag(text, _)
            | Self::Person(text)
            | Self::Link(text, _) => text.clone(),
            Self::Null(_) => SharedString::default(),
            Self::Number(value) => value.to_string().into(),
            Self::Progress(share) => share.to_string().into(),
            Self::Duration(seconds) => {
                format::duration(*seconds, format::DurationStyle::Compact).into()
            }
            Self::Empty | Self::Spark(_) => SharedString::default(),
        }
    }

    /// The value a sort and a figure use, for cells that count.
    pub(crate) fn number(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            Self::Progress(share) => Some(f64::from(*share)),
            Self::Duration(seconds) => Some(*seconds as f64),
            _ => None,
        }
    }
}

impl From<&'static str> for Cell {
    fn from(text: &'static str) -> Self {
        Self::Text(text.into())
    }
}

impl From<String> for Cell {
    fn from(text: String) -> Self {
        Self::Text(text.into())
    }
}

impl From<f64> for Cell {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

/// Where a column sets its cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// At the start.
    #[default]
    Start,
    /// At the end, as numbers sit.
    End,
}

/// A figure the footer shows for a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aggregate {
    /// The total.
    Sum,
    /// The mean.
    Average,
    /// How many cells hold a number.
    Count,
    /// The least.
    Min,
    /// The greatest.
    Max,
}

impl Aggregate {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Sum => "Sum",
            Self::Average => "Avg",
            Self::Count => "Count",
            Self::Min => "Min",
            Self::Max => "Max",
        }
    }
}

/// A column: its key and title, its width, and how its cells read.
///
/// ```
/// use ely_core::tables::{Aggregate, Column};
///
/// let price = Column::new("price", "Price").prefix("$").decimals(2).aggregate(Aggregate::Sum);
/// ```
#[derive(Clone)]
pub struct Column {
    pub(crate) key: SharedString,
    pub(crate) title: SharedString,
    pub(crate) description: Option<SharedString>,
    pub(crate) header_tooltip: Option<SharedString>,
    pub(crate) header_context: Option<HeaderContext>,
    pub(crate) width: Option<Rems>,
    pub(crate) align: Align,
    pub(crate) sortable: bool,
    pub(crate) decimals: usize,
    pub(crate) prefix: Option<SharedString>,
    pub(crate) suffix: Option<SharedString>,
    pub(crate) aggregate: Option<Aggregate>,
    pub(crate) scale: bool,
    pub(crate) editable: bool,
    pub(crate) pinned: bool,
}

impl std::fmt::Debug for Column {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Column")
            .field("key", &self.key)
            .field("title", &self.title)
            .field("width", &self.width)
            .field("editable", &self.editable)
            .finish_non_exhaustive()
    }
}

impl Column {
    /// A column keyed `key` titled `title`, its cells at the start.
    pub fn new(key: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            description: None,
            header_tooltip: None,
            header_context: None,
            width: None,
            align: Align::Start,
            sortable: true,
            decimals: 0,
            prefix: None,
            suffix: None,
            aggregate: None,
            scale: false,
            editable: false,
            pinned: false,
        }
    }

    /// Smaller secondary text under the column title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// A richer hint shown while the pointer rests on the column header.
    pub fn header_tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.header_tooltip = Some(text.into());
        self
    }

    /// Runs on a right press over this column's header, with the press.
    pub fn header_context(
        mut self,
        handler: impl Fn(&gpui::MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.header_context = Some(std::rc::Rc::new(handler));
        self
    }

    /// A fixed width; columns without one share what is left.
    pub fn width(mut self, width: Rems) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets its cells to the end, as numbers read.
    pub fn end(mut self) -> Self {
        self.align = Align::End;
        self
    }

    /// Its header does not sort.
    pub fn unsorted(mut self) -> Self {
        self.sortable = false;
        self
    }

    /// Places after the point for numbers.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    /// Text before each number, such as `$`.
    pub fn prefix(mut self, text: impl Into<SharedString>) -> Self {
        self.prefix = Some(text.into());
        self
    }

    /// Text after each number, such as `%`.
    pub fn suffix(mut self, text: impl Into<SharedString>) -> Self {
        self.suffix = Some(text.into());
        self
    }

    /// A figure for the footer, over the rows the filter keeps.
    pub fn aggregate(mut self, aggregate: Aggregate) -> Self {
        self.aggregate = Some(aggregate);
        self
    }

    /// Tints each number by where it sits in the column: red low, green high.
    pub fn scale(mut self) -> Self {
        self.scale = true;
        self
    }

    /// A double press on a cell edits its text; the table's `on_edit` gets it.
    pub fn editable(mut self) -> Self {
        self.editable = true;
        self
    }

    /// Holds still at the start while the other columns scroll sideways. Needs a width.
    pub fn pinned(mut self) -> Self {
        self.pinned = true;
        self
    }

    /// Its key.
    pub fn key(&self) -> &SharedString {
        &self.key
    }

    /// Its title.
    pub fn title(&self) -> &SharedString {
        &self.title
    }

    /// A number as this column reads it.
    pub(crate) fn reads(&self, value: f64) -> String {
        format!(
            "{}{}{}",
            self.prefix.as_ref().map_or("", |text| text.as_ref()),
            format::number(value, self.decimals, format::Separators::EN),
            self.suffix.as_ref().map_or("", |text| text.as_ref())
        )
    }
}

/// A cell drawn as its kind asks.
pub(crate) fn draw(cell: &Cell, column: &Column, id: ElementId, cx: &App) -> AnyElement {
    let colors = &cx.theme().colors;
    match cell {
        Cell::Empty => div().into_any_element(),
        Cell::Null(label) => div()
            .min_w_0()
            .truncate()
            .text_color(colors.fg_muted)
            .child(label.clone())
            .into_any_element(),
        Cell::Emphasis(text) => div()
            .min_w_0()
            .truncate()
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(colors.link)
            .child(match super::text_preview::preview(text) {
                std::borrow::Cow::Borrowed(_) => text.clone(),
                std::borrow::Cow::Owned(preview) => preview.into(),
            })
            .into_any_element(),
        // GPUI shapes and truncates this single line once. The canvas-based
        // Ellipsis repeatedly measures candidate prefixes on every scroll frame.
        Cell::Text(text) => div()
            .min_w_0()
            .truncate()
            .child(match super::text_preview::preview(text) {
                std::borrow::Cow::Borrowed(_) => text.clone(),
                std::borrow::Cow::Owned(preview) => preview.into(),
            })
            .into_any_element(),
        Cell::Number(value) => tabular(div())
            .child(column.reads(*value))
            .into_any_element(),
        Cell::Tag(text, tone) => Badge::new(text.clone()).tone(*tone).into_any_element(),
        Cell::Progress(share) => div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .child(
                div()
                    .flex_1()
                    .child(ProgressBar::new(id, share.clamp(0.0, 1.0))),
            )
            .child(
                tabular(div())
                    .text_color(colors.fg_muted)
                    .child(format::percent(f64::from(*share), 0, false)),
            )
            .into_any_element(),
        Cell::Spark(values) => Sparkline::new(values.iter().copied()).into_any_element(),
        Cell::Person(name) => div()
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .child(Avatar::new(id, name.clone()).size(AvatarSize::Xs))
            .child(Ellipsis::new(name.clone()))
            .into_any_element(),
        Cell::Duration(seconds) => tabular(div())
            .child(format::duration(*seconds, format::DurationStyle::Compact))
            .into_any_element(),
        Cell::Link(label, url) => {
            ExternalLink::new(id, label.clone(), url.clone()).into_any_element()
        }
    }
}

#[cfg(test)]
mod preview_contract_tests {
    use super::*;
    #[test]
    fn full_value_remains_available_for_edit_filter_and_sort() {
        let original = format!("{}hidden searchable tail", "中文".repeat(20_000));
        let cell = Cell::Text(original.clone().into());
        let shown = super::super::text_preview::preview(&original);
        assert!(shown.len() <= 1027);
        assert_eq!(cell.words().as_ref(), original.as_str());
        assert!(cell.words().ends_with("hidden searchable tail"));
    }
}
