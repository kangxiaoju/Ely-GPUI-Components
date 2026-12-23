use std::{path::PathBuf, rc::Rc};

use gpui::{
    AnyElement, App, ElementId, Entity, ExternalPaths, InteractiveElement, IntoElement,
    ParentElement, PathPromptOptions, RenderOnce, SharedString, Styled, Window, div, prelude::*,
};
use smallvec::SmallVec;

use crate::{
    buttons::{ButtonVariant, IconButton},
    forms::{
        Choice, Enter, OnValue, Pick, Run, Suggestions, TextInput, active_trigger, choose, dropped,
        replace_trigger,
    },
    primitives::{Icon, IconName},
    theme::{ActiveTheme, ControlSize, IconSize, Radius, TextSize},
    typography::Kbd,
};

type OnPaths = Rc<dyn Fn(Vec<PathBuf>, &mut Window, &mut App)>;

/// Opens the system's file dialog to attach files; `on_pick` gets what was chosen.
///
/// ```
/// use ely_chat::AttachmentButton;
///
/// let attach = AttachmentButton::new("attach", |_paths, _, _| {});
/// ```
#[derive(IntoElement)]
pub struct AttachmentButton {
    id: ElementId,
    on_pick: OnPaths,
}

impl AttachmentButton {
    /// A button under `id` that opens the file dialog; `on_pick` gets the files chosen.
    pub fn new(
        id: impl Into<ElementId>,
        on_pick: impl Fn(Vec<PathBuf>, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            on_pick: Rc::new(on_pick),
        }
    }
}

impl RenderOnce for AttachmentButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (pick, what) = (self.on_pick, self.id.clone());
        IconButton::new(self.id, IconName::Paperclip)
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Sm)
            .tooltip("Attach files")
            .on_click(move |_, window, cx| {
                let pick = pick.clone();
                let options = PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: true,
                    prompt: Some("Attach".into()),
                };
                choose(
                    what.clone(),
                    options,
                    window,
                    cx,
                    move |paths, window, cx| pick(paths, window, cx),
                );
            })
    }
}

/// Sends a message once there is one, or stops the answer while it streams.
///
/// ```
/// use ely_chat::SendButton;
///
/// let send = SendButton::new("send", true, |_, _| {});
/// ```
#[derive(IntoElement)]
pub struct SendButton {
    id: ElementId,
    ready: bool,
    on_send: Run,
    on_stop: Option<Run>,
}

impl SendButton {
    /// A button under `id`, pressable while `ready`; `on_send` sends.
    pub fn new(
        id: impl Into<ElementId>,
        ready: bool,
        on_send: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            ready,
            on_send: Rc::new(on_send),
            on_stop: None,
        }
    }

    /// While an answer streams: the button stops it.
    pub fn busy(mut self, on_stop: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(on_stop));
        self
    }
}

impl RenderOnce for SendButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        match self.on_stop {
            Some(stop) => IconButton::new(self.id, IconName::Square)
                .variant(ButtonVariant::Secondary)
                .size(ControlSize::Sm)
                .tooltip("Stop")
                .on_click(move |_, window, cx| {
                    log::info!("send button: stop");
                    stop(window, cx)
                }),
            None => {
                let send = self.on_send;
                IconButton::new(self.id, IconName::ArrowUp)
                    .variant(ButtonVariant::Primary)
                    .size(ControlSize::Sm)
                    .tooltip("Send")
                    .disabled(!self.ready)
                    .on_click(move |_, window, cx| {
                        log::info!("send button: send");
                        send(window, cx)
                    })
            }
        }
    }
}

/// The keys a composer takes, said quietly: Enter sends, Shift-Enter breaks the line.
///
/// ```
/// use ely_chat::InputHint;
///
/// let hint = InputHint;
/// ```
#[derive(IntoElement)]
pub struct InputHint;

impl RenderOnce for InputHint {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .text_size(theme.text_size(TextSize::Xs))
            .text_color(theme.colors.fg_subtle)
            .child(Kbd::new("enter"))
            .child("to send ·")
            .child(Kbd::new("shift-enter"))
            .child("for a new line")
    }
}

/// While files hover its parent, a veil over it that says a drop attaches them; it takes the drop. The parent is `relative`.
///
/// ```
/// use ely_chat::DragDropOverlay;
/// use gpui::{ParentElement, Styled, div};
///
/// let target = div().relative().child(DragDropOverlay::new(|_paths, _, _| {}));
/// ```
#[derive(IntoElement)]
pub struct DragDropOverlay {
    on_drop: OnPaths,
}

impl DragDropOverlay {
    /// `on_drop` gets the files dropped; a drop with a folder is refused.
    pub fn new(on_drop: impl Fn(Vec<PathBuf>, &mut Window, &mut App) + 'static) -> Self {
        Self {
            on_drop: Rc::new(on_drop),
        }
    }
}

