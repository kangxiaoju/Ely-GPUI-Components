use std::{cell::RefCell, rc::Rc};

use gpui::{
    AppContext as _, Context, Entity, InteractiveElement, IntoElement, Modifiers, ParentElement,
    Render, Styled, TestAppContext, Window, div, px,
};

use super::{settle, setup};
use crate::{forms::{Input, TextInput}, lists::VirtualList};

type Fields = Rc<RefCell<[Option<Entity<TextInput>>; 2]>>;

struct TwoLists(Fields);

impl Render for TwoLists {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(400.)).flex().flex_col().children((0..2).map(|group| {
            let fields = Rc::clone(&self.0);
            VirtualList::new(("list", group), 1, move |_, window, cx| {
                let input = window.use_keyed_state("row-field", cx, |window, cx| {
                    let mut input = TextInput::new(window, cx);
                    input.set_text(if group == 0 { "Tracked" } else { "Untracked" }, cx);
                    input
                });
                fields.borrow_mut()[group] = Some(input.clone());
                div().debug_selector(move || format!("scoped-field-{group}"))
                    .h(px(48.)).child(Input::new(&input)).into_any_element()
            }).h(px(80.))
        }))
    }
}

#[gpui::test]
fn editing_one_virtual_list_does_not_change_its_sibling(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(crate::forms::bind_keys);
    let fields: Fields = Rc::new(RefCell::new([None, None]));
    let capture = Rc::clone(&fields);
    let (_, cx) = cx.add_window_view(|_, _| TwoLists(capture));
    settle(cx);
    let inputs = fields.borrow().clone().map(|input| input.expect("the input is visible"));
    let second = cx.debug_bounds("scoped-field-1").expect("the second list's field");
    cx.simulate_click(second.center(), Modifiers::none());
    cx.update(|window, cx| window.dispatch_action(Box::new(crate::forms::SelectAll), cx));
    cx.simulate_input("Only untracked changed");
    settle(cx);
    assert_eq!(inputs[0].read_with(cx, |input, _| input.text().to_owned()), "Tracked");
    assert_eq!(inputs[1].read_with(cx, |input, _| input.text().to_owned()), "Only untracked changed");
}
