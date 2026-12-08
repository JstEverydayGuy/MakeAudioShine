use crate::design::{hit, mix, Icon, Palette};
use eframe::egui::{
    pos2, vec2, Color32, CursorIcon, Event, PointerButton, Pos2, Rect, ResizeDirection, Sense, Ui,
    ViewportCommand,
};

#[derive(Clone, Copy, Default)]
struct WindowDrag {
    pointer: Pos2,
    window: Pos2,
}

pub fn title_controls(ui: &Ui, area: Rect, palette: Palette) {
    let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
    let button_width = 42.0;
    let drag_area = area.with_max_x(area.right() - 3.0 * button_width);
    let response = ui.interact(
        drag_area,
        ui.make_persistent_id("title-drag"),
        Sense::click_and_drag(),
    );
    if response.double_clicked_by(PointerButton::Primary) {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    } else if response.drag_started_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if !maximized {
        finish_quick_drag(ui, drag_area.with_min_y(drag_area.top() + 4.0));
    }

    let (size_icon, size_label) = if maximized {
        (Icon::Restore, "Restore")
    } else {
        (Icon::Tile, "Maximize")
    };
    for (index, (icon, label, command)) in [
        (Icon::Minimize, "Minimize", ViewportCommand::Minimized(true)),
        (
            size_icon,
            size_label,
            ViewportCommand::Maximized(!maximized),
        ),
        (Icon::Close, "Close window", ViewportCommand::Close),
    ]
    .into_iter()
    .enumerate()
    {
        let start = drag_area.right() + index as f32 * button_width;
        let button =
            Rect::from_min_size(pos2(start, area.top()), vec2(button_width, area.height()));
        let response = hit(ui, button, ("window", index), label).on_hover_text(label);
        let mut ink = palette.muted;
        if response.hovered() {
            let fill = if index == 2 {
                ink = Color32::WHITE;
                Color32::from_rgb(170, 45, 54)
            } else {
                mix(palette.side, palette.card, 0.30)
            };
            ui.painter().rect_filled(button.shrink(2.0), 5, fill);
        }
        icon.paint(ui, button.center(), 15.0, ink);
        if response.clicked() {
            ui.ctx().send_viewport_cmd(command);
        }
    }
}

fn finish_quick_drag(ui: &Ui, area: Rect) {
    let key = ui.make_persistent_id("title-pointer");
    let (outer, pressed, released) = ui.input(|input| {
        let position = |down| {
            input.events.iter().rev().find_map(|event| match event {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    ..
                } if *pressed == down => Some(*pos),
                _ => None,
            })
        };
        (
            input.viewport().outer_rect.map(|rect| rect.min),
            position(true),
            position(false),
        )
    });
    let Some(outer) = outer else {
        return;
    };
    if let Some(pointer) = pressed {
        let starts_move =
            area.contains(pointer) && ui.ctx().layer_id_at(pointer) == Some(ui.layer_id());
        ui.ctx().data_mut(|data| {
            data.remove::<WindowDrag>(key);
            if starts_move {
                data.insert_temp(
                    key,
                    WindowDrag {
                        pointer,
                        window: outer,
                    },
                );
            }
        });
    }
    if let Some(pointer) = released {
        let start = ui
            .ctx()
            .data_mut(|data| data.remove_temp::<WindowDrag>(key));
        if let Some(start) = start {
            // A press and release can reach egui before Windows starts its move loop.
            if outer.distance(start.window) < 1.0 && pointer.distance(start.pointer) >= 6.0 {
                ui.ctx().send_viewport_cmd(ViewportCommand::OuterPosition(
                    outer + (pointer - start.pointer),
                ));
            }
        }
    }
}

pub fn resize_edges(ui: &Ui, area: Rect) {
    if ui.input(|input| input.viewport().maximized.unwrap_or(false)) {
        return;
    }
    use CursorIcon::*;
    use ResizeDirection as R;
    let edge = 4.0;
    let corner = 10.0;
    let inner = area.shrink(corner);
    for (direction, cursor, hitbox) in [
        (
            R::North,
            ResizeNorth,
            Rect::from_min_max(
                pos2(inner.left(), area.top()),
                pos2(inner.right(), area.top() + edge),
            ),
        ),
        (
            R::South,
            ResizeSouth,
            Rect::from_min_max(
                pos2(inner.left(), area.bottom() - edge),
                pos2(inner.right(), area.bottom()),
            ),
        ),
        (
            R::West,
            ResizeWest,
            Rect::from_min_max(
                pos2(area.left(), inner.top()),
                pos2(area.left() + edge, inner.bottom()),
            ),
        ),
        (
            R::East,
            ResizeEast,
            Rect::from_min_max(
                pos2(area.right() - edge, inner.top()),
                pos2(area.right(), inner.bottom()),
            ),
        ),
        (
            R::NorthWest,
            ResizeNorthWest,
            Rect::from_min_max(area.left_top(), inner.left_top()),
        ),
        (
            R::NorthEast,
            ResizeNorthEast,
            Rect::from_min_max(
                pos2(inner.right(), area.top()),
                pos2(area.right(), inner.top()),
            ),
        ),
        (
            R::SouthWest,
            ResizeSouthWest,
            Rect::from_min_max(
                pos2(area.left(), inner.bottom()),
                pos2(inner.left(), area.bottom()),
            ),
        ),
        (
            R::SouthEast,
            ResizeSouthEast,
            Rect::from_min_max(inner.right_bottom(), area.right_bottom()),
        ),
    ] {
        let response = ui
            .interact(
                hitbox,
                ui.make_persistent_id(("resize", direction as u8)),
                Sense::drag(),
            )
            .on_hover_cursor(cursor);
        if response.drag_started_by(PointerButton::Primary) {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}
