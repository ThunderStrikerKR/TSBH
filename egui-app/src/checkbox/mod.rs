//! Shared checkbox rendering and fixed list/table placement; callers own selection.
use crate::ui_layout::geometry::SharedUiClipExt as _;
use crate::ui_layout::geometry::SharedAllocationExt as _;
use crate::ui_layout::geometry::{AlignedUiBuilderExt as _,CardWidthPolicy,UiWidthPolicyExt as _};
use eframe::egui::{self,Align,Layout,Rect,Response,Ui,Vec2};
use crate::theme;
/**
 * Shared management-table checkbox placement.
 *
 * `cell` is the complete first-column rectangle (44pt Freight, 48pt Excel,
 * or another approved width). `vertical_area` is the 42pt data-row rect,
 * or the fixed header's text area excluding its inner 2pt bottom outline.
 * The checkbox always follows Freight Assignment's centered 36pt/34pt
 * hit-box policy rather than a caller-specific `shrink2` or `Ui::put`.
 */
fn management_table_checkbox_rect(
    cell:Rect,vertical_area:Rect,icon_width:f32,icon_spacing:f32
)->Rect{
    debug_assert!(icon_width>=0.0&&icon_spacing>=0.0);
    egui::Rect::from_center_size(
        egui::pos2(cell.center().x,vertical_area.center().y),
        egui::vec2(
            icon_width+icon_spacing,
            vertical_area.height().min(theme::INPUT_HEIGHT)
        )
    )
}

/// Render either a fixed-header select-all checkbox or a body-row checkbox
/// with identical centering, clipping, stable identity and enabled semantics.
/// Keep selection business rules at the call site.
pub(crate) fn management_table_checkbox(
    ui:&mut Ui,cell:Rect,vertical_area:Rect,
    checked:&mut bool,enabled:bool,id:impl std::hash::Hash
)->Response {
    let rect=management_table_checkbox_rect(
        cell,vertical_area,ui.spacing().icon_width,ui.spacing().icon_spacing
    );
    let rect=crate::ui_layout::geometry::aligned_rect(rect);
    let clip=cell.intersect(vertical_area).intersect(ui.clip_rect());
    let mut builder=egui::UiBuilder::new()
        .id_salt(id)
        .aligned_max_rect(rect)
        .layout(egui::Layout::left_to_right(egui::Align::Center));
    if !enabled {
        builder=builder.disabled();
    }
    ui.scope_builder(builder,|control|{
        control.restrict_shared_clip(clip);
        checkbox(control,checked,"",true)
    }).inner
}

/// Shared checkbox control. The caller owns the checked state and its
/// business transition; enabled state, widget construction and future visual
/// policy are centralized here.
pub(crate) fn checkbox(
    ui:&mut Ui,checked:&mut bool,label:&str,enabled:bool
)->Response{
    // Scope native widget visuals to this control. Keep native hit testing,
    // keyboard handling, text layout and disabled-state dimming unchanged.
    let original_style=ui.style().clone();
    if *checked&&enabled&&ui.is_enabled(){
        crate::highlight::checked_checkbox(ui);
    }
    let response=ui.add_enabled(enabled,egui::Checkbox::new(checked,label));
    ui.set_style(original_style);
    if response.changed(){ui.ctx().request_repaint();}
    #[cfg(test)]
    crate::ui_test_support::record_control_response("checkbox",&response,ui.clip_rect(),None);
    crate::floating_notice::remember_response(ui.ctx(),&response);
    response
}

// Single density owner for compact native rendering and form reservation.
const COMPACT_CHOICE_ROW_HEIGHT:f32=theme::SPACE_24;
const COMPACT_CHOICE_ROW_GAP:f32=theme::SPACE_4;

/// Compact form choices are one semantic group, not separate 36pt inputs.
/// Only the child inherits this density. Native checkbox painting, IDs and
/// permissions remain owned by checkbox(); table and single-field roles
/// keep their existing dimensions.
pub(crate) fn compact_group<R>(ui:&mut Ui,render:impl FnOnce(&mut Ui)->R)->R{
    ui.with_layout(Layout::top_down(Align::Min),|group|{
        group.spacing_mut().interact_size.y=COMPACT_CHOICE_ROW_HEIGHT;
        group.spacing_mut().item_spacing.y=COMPACT_CHOICE_ROW_GAP;
        render(group)
    }).inner
}

// Plain short-caption form choices have a compact footprint. Do not reuse
// this policy for full-width list rows or checkbox/quantity composites.
const COMPACT_CHOICE_COLUMN_MIN_WIDTH:f32=112.0;
const COMPACT_CHOICE_COLUMN_GAP:f32=theme::SPACE_8;

fn compact_choice_column_width(ctx:&egui::Context,style:&egui::Style,labels:&[&str])->f32{
    let spacing=&style.spacing;
    labels.iter().map(|label|{
        let galley=egui::WidgetText::from(*label).into_galley_impl(ctx,style,
            egui::text::TextWrapping::no_max_width(),egui::TextStyle::Button.into(),Align::Min);
        (galley.size().x+spacing.icon_width+spacing.icon_spacing+2.0*spacing.button_padding.x)
            .max(spacing.interact_size.x).ceil()
    }).fold(COMPACT_CHOICE_COLUMN_MIN_WIDTH,f32::max)
}

