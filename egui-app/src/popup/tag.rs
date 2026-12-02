//! Shared tag block geometry. Read-only and removable tags differ only
//! by the reserved action slot and the caller's display policy.
use crate::ui_layout::geometry::SharedPainterClipExt as _;
use crate::ui_layout::geometry::SharedAllocationExt as _;
use eframe::egui::{self,Rect,Response,Sense,Ui,Vec2};
use crate::{theme,typography};

pub(crate) struct TagChip{
    frame:egui::Frame,
    galley:std::sync::Arc<egui::Galley>,
    inset:Vec2,
    action_width:f32,
    minimum_content_height:f32,
}
impl TagChip{
    pub(crate) fn new(ui:&Ui,text:&str,removable:bool)->Self{
        let frame=super::modal_nested_role_frame(super::ModalNestedRole::CompactTag);
        let inset=Vec2::new(frame.inner_margin.left as f32+frame.stroke.width,
            frame.inner_margin.top as f32+frame.stroke.width);
        Self{frame,galley:typography::management_control_text_galley(ui,text,theme::text_ink(theme::TextRole::Value,theme::TextState::Normal)),
            inset,action_width:if removable{theme::MANAGEMENT_DATE_NAV_BUTTON_WIDTH+theme::SPACE_4}else{0.0},
            minimum_content_height:theme::MANAGEMENT_DATE_NAV_BUTTON_WIDTH}
    }
    /// In a sentence, the glyph baseline owns the immutable chip height;
    /// only an optional chip with a remove action reserves the action slot.
    pub(crate) fn inline(ui:&Ui,text:&str,removable:bool)->Self{
        let mut chip=Self::new(ui,text,removable);
        chip.frame=theme::role_surface_frame(theme::SurfaceRole::RaisedInset,theme::VisualState::Normal,theme::CONTROL_RADIUS)
            .inner_margin(egui::Margin::symmetric(theme::SPACE_4 as i8,0));
        chip.inset=Vec2::new(chip.frame.inner_margin.left as f32+chip.frame.stroke.width,
            chip.frame.inner_margin.top as f32+chip.frame.stroke.width);
        if !removable{chip.minimum_content_height=chip.galley.size().y;}
        chip
    }
    pub(crate) fn size(&self)->Vec2{
        Vec2::new(self.galley.size().x.ceil()+self.action_width+2.0*self.inset.x,
            self.minimum_content_height+2.0*self.inset.y)
    }
    /// Removal hit area is owned by the shared chip, not the caller.
    /// Only removable chips reserve this trailing slot.
    pub(crate) fn remove_rect(&self,rect:Rect)->Rect{
        let icon=theme::MANAGEMENT_DATE_NAV_BUTTON_WIDTH;
        let inner=rect.shrink2(self.inset);
        Rect::from_center_size(
            egui::pos2(inner.right()-icon*0.5,rect.center().y),Vec2::splat(icon))
    }
    pub(crate) fn paint(&self,ui:&Ui,rect:Rect,clip:Rect)->Rect{
        let clip=clip.intersect(ui.clip_rect());
        let painter=ui.painter().with_shared_clip(clip);
        theme::paint_bordered_surface(&painter,rect,self.frame.corner_radius,self.frame.fill,self.frame.stroke.color);
        let inner=rect.shrink2(self.inset);
        let label=Rect::from_min_max(inner.min,egui::pos2(inner.right()-self.action_width,inner.bottom()));
        let pos=egui::pos2(label.left(),label.center().y-self.galley.size().y*0.5);
        painter.with_shared_clip(label.intersect(clip)).galley(pos,self.galley.clone(),theme::text_ink(theme::TextRole::Value,theme::TextState::Normal));
        label
    }
}
pub(crate) fn removable_tag_chip(ui:&mut Ui,tag:&str)->Response{
    let visible=if tag.chars().count()>22{
        format!("{}…",tag.chars().take(22).collect::<String>())
    }else{tag.to_owned()};
    let chip=TagChip::new(ui,&visible,true);
    let (rect,_)=ui.shared_allocate_exact_size(chip.size(),Sense::hover());
    let label_rect=chip.paint(ui,rect,ui.clip_rect());
    let label=ui.interact(label_rect,ui.make_persistent_id(("tag-label",tag)),Sense::hover());
    #[cfg(test)]
    crate::ui_test_support::record_highlight_target("tag label",label.rect,ui.clip_rect());
    crate::ui_primitives::shortened_text_tooltip(label,&visible,tag);
    let icon_rect=chip.remove_rect(rect);
    let response=crate::button::remove_at_response(
        ui,icon_rect,ui.make_persistent_id(("tag-remove",tag)),true);
    let response=crate::ui_primitives::overflow_tooltip(response,true,"태그 삭제");
    #[cfg(test)]
    {
        crate::ui_test_support::record("tag chip",rect);
        crate::ui_test_support::record("tag label",label_rect);
        crate::ui_test_support::record("tag remove",response.rect);
    }
    response
}