impl RenderOnce for DragDropOverlay {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let take = self.on_drop;
        div()
            .absolute()
            .inset_0()
            .invisible()
            .drag_over::<ExternalPaths>(|style, _, _, _| style.visible())
            .on_drop(
                move |paths: &ExternalPaths, window, cx| match dropped(paths.paths(), true) {
                    Ok(paths) => {
                        log::info!("drag drop overlay: {} files dropped", paths.len());
                        take(paths, window, cx)
                    }
                    Err(reason) => log::info!("drag drop overlay: refused a drop: {reason}"),
                },
            )
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme.radius(Radius::Xl))
            .border_1()
            .border_dashed()
            .border_color(colors.focus)
            .bg(colors.surface.opacity(0.94))
            .text_size(theme.text_size(TextSize::Sm))
            .text_color(colors.fg_muted)
            .child(
                div()
                    .debug_selector(|| "drag-drop-overlay".into())
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(IconName::Upload)
                            .size(IconSize::Sm)
                            .color(colors.fg_muted),
                    )
                    .child("Drop to attach"),
            )
    }
}

/// Slash commands own the first line up to the caret, including argument spaces.
/// File and project mentions still use their normal single-token trigger.
fn composer_trigger(text: &str, caret: usize) -> Option<(usize, char)> {
    let token = active_trigger(text, caret, &['@', '#'], |ch| !ch.is_whitespace());
    if token.is_some() { return token; }
    let before = text.get(..caret)?;
    (before.starts_with('/') && !before.contains(['\n', '\r'])).then_some((0, '/'))
}

fn matches_offer(label: &str, query: &str, slash: bool) -> bool {
    let label = label.to_lowercase();
    if slash {
        query.split_whitespace().all(|word| label.contains(word))
    } else {
        label.contains(query)
    }
}

fn offer_rank(label: &str, query: &str, mark: char) -> Option<(u8, usize)> {
    let query = query.trim();
    if query.is_empty() { return Some((0, 0)); }
    let label = label.to_lowercase();
    let label = if mark == '/' { label.trim_start_matches('/') } else { &label };
    if label == query { return Some((0, 0)); }
    if label.starts_with(query) { return Some((1, 0)); }
    if let Some(at) = label.find(query) { return Some((2, at)); }
    if mark == '/' && matches_offer(label, query, true) { return Some((3, 0)); }
    let mut chars = label.char_indices();
    let mut start = None;
    let mut end = 0;
    for ch in query.chars().filter(|ch| !ch.is_whitespace()) {
        let (at, found) = chars.find(|&(_, candidate)| candidate == ch)?;
        start.get_or_insert(at);
        end = at + found.len_utf8();
    }
    start.map(|start| (4, end - start))
}

type Choices = Rc<Vec<Choice>>;

#[derive(Default)]
struct OfferCache {
    source: std::rc::Weak<Vec<Choice>>,
    mark: char,
    query: String,
    rows: Choices,
}

impl OfferCache {
    fn rank(&mut self, listed: &Choices, mark: char, query: &str) -> Choices {
        if query.trim().is_empty() { return listed.clone(); }
        let source = Rc::downgrade(listed);
        if self.source.ptr_eq(&source) && self.mark == mark && self.query == query {
            return self.rows.clone();
        }
        let mut ranked: Vec<_> = listed.iter().filter_map(|choice| {
            offer_rank(&choice.label, query, mark).map(|rank| (rank, choice))
        }).collect();
        ranked.sort_by_key(|(rank, _)| *rank);
        self.source = source;
        self.mark = mark;
        query.clone_into(&mut self.query);
        self.rows = Rc::new(ranked.into_iter().map(|(_, choice)| choice.clone()).collect());
        self.rows.clone()
    }
}

/// The rows a composer offers at `/`, `@` or `#`, and what a pick does.
fn offers(
    id: ElementId,
    field: &Entity<TextInput>,
    prompt: &PromptInput,
    cache: &std::cell::RefCell<OfferCache>,
    cx: &App,
) -> (Suggestions<Choices>, SharedString) {
    let input = field.read(cx);
    let (text, caret) = (input.text(), input.cursor());
    let active = composer_trigger(text, caret);
    let query = active.map_or(String::new(), |(at, mark)| {
        text[at + mark.len_utf8()..caret].to_lowercase()
    });
    let source = match active {
        Some((_, '/')) => prompt.commands.as_ref(),
        Some((_, '#')) => prompt.projects.as_ref(),
        Some(_) => prompt.context.as_ref(),
        None => None,
    };
    let rows = match (active, source) {
        (Some((_, '@')), Some((listed, _))) if prompt.ranked_context => listed.clone(),
        (Some((_, mark)), Some((listed, _))) => cache.borrow_mut().rank(listed, mark, &query),
        _ => Rc::default(),
    };
    let run = source.map(|(_, run)| run.clone());
    let values = rows.clone();
    let page_key: SharedString = active.map_or(String::new(), |(_, mark)| format!("{mark}{query}")).into();
    let (state, field) = (field.clone(), field.clone());
    let pick: Pick = Rc::new(move |ix: usize, window: &mut Window, cx: &mut App| {
        let (Some((at, mark)), Some(value)) = (active, values.get(ix)) else { return; };
        let input = field.read(cx);
        let caret = input.cursor();
        if composer_trigger(input.text(), caret) != Some((at, mark))
            || input.text().get(at + mark.len_utf8()..caret).is_none_or(|text| text.to_lowercase() != query)
        { return; }
        replace_trigger(&field, at, caret, "", cx);
        if let Some(run) = &run { run(&value.value, window, cx); }
    });
    (Suggestions {
        id,
        state,
        trigger: active.map(|(at, _)| at),
        rows,
        pick,
    }, page_key)
}