/// Return columns, occupied width and row height budget. The native
/// renderer and the pre-window form reservation use this same calculation.
pub(crate) fn compact_choice_layout(ctx:&egui::Context,style:&egui::Style,
    available:f32,labels:&[&str])->(usize,f32,f32){
    if labels.is_empty(){return (1,0.0,0.0);}
    let column=compact_choice_column_width(ctx,style,labels);
    let columns=if labels.len()>1&&crate::ui_layout::geometry::pair_fits(
        available,column,COMPACT_CHOICE_COLUMN_GAP){2}else{1};
    let width=if columns==2{2.0*column+COMPACT_CHOICE_COLUMN_GAP}else{column.min(available.max(0.0))};
    let rows=labels.len().div_ceil(columns);
    let height=rows as f32*COMPACT_CHOICE_ROW_HEIGHT+rows.saturating_sub(1) as f32*COMPACT_CHOICE_ROW_GAP;
    (columns,width,height)
}

/// Two compact, left-aligned columns instead of dividing the whole value
/// area. All selection storage remains in the caller's original order.
pub(crate) fn compact_choice_group(ui:&mut Ui,selected:&mut [bool],labels:&[&str],enabled:bool){
    assert_eq!(selected.len(),labels.len());
    if labels.is_empty(){return;}
    let (columns,width,_)=compact_choice_layout(ui.ctx(),ui.style(),ui.available_width(),labels);
    compact_group(ui,|group|{
        group.apply_shared_width(CardWidthPolicy::Fixed,width);
        group.spacing_mut().item_spacing.x=COMPACT_CHOICE_COLUMN_GAP;
        let draw=|pane:&mut Ui,selected:&mut [bool],start:usize,step:usize|{
            for index in (start..labels.len()).step_by(step){
                pane.push_id(index,|cell|checkbox(cell,&mut selected[index],labels[index],enabled));
            }
        };
        if columns==2{
            group.columns(2,|cols|{
                draw(&mut cols[0],selected,0,2);
                draw(&mut cols[1],selected,1,2);
            });
        }else{
            draw(group,selected,0,1);
        }
    });
}

/// One full-width, fixed-height checkbox-list row with stable identity.
/// The row layout is shared while the caller retains domain-specific updates.
pub(crate) fn checkbox_list_row(
    ui:&mut Ui,id:impl std::hash::Hash,
    checked:&mut bool,label:&str,enabled:bool,height:f32
)->Response{
    ui.shared_allocate_ui_with_layout(
        Vec2::new(ui.available_width(),height),
        Layout::left_to_right(Align::Center),
        |row|{
            row.push_id(id,|cell|{
                checkbox(cell,checked,label,enabled)
            }).inner
        }
    ).inner
}


#[cfg(test)]
mod regression_tests;

#[cfg(test)]
mod private_api_contract_table_checkbox_is_centered_for_freight_and_excel_column_widths {
    use super::*;

    #[test]
    fn table_checkbox_is_centered_for_freight_and_excel_column_widths(){
        // The 44pt and 48pt first columns differ in width but NOT their
        // widget-centering rule; no 8pt/4pt shrink offsets are permitted.
        for width in [44.0,48.0] {
            let cell=Rect::from_min_size(
                egui::pos2(100.0,200.0),Vec2::new(width,42.0)
            );
            let rect=management_table_checkbox_rect(cell,cell,18.0,4.0);
            assert_eq!(rect.center(),cell.center());
            assert_eq!(rect.height(),theme::INPUT_HEIGHT);
            assert_eq!(rect.width(),22.0);
            assert_eq!(rect.left()-cell.left(),cell.right()-rect.right());
            assert_eq!(rect.top()-cell.top(),cell.bottom()-rect.bottom());
            assert!(cell.contains(rect.min)&&cell.contains(rect.max));
        }
    }

    #[test]
    fn table_header_checkbox_is_centered_above_inner_two_point_rule(){
        let first_col=Rect::from_min_size(
            egui::pos2(100.0,300.0),Vec2::new(48.0,36.0)
        );
        let text_area=Rect::from_min_max(
            egui::pos2(0.0,300.0),
            egui::pos2(600.0,336.0-theme::MANAGEMENT_TABLE_HEADER_OUTLINE_HEIGHT)
        );
        let rect=management_table_checkbox_rect(first_col,text_area,18.0,4.0);
        assert_eq!(rect.center().x,first_col.center().x);
        assert_eq!(rect.center().y,text_area.center().y);
        assert_eq!(rect.height(),34.0);
        assert_eq!(rect.bottom(),text_area.bottom());
        assert_eq!(rect.left()-first_col.left(),first_col.right()-rect.right());
        assert!(rect.bottom()<=first_col.bottom()-theme::MANAGEMENT_TABLE_HEADER_OUTLINE_HEIGHT);
    }
}
