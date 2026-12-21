//! Custom pointer-based drag-and-drop reorderable list widget (`iced::advanced::Widget`).

use iced::advanced::layout::{Limits, Node};
use iced::advanced::renderer::Quad;
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Layout, Renderer as _, Shell, Widget};
use iced::border::Radius;
use iced::{Background, Border, Element, Event, Length, Rectangle, Size, mouse};

use crate::theme::PaletteTokens;

/// Pure index math for determining drop target index from vertical cursor position.
pub fn compute_drop_index(cursor_y: f32, list_top: f32, row_heights: &[f32]) -> usize {
    let mut y = list_top;
    for (idx, &h) in row_heights.iter().enumerate() {
        let mid = y + h * 0.5;
        if cursor_y < mid {
            return idx;
        }
        y += h;
    }
    row_heights.len().saturating_sub(1)
}

/// Pure slice reorder helper (moves `from` index to `to` index).
pub fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) {
    if from >= items.len() || to >= items.len() || from == to {
        return;
    }
    let item = items.remove(from);
    items.insert(to, item);
}

#[derive(Debug, Default)]
struct DragState {
    dragging_idx: Option<usize>,
    hover_idx: Option<usize>,
}

/// Domain-agnostic vertical drag-to-reorder container.
pub struct DragReorderList<'a, Message> {
    items: Vec<Element<'a, Message>>,
    spacing: f32,
    on_reorder: Box<dyn Fn(usize, usize) -> Message + 'a>,
    tokens: PaletteTokens,
}

impl<'a, Message> DragReorderList<'a, Message> {
    pub fn new(
        items: Vec<Element<'a, Message>>,
        spacing: f32,
        tokens: PaletteTokens,
        on_reorder: impl Fn(usize, usize) -> Message + 'a,
    ) -> Self {
        Self {
            items,
            spacing,
            on_reorder: Box::new(on_reorder),
            tokens,
        }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for DragReorderList<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<DragState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(DragState::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.items.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.items);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let max = limits.max();
        let mut children = Vec::with_capacity(self.items.len());
        let mut y = 0.0_f32;
        for (i, item) in self.items.iter_mut().enumerate() {
            let child_limits = Limits::new(Size::ZERO, Size::new(max.width, f32::INFINITY));
            let mut node =
                item.as_widget_mut()
                    .layout(&mut tree.children[i], renderer, &child_limits);
            node = node.move_to(iced::Point::new(0.0, y));
            y += node.size().height + self.spacing;
            children.push(node);
        }
        let total_h = if self.items.is_empty() {
            0.0
        } else {
            y - self.spacing
        };
        Node::with_children(Size::new(max.width, total_h), children)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &iced::advanced::renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<DragState>();
        for (i, (child, child_layout)) in self.items.iter().zip(layout.children()).enumerate() {
            let bounds = child_layout.bounds();
            if state.dragging_idx == Some(i) {
                renderer.fill_quad(
                    Quad {
                        bounds,
                        border: Border {
                            color: self.tokens.accent,
                            width: 1.5,
                            radius: Radius::from(8.0),
                        },
                        ..Default::default()
                    },
                    Background::Color(self.tokens.accent_soft),
                );
            }
            if state.dragging_idx.is_some()
                && state.hover_idx == Some(i)
                && state.dragging_idx != Some(i)
            {
                let bar = Rectangle {
                    x: bounds.x,
                    y: bounds.y - 2.0,
                    width: bounds.width,
                    height: 3.0,
                };
                renderer.fill_quad(
                    Quad {
                        bounds: bar,
                        border: Border {
                            radius: Radius::from(2.0),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    Background::Color(self.tokens.accent),
                );
            }
            child.as_widget().draw(
                &tree.children[i],
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds_list: Vec<Rectangle> = layout.children().map(|c| c.bounds()).collect();
        let row_heights: Vec<f32> = bounds_list
            .iter()
            .map(|b| b.height + self.spacing)
            .collect();
        let state = tree.state.downcast_mut::<DragState>();

        if let Event::Mouse(me) = event {
            match me {
                mouse::Event::ButtonPressed(mouse::Button::Left) => {
                    if let Some(pos) = cursor.position() {
                        // Start dragging from the row header handle zone (leaving right 88px for action buttons).
                        for (i, b) in bounds_list.iter().enumerate() {
                            let grip_rect = Rectangle {
                                x: b.x,
                                y: b.y,
                                width: (b.width - 88.0).max(36.0),
                                height: 34.0_f32.min(b.height),
                            };
                            if grip_rect.contains(pos) {
                                state.dragging_idx = Some(i);
                                state.hover_idx = Some(i);
                                shell.capture_event();
                                return;
                            }
                        }
                    }
                }
                mouse::Event::CursorMoved { .. } => {
                    if state.dragging_idx.is_some()
                        && let Some(pos) = cursor.position()
                    {
                        let top = layout.bounds().y;
                        state.hover_idx = Some(compute_drop_index(pos.y, top, &row_heights));
                        shell.request_redraw();
                    }
                }
                mouse::Event::ButtonReleased(mouse::Button::Left) => {
                    if let (Some(from), Some(to)) =
                        (state.dragging_idx.take(), state.hover_idx.take())
                        && from != to
                        && to < self.items.len()
                    {
                        shell.publish((self.on_reorder)(from, to));
                        shell.capture_event();
                        return;
                    }
                }
                _ => {}
            }
        }

        for (i, (child, child_layout)) in self.items.iter_mut().zip(layout.children()).enumerate() {
            child.as_widget_mut().update(
                &mut tree.children[i],
                event,
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<DragState>();
        if state.dragging_idx.is_some() {
            return mouse::Interaction::Grabbing;
        }
        if let Some(pos) = cursor.position() {
            for child_layout in layout.children() {
                let b = child_layout.bounds();
                let grip_rect = Rectangle {
                    x: b.x,
                    y: b.y,
                    width: 28.0,
                    height: b.height,
                };
                if grip_rect.contains(pos) {
                    return mouse::Interaction::Grab;
                }
            }
        }
        self.items
            .iter()
            .zip(layout.children())
            .enumerate()
            .map(|(i, (c, l))| {
                c.as_widget()
                    .mouse_interaction(&tree.children[i], l, cursor, viewport, renderer)
            })
            .find(|&i| i != mouse::Interaction::None)
            .unwrap_or(mouse::Interaction::None)
    }
}

impl<'a, Message: 'a> From<DragReorderList<'a, Message>> for Element<'a, Message> {
    fn from(list: DragReorderList<'a, Message>) -> Self {
        Element::new(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_index_and_move_item_math() {
        let heights = [40.0, 40.0, 40.0];
        assert_eq!(compute_drop_index(10.0, 0.0, &heights), 0);
        assert_eq!(compute_drop_index(50.0, 0.0, &heights), 1);
        assert_eq!(compute_drop_index(110.0, 0.0, &heights), 2);
        assert_eq!(compute_drop_index(200.0, 0.0, &heights), 2);

        let mut items = vec!["gpu", "mem", "cpu", "fps"];
        move_item(&mut items, 0, 2);
        assert_eq!(items, vec!["mem", "cpu", "gpu", "fps"]);
        move_item(&mut items, 3, 0);
        assert_eq!(items, vec!["fps", "mem", "cpu", "gpu"]);
    }
}
