use super::*;
use std::{cell::Cell, rc::Rc};

pub const COLORS: [u32; 8] = [
    0xff805d, 0xff7495, 0xd69aff, 0xa5a4ff, 0x68bbff, 0x59dccc, 0xb2dc75, 0xffce60,
];

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Finish {
    pub accent: usize,
    pub mode: u8,
    pub transparency: f32,
}
impl Default for Finish {
    fn default() -> Self {
        Self {
            accent: 0,
            mode: 2,
            transparency: 0.76,
        }
    }
}
impl Finish {
    pub fn color(&self) -> u32 {
        COLORS.get(self.accent).copied().unwrap_or(COLORS[0])
    }
    pub fn effective_mode(&self, reduce: bool, glass: bool) -> u8 {
        if reduce {
            0
        } else {
            self.mode.min(if glass { 3 } else { 1 })
        }
    }
    pub fn background(&self, color: u32, visible: bool) -> Rgba {
        let alpha = if visible {
            1. - self.transparency.clamp(0., 1.)
        } else {
            1.
        };
        rgba((color << 8) | (alpha * 255.).round() as u32)
    }
}
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Parameter {
    Volume,
    Transparency,
}

#[derive(Clone, Copy)]
pub struct Adjustment {
    pub parameter: Parameter,
    pub left: f32,
    pub width: f32,
}
impl Adjustment {
    pub fn ratio(self, x: f32) -> f32 {
        ((x - self.left) / self.width.max(1.)).clamp(0., 1.)
    }
}
impl Music {
    pub fn save_finish(&mut self) {
        if save("", "appearance", &self.finish).is_err() {
            self.notify("Не удалось сохранить оформление")
        }
    }
    pub fn icon_color(&self, active: bool) -> i32 {
        if active {
            self.finish.color() as i32
        } else {
            0
        }
    }
    pub fn apply_material(&mut self, win: &Window) {
        let mode = self
            .finish
            .effective_mode(native::reduce_transparency(), native::supports_glass());
        if self.material == Some(mode) {
            return;
        }
        if self.material.unwrap_or(0) == 0 || mode == 0 {
            win.set_background_appearance(if mode == 0 {
                WindowBackgroundAppearance::Opaque
            } else {
                WindowBackgroundAppearance::Transparent
            });
        }
        native::material(mode);
        self.material = Some(mode);
    }
    fn adjust(&mut self, change: Adjustment, x: f32) {
        let value = change.ratio(x);
        match change.parameter {
            Parameter::Volume => {
                self.state.volume = value.into();
                native::audio(5, self.state.volume);
            }
            Parameter::Transparency => self.finish.transparency = value,
        }
    }
    pub fn slider(&self, parameter: Parameter, cx: &Context<Self>) -> Stateful<Div> {
        let (id, value) = match parameter {
            Parameter::Volume => ("volume", self.state.volume as f32),
            Parameter::Transparency => ("transparency", self.finish.transparency),
        };
        let active = self.adjusting.is_some_and(|a| a.parameter == parameter);
        let color = self.finish.color();
        let bounds = Rc::new(Cell::new((0., 0.)));
        let measure = bounds.clone();
        let entity = cx.weak_entity();
        let observer = canvas(
            move |b, _, _| {
                measure.set((f32::from(b.origin.x), f32::from(b.size.width)));
            },
            move |_, _, win, _| {
                if !active {
                    return;
                }
                let moving = entity.clone();
                win.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture || !event.dragging() {
                        return;
                    }
                    let _ = moving.update(cx, |this, cx| {
                        if let Some(change) = this.adjusting {
                            this.adjust(change, event.position.x.into());
                            cx.notify();
                        }
                    });
                });
                win.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                        return;
                    }
                    let _ = entity.update(cx, |this, cx| {
                        this.finish_drag(Some(event.position.x.into()), cx)
                    });
                });
            },
        )
        .absolute()
        .inset_0();
        div()
            .id(id)
            .flex()
            .relative()
            .items_center()
            .flex_1()
            .min_w_0()
            .h(px(26.))
            .cursor_pointer()
            .mx(px(5.))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(4.))
                    .rounded_full()
                    .bg(rgba(0xffffff38))
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .w(relative(value))
                            .bg(rgb(color)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(relative(value))
                            .top(px(-4.))
                            .ml(px(-6.))
                            .size(px(12.))
                            .rounded_full()
                            .bg(rgb(0xffffff))
                            .shadow_sm(),
                    ),
            )
            .child(observer)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    let (left, width) = bounds.get();
                    if width <= 0. {
                        return;
                    }
                    let change = Adjustment {
                        parameter,
                        left,
                        width,
                    };
                    this.adjusting = Some(change);
                    this.adjust(change, e.position.x.into());
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, e: &MouseUpEvent, _, cx| {
                    this.finish_drag(Some(e.position.x.into()), cx)
                }),
            )
    }
    pub fn finish_drag(&mut self, x: Option<f32>, cx: &mut Context<Self>) {
        if let Some(change) = self.adjusting.take() {
            if let Some(x) = x {
                self.adjust(change, x);
            }
            match change.parameter {
                Parameter::Volume => self.persist(),
                Parameter::Transparency => self.save_finish(),
            }
            cx.notify();
        }
    }
}