/// Where a message is written: its attachments and context above, the field, and a row of the owner's tools with send. Enter sends, Shift-Enter breaks the line; `/` at the start offers commands and `@` offers context; files dropped on it attach.
///
/// ```
/// use ely_chat::PromptInput;
/// use ely_core::forms::TextInput;
/// use gpui::Entity;
///
/// fn composer(field: &Entity<TextInput>) -> PromptInput {
///     PromptInput::new("composer", field, |_, _| {}).on_drop(|_paths, _, _| {})
/// }
/// ```
#[derive(IntoElement)]
pub struct PromptInput {
    id: ElementId,
    field: Entity<TextInput>,
    enter_while_busy: bool,
    on_send: Run,
    on_stop: Option<Run>,
    above: SmallVec<[AnyElement; 2]>,
    tools: SmallVec<[AnyElement; 4]>,
    commands: Option<(Choices, OnValue)>,
    context: Option<(Choices, OnValue)>,
    ranked_context: bool,
    projects: Option<(Choices, OnValue)>,
    on_drop: Option<OnPaths>,
}

impl PromptInput {
    /// `field` is the owner's multi-line text; `on_send` sends it.
    pub fn new(
        id: impl Into<ElementId>,
        field: &Entity<TextInput>,
        on_send: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            field: field.clone(),
            enter_while_busy: false,
            on_send: Rc::new(on_send),
            on_stop: None,
            above: SmallVec::new(),
            tools: SmallVec::new(),
            commands: None,
            context: None,
            ranked_context: false,
            projects: None,
            on_drop: None,
        }
    }

    /// While an answer streams: send becomes stop.
    pub fn busy(mut self, on_stop: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(on_stop));
        self
    }

    /// Keep Enter routed to the send handler for hosts with a pending-message queue.
    /// The button still stops the current response.
    pub fn enter_while_busy(mut self) -> Self {
        self.enter_while_busy = true;
        self
    }

    /// Shown over the field, such as attachments, context and a quote.
    pub fn above(mut self, element: impl IntoElement) -> Self {
        self.above.push(element.into_any_element());
        self
    }

    /// A tool in the row under the field, such as attach or the model.
    pub fn tool(mut self, element: impl IntoElement) -> Self {
        self.tools.push(element.into_any_element());
        self
    }

    /// Commands offered at `/` at the start; `on_command` gets the one picked.
    pub fn commands(
        self,
        commands: impl IntoIterator<Item = Choice>,
        on_command: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.shared_commands(Rc::new(commands.into_iter().collect()), on_command)
    }

    /// Context offered at `@`; `on_mention` gets the one picked.
    pub fn context(
        self,
        context: impl IntoIterator<Item = Choice>,
        on_mention: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.shared_context(Rc::new(context.into_iter().collect()), false, on_mention)
    }

    /// Uses a query-specific, already ranked page source for `@`.
    pub fn ranked_context(
        self,
        context: impl IntoIterator<Item = Choice>,
        on_mention: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.shared_context(Rc::new(context.into_iter().collect()), true, on_mention)
    }

    /// Projects offered at `#`; `on_project` gets the one picked.
    pub fn projects(
        self,
        projects: impl IntoIterator<Item = Choice>,
        on_project: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.shared_projects(Rc::new(projects.into_iter().collect()), on_project)
    }

    /// Reuse immutable slash choices without collecting them on each render.
    pub fn shared_commands(mut self, rows: Choices, pick: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.commands = Some((rows, Rc::new(pick)));
        self
    }

    /// Reuse immutable project choices.
    pub fn shared_projects(mut self, rows: Choices, pick: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.projects = Some((rows, Rc::new(pick)));
        self
    }

    /// Reuse file choices; pre-ranked results already reflect the current query.
    pub fn shared_context(mut self, rows: Choices, ranked: bool, pick: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.context = Some((rows, Rc::new(pick)));
        self.ranked_context = ranked;
        self
    }

    /// Takes files dropped on the composer.
    pub fn on_drop(
        mut self,
        handler: impl Fn(Vec<PathBuf>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_drop = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for PromptInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let cache = window.use_keyed_state((self.id.clone(), "offer-cache"), cx, |_, _| {
            std::cell::RefCell::new(OfferCache::default())
        });
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let ready = !self.field.read(cx).text().trim().is_empty();
        let focused = self.field.read(cx).focus().contains_focused(window, cx);
        let (send, enter) = (self.on_send.clone(), self.on_send.clone());
        let (suggestions, page_key) = offers(
            (self.id.clone(), "offers").into(),
            &self.field,
            &self,
            cache.read(cx),
            cx,
        );
        let button = SendButton::new((self.id.clone(), "send"), ready, move |window, cx| {
            send(window, cx)
        });
        let button = match self.on_stop.clone() {
            Some(stop) => button.busy(move |window, cx| stop(window, cx)),
            None => button,
        };
        let busy = self.on_stop.is_some() && !self.enter_while_busy;
        let body = div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(theme.radius(Radius::Xl))
            .border_1()
            .border_color(if focused {
                colors.focus
            } else {
                colors.border_strong
            })
            .bg(colors.surface)
            .children(self.above)
            .child(
                suggestions.wrap_paged(
                    div()
                        .capture_action(move |_: &Enter, window, cx| {
                            cx.stop_propagation();
                            if ready && !busy {
                                log::info!("composer: sent with Enter");
                                enter(window, cx);
                            }
                        })
                        .text_size(theme.text_size(TextSize::Base))
                        .child(self.field.clone()),
                    window,
                    cx,
                    page_key,
                    12,
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .children(self.tools)
                    .child(div().flex_1())
                    .child(button),
            );
        body.when_some(self.on_drop, |body, take| {
            body.child(DragDropOverlay { on_drop: take })
        })
    }
}

#[cfg(test)]
mod command_query_tests {
    use super::*;

    #[test]
    fn ranking_tracks_query_and_replacement_of_same_size_catalog() {
        let mut cache = OfferCache::default();
        let source = Rc::new(vec![Choice::new("a", "/Alpha"), Choice::new("b", "/Beta")]);
        let first = cache.rank(&source, '/', "beta");
        assert_eq!(first[0].value.as_ref(), "b");
        assert!(Rc::ptr_eq(&first, &cache.rank(&source, '/', "beta")));
        assert_eq!(cache.rank(&source, '/', "alpha")[0].value.as_ref(), "a");
        let changed = Rc::new(vec![Choice::new("a", "/Alpha").disabled(), Choice::new("b", "/Beta")]);
        assert!(cache.rank(&changed, '/', "alpha")[0].disabled);
        assert!(Rc::ptr_eq(&changed, &cache.rank(&changed, '/', "")));
    }

    #[test]
    fn offer_rank_prefers_exact_and_prefix_over_substring_and_fuzzy() {
        let ranking = ["/project", "/project alpha", "/find project", "/private objects"]
            .map(|label| offer_rank(label, "project", '/'));
        assert!(ranking.iter().all(Option::is_some));
        assert!(ranking.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(offer_rank("AlphaProject", "apj", '#').is_some());
        assert!(offer_rank("/Task Login form fails", "fails task", '/').is_some());
    }

    #[test]
    fn slash_arguments_keep_the_original_trigger_and_filter_all_words() {
        for (query, label) in [
            ("/project car", "/project card-job"),
            ("/Bug login fails", "/Bug Login form fails"),
            ("/Task 修复 登录", "/Task 修复账号登录"),
            ("/skills  yu-todo", "/skills yu-todo · Yu 待办任务规则"),
            ("/mcp server", "/mcp server-tools"),
            ("/role review", "/role code-reviewer"),
        ] {
            assert_eq!(composer_trigger(query, query.len()), Some((0, '/')));
            assert!(matches_offer(label, &query[1..].to_lowercase(), true));
        }
        assert!(!matches_offer("/Task Login", "bug login", true));
        assert!(!matches_offer("/project card-job", "project missing", true));
    }

    #[test]
    fn slash_stays_on_first_line_and_does_not_capture_mentions() {
        assert_eq!(composer_trigger("text /Task", 10), None);
        assert_eq!(composer_trigger("/Task\nquery", 11), None);
        assert_eq!(composer_trigger("/Task @src", 10), Some((6, '@')));
        assert_eq!(composer_trigger("/Task #name", 11), Some((6, '#')));
        assert_eq!(composer_trigger("/Task query suffix", 11), Some((0, '/')));
        assert!(matches_offer("src/main.rs", "main", false));
        assert!(!matches_offer("src/main.rs", "src main", false));
    }
}
