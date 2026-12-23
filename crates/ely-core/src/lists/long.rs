use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ListAlignment, ListState,
    ParentElement, RenderOnce, StyleRefinement, Styled, Window, div, list,
};
use smallvec::SmallVec;

use crate::{motion::Spinner, primitives::IntersectionObserver, theme::ActiveTheme};

type Row = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;

/// A long list that builds only the rows in view, each as tall as it needs. `row(ix)` builds row `ix`. Rows added or dropped at the end keep the scroll. Give it a height.
///
/// ```
/// use ely_core::lists::{ListItem, VirtualList};
/// use gpui::{IntoElement, Styled, px};
///
/// let log = VirtualList::new("log", 100_000, |ix, _, _| {
///     ListItem::new(("line", ix), format!("Line {ix}")).into_any_element()
/// })
/// .h(px(400.0));
/// ```
#[derive(IntoElement)]
pub struct VirtualList {
    chain: bool,
    id: ElementId,
    base: Div,
    count: usize,
    reveal: Option<usize>,
    row: Row,
}

impl VirtualList {
    /// Consume wheels only while this list moves, handing edges to the parent.
    pub fn scroll_chain(mut self) -> Self {
        self.chain = true;
        self
    }

    /// `count` rows under `id`, each built by `row` only while in view.
    pub fn new(
        id: impl Into<ElementId>,
        count: usize,
        row: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            chain: false,
            id: id.into(),
            base: div(),
            count,
            reveal: None,
            row: Rc::new(row),
        }
    }

    /// Bring a newly selected row into view without resetting manual scrolling on redraw.
    pub fn reveal_on_change(mut self, row: Option<usize>) -> Self {
        self.reveal = row;
        self
    }
}

impl Styled for VirtualList {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for VirtualList {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (count, overdraw) = (
            self.count,
            cx.theme().list_overdraw().to_pixels(window.rem_size()),
        );
        let saved = window.use_keyed_state(self.id.clone(), cx, |_, _| {
            (ListState::new(count, ListAlignment::Top, overdraw), std::cell::Cell::new(None))
        });
        let (state, previous) = saved.read(cx);
        let state = state.clone();
        if self.chain {
            self.base = self.base.relative().pr(cx.theme().scrollbar_track())
                .child(crate::layout::ScrollSource::from(&state).wheel_boundary());
        }
        let known = state.item_count();
        if known != count {
            crate::debug!("virtual list {:?}: {} rows to {}", self.id, known, count);
            if count > known {
                state.splice(known..known, count - known);
            } else {
                state.splice(count..known, 0);
            }
        }
        let reveal = self.reveal.filter(|&i| i < count);
        if previous.replace(reveal) != reveal && let Some(ix) = reveal {
            let viewport = state.viewport_bounds();
            if let Some(bounds) = state.bounds_for_item(ix) {
                if bounds.top() < viewport.top() || bounds.bottom() > viewport.bottom() {
                    state.scroll_to_reveal_item(ix);
                }
            } else {
                state.scroll_to(gpui::ListOffset { item_ix: ix, offset_in_item: gpui::px(0.) });
            }
        }
        let row = self.row;
        let bar = self.chain.then(|| crate::layout::Scrollbar::new(
            (self.id.clone(), "scrollbar"), &state, gpui::Axis::Vertical,
        ));
        self.base
            .id(self.id)
            .child(list(state, move |ix, window, cx| row(ix, window, cx)).size_full())
            .children(bar)
    }
}

type OnMore = Rc<dyn Fn(&mut Window, &mut App)>;

/// Rows that ask for more when their end comes into view: `on_more` runs once each time it arrives, a spinner shows while `loading`, and `done` ends the list quietly. Put it in a scrolling box.
///
/// ```
/// use ely_core::lists::{InfiniteList, ListItem};
/// use gpui::ParentElement;
///
/// let feed = InfiniteList::new("feed")
///     .child(ListItem::new("first", "First post"))
///     .loading(false)
///     .on_more(|_, _| {});
/// ```
#[derive(IntoElement)]
pub struct InfiniteList {
    id: ElementId,
    rows: SmallVec<[AnyElement; 8]>,
    loading: bool,
    done: bool,
    on_more: Option<OnMore>,
}

impl InfiniteList {
    /// An empty list under `id`; its children are the rows.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            rows: SmallVec::new(),
            loading: false,
            done: false,
            on_more: None,
        }
    }

    /// Shows a spinner at the end while more rows load.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Nothing more to load.
    pub fn done(mut self, done: bool) -> Self {
        self.done = done;
        self
    }

    /// Runs once the end comes into view and more may come.
    pub fn on_more(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_more = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for InfiniteList {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.rows.extend(elements);
    }
}

impl RenderOnce for InfiniteList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let count = self.rows.len();
        let end = match (self.done, self.loading) {
            (true, _) => None,
            (false, true) => Some(
                div()
                    .flex()
                    .justify_center()
                    .py_3()
                    .child(Spinner::new((self.id.clone(), "spinner")))
                    .into_any_element(),
            ),
            (false, false) => {
                let (id, on_more) = (self.id.clone(), self.on_more);
                Some(
                    IntersectionObserver::new(
                        (self.id, format!("end-{count}")),
                        move |seen, window, cx| {
                            if seen && let Some(on_more) = &on_more {
                                crate::info!(
                                    "infinite list {:?}: the end came into view after {} rows",
                                    id,
                                    count
                                );
                                on_more(window, cx);
                            }
                        },
                    )
                    .h_1()
                    .into_any_element(),
                )
            }
        };
        div().flex().flex_col().children(self.rows).children(end)
    }
}
