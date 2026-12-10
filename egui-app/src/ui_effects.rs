//! Shared presentation-only effect curves and timing policies.
//! Callers own target identity, accepted model changes, layout, and interaction.
//! No effect may commit a business action or alter a control's hit rectangle.
use eframe::egui::{self,Color32,Context};
use std::time::Duration;

// Distinct approved timing profiles, not a single universal hover delay.
pub(crate) const SOURCE_LINK_ENTER:Duration=Duration::from_millis(50);
pub(crate) const SOURCE_LINK_EXIT:Duration=Duration::from_millis(150);
pub(crate) const ORDER_PREVIEW_ENTER:Duration=Duration::from_millis(250);
pub(crate) const ORDER_PREVIEW_EXIT:Duration=Duration::from_millis(250);
pub(crate) const ORDER_ROW_ENTER:Duration=Duration::from_millis(100);
pub(crate) const ORDER_ROW_EXIT:Duration=Duration::from_millis(150);
pub(crate) const NAVIGATION_FEEDBACK_SECONDS:f64=0.7;

/// Normalized linear progress. Motion durations are positive by construction.
pub(crate) fn progress(now:f64,started:f64,duration:f64)->f32{
    ((now-started)/duration).clamp(0.0,1.0) as f32
}
pub(crate) fn ease_out_cubic(t:f32)->f32{
    let t=t.clamp(0.0,1.0);
    1.0-(1.0-t).powi(3)
}
pub(crate) fn ease_lerp(a:f32,b:f32,t:f32)->f32{
    a+(b-a)*ease_out_cubic(t)
}

/// The approved category motion length, independent of which tree hosts it.
pub(crate) fn category_motion_ms(depth:usize)->f64{
    (450+depth.saturating_sub(1).min(4)*150).min(1000) as f64
}

/// One-shot quadratic decay on the existing egui frame clock. The caller
/// decides when an accepted change starts/cancels the deadline.
pub(crate) fn fade_out_quadratic(ctx:&Context,until:&mut Option<f64>,now:f64,duration:f64)->f32{
    let remaining=until.map(|end|((end-now)/duration).clamp(0.0,1.0) as f32).unwrap_or(0.0);
    if remaining>0.0{ctx.request_repaint();}
    else{*until=None;}
    remaining*remaining
}

/// Blend only the supplied semantic colors. Theme retains palette ownership.
pub(crate) fn blend_color(rest:Color32,accent:Color32,strength:f32)->Color32{
    Color32::from(egui::lerp(egui::Rgba::from(rest)..=egui::Rgba::from(accent),strength))
}

/// Reuse egui's clipped height transition for an explicitly expandable body.
/// The caller remains authoritative for open/closed state. Hover-only clones
/// bypass the transition, so their fixed overlay anchor and timing stay intact.
pub(crate) fn disclosure_body(ui:&mut egui::Ui,id:egui::Id,open:bool,preview:bool,
    render:impl FnOnce(&mut egui::Ui)){
    if preview{
        if open{render(ui);}
        return;
    }
    let mut state=egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(),id,open);
    state.set_open(open);
    let _=state.show_body_unindented(ui,render);
}
