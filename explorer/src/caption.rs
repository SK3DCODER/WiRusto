//! Keep the tab strip and the window controls in the same row.
use crate::theme::Palette;
use eframe::egui::*;

pub const WIDTH: f32 = 138.;

pub fn controls(ui: &mut Ui, p: Palette) {
    let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let toggle = ViewportCommand::Maximized(!maximized);
    let drag = ui.allocate_response(
        vec2((ui.available_width() - WIDTH - 6.).max(0.), 32.),
        Sense::click_and_drag(),
    );
    if drag.double_clicked() {
        ui.ctx().send_viewport_cmd(toggle.clone())
    } else if drag.drag_started_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag)
    }
    ui.spacing_mut().item_spacing.x = 0.;
    for (i, cmd) in [
        ViewportCommand::Minimized(true),
        toggle,
        ViewportCommand::Close,
    ]
    .into_iter()
    .enumerate()
    {
        let (rect, _) = ui.allocate_exact_size(vec2(46., 33.), Sense::hover());
        let r = rect.expand2(vec2(0., 3.)).translate(vec2(0., -3.));
        let response = ui.interact(r, ui.id().with(("caption", i)), Sense::click());
        let paint = ui.painter();
        if response.hovered() {
            paint.rect_filled(
                r,
                0.,
                if i == 2 {
                    Color32::from_rgb(196, 43, 28)
                } else {
                    p.hover
                },
            );
        }
        let stroke = Stroke::new(
            1_f32,
            if response.hovered() && i == 2 {
                Color32::WHITE
            } else {
                p.text
            },
        );
        let square = Rect::from_center_size(r.center(), vec2(10., 10.));
        match i {
            0 => {
                paint.line_segment([square.left_center(), square.right_center()], stroke);
            }
            1 => {
                if maximized {
                    paint.rect_stroke(square.translate(vec2(2., -2.)), 1., stroke);
                    paint.rect_filled(
                        square,
                        1.,
                        if response.hovered() {
                            p.hover
                        } else {
                            p.tabbar
                        },
                    );
                }
                paint.rect_stroke(square, 1., stroke);
            }
            _ => {
                paint.line_segment([square.left_top(), square.right_bottom()], stroke);
                paint.line_segment([square.right_top(), square.left_bottom()], stroke);
            }
        }
        if response.clicked() {
            ui.ctx().send_viewport_cmd(cmd)
        }
    }
}
pub fn resize(ctx: &Context) {
    use ResizeDirection::*;
    let Some(pos) = ctx.pointer_hover_pos() else {
        return;
    };
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let r = ctx.screen_rect().shrink(4.);
    let direction = match (
        pos.x < r.left(),
        pos.x > r.right(),
        pos.y < r.top(),
        pos.y > r.bottom(),
    ) {
        (true, _, true, _) => NorthWest,
        (true, _, _, true) => SouthWest,
        (_, true, true, _) => NorthEast,
        (_, true, _, true) => SouthEast,
        (true, _, _, _) => West,
        (_, true, _, _) => East,
        (_, _, true, _) => North,
        (_, _, _, true) => South,
        _ => return,
    };
    ctx.set_cursor_icon(match direction {
        West | East => CursorIcon::ResizeHorizontal,
        North | South => CursorIcon::ResizeVertical,
        NorthWest | SouthEast => CursorIcon::ResizeNwSe,
        _ => CursorIcon::ResizeNeSw,
    });
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction))
    }
}
