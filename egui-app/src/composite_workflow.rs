//! Shared workflow card and shipment detail presentation.
use crate::ui_layout::geometry::SharedPainterClipExt as _;
use crate::ui_layout::geometry::SharedAllocationExt as _;
use crate::ui_layout::geometry::UiWidthPolicyExt as _;
use eframe::egui::{self,Color32,Id,Pos2,Rect,Response,Sense,Ui,Vec2};
use crate::{theme,typography};
use crate::ui_primitives::text_exceeds_rect;
use crate::card::paint_shipment_detail_surface;
use crate::table::{paint_table_galley,shipment_detail_cells,shipment_detail_product_galley,shipment_detail_block_height,paint_shipment_detail_products,workflow_shipment_columns};
#[cfg(test)]
use crate::table::management_inline_list_table_header;

const STEP_NAMES:[&str;4]=["주문 확인","운임 적용","계좌 안내","입금 확인"];

/// The base card and its foreground hover preview are both painted within
/// the same frame. Their interactive widgets MUST have different IDs:
/// reusing one ID in Background and Foreground panics in egui 0.33.
pub(crate) fn workflow_widget_id(kind:&'static str,order_id:&str,in_preview:bool)->Id{
    Id::new((kind,order_id,in_preview))
}

/// Reserve the common 6pt left and right inset for BOTH compact rows.
/// Their horizontal inset matches the 6pt vertical control clearance.
fn workflow_row_content(rect:Rect)->Rect{
    rect.shrink2(Vec2::new(theme::WORKFLOW_CARD_PADDING_X,0.0))
}
fn workflow_cell(x:f32,width:f32,row:Rect)->Rect{
    Rect::from_min_size(Pos2::new(x,row.top()),Vec2::new(width.max(0.0),row.height()))
}
/// The signal group and ALL four buttons use the exact same vertical inset.
/// Top and lower bands are both 42pt; a 30pt control is inset 6pt per side.
/// Avoid screen-local y-offsets which previously made the rows unbalanced.
fn workflow_control_rect(cell:Rect)->Rect{
    let inner=cell.shrink2(Vec2::new(0.0,theme::WORKFLOW_CONTROL_VERTICAL_INSET));
    debug_assert!((inner.height()-theme::WORKFLOW_AUX_CONTROL_HEIGHT).abs()<0.01);
    debug_assert!((theme::WORKFLOW_ACTION_ROW_HEIGHT-inner.height()).abs()<0.01);
    debug_assert!((theme::WORKFLOW_SIGNAL_BLOCK_HEIGHT-inner.height()).abs()<0.01);
    inner
}
/// Manually measured Hangul ellipsis: truncation must not alter the position
/// of four signal lamps or the management controls beside the dealer name.
fn workflow_title_fit(ui:&Ui,title:&str,width:f32)->String{
    if width<=0.0{return String::new();}
    if typography::workflow_dealer_galley(ui,title).size().x<=width{
        return title.to_owned();
    }
    let mut prefix=title.to_owned();
    while !prefix.is_empty(){
        prefix.pop();
        let proposal=format!("{prefix}…");
        if typography::workflow_dealer_galley(ui,&proposal).size().x<=width{
            return proposal;
        }
    }
    if typography::workflow_dealer_galley(ui,"…").size().x<=width{
        "…".to_owned()
    }else{String::new()}
}
/// Draw one fixed-size action with its own collision-free pointer ID.
/// Preview controls carry their own IDs and dispatch the SAME authorized
/// operations as the base card; they never mutate state while painting.
fn workflow_auxiliary_at(
    ui:&mut Ui,id:&str,rect:Rect,
    action:crate::button::WorkflowAuxiliaryAction,
    enabled:bool,in_preview:bool
)->egui::Response{
    let kind=match action{
        crate::button::WorkflowAuxiliaryAction::Manage=>"manage",
        crate::button::WorkflowAuxiliaryAction::Delete=>"delete",
        crate::button::WorkflowAuxiliaryAction::PreviousStage=>"undo",
    };
    crate::button::workflow_fixed_action(
        ui,Id::new(("workflow-aux",id,kind,in_preview)),rect,
        crate::button::WorkflowFixedAction::Auxiliary(action),enabled
    )
}
/// One allocated 85pt rectangle, not three independent egui allocations.
/// The divider position and both 42pt band bounds come from this same rect.
/// This makes 6pt margins above/below every 30pt control deterministic.
fn workflow_compact_band_rects(rect:Rect)->(Rect,Rect,Rect){
    let upper=Rect::from_min_size(
        rect.min,Vec2::new(rect.width(),theme::WORKFLOW_TITLE_HEIGHT)
    );
    let divider=Rect::from_min_size(
        Pos2::new(rect.left(),upper.bottom()),
        Vec2::new(rect.width(),theme::WORKFLOW_BAND_DIVIDER_HEIGHT)
    );
    let lower=Rect::from_min_size(
        Pos2::new(rect.left(),divider.bottom()),
        Vec2::new(rect.width(),theme::WORKFLOW_BOTTOM_HEIGHT)
    );
    debug_assert!((lower.bottom()-rect.bottom()).abs()<0.01);
    (upper,divider,lower)
}
fn compact_band_height()->f32{
    theme::WORKFLOW_TITLE_HEIGHT+theme::WORKFLOW_BAND_DIVIDER_HEIGHT+theme::WORKFLOW_BOTTOM_HEIGHT
}
pub(crate) fn workflow_compact_rows(ui:&mut Ui)->(Rect,Rect){
    let total=compact_band_height();
    let (card,_)=ui.shared_allocate_exact_size(
        Vec2::new(ui.available_width(),total),egui::Sense::hover()
    );
    let (upper,divider,lower)=workflow_compact_band_rects(card);
    let divider=workflow_row_content(divider);
    crate::card::paint_workflow_band_divider(ui,divider);
    // The enclosing rounded card owns both bands' background.
    (upper,lower)
}
/// All five upper controls occupy stable x positions at every card width.
/// The 1920×1080 reference card (394pt outer) gets a 164pt dealer slot and
/// a trailing 192pt signal/manage/delete group. The lower stage/undo group
/// is also 192pt, and every horizontal inter-control gap is precisely 6pt.
/// Long dealer names are clipped inside their OWN slot.
pub(crate) struct HeaderActions {
    pub(crate) title: egui::Response,
    pub(crate) manage: bool,
    pub(crate) delete: bool,
}
/// Before dealer confirmation all four slots have neutral outlines only.
/// Once the dealer is confirmed, the first pending order stage is active.
fn workflow_signal_palette(stages:Option<[bool;4]>,index:usize)->(egui::Color32,egui::Color32){
    use theme::WorkflowSignalRole;
    theme::workflow_signal_colors(match stages{
        None=>WorkflowSignalRole::Empty,
        Some([false,false,false,false]) if index!=0=>WorkflowSignalRole::Empty,
        Some(stages) if stages[index]=>WorkflowSignalRole::Done,
        Some(stages) if stages.iter().position(|done|!*done)==Some(index)=>WorkflowSignalRole::Current,
        _=>WorkflowSignalRole::Pending,
    })
}

pub(crate) fn workflow_header(
    ui:&mut Ui,row:Rect,id:&str,title:&str,open:bool,stages:Option<[bool;4]>,
    in_preview:bool,can_manage:bool,can_delete:bool,allow_title_tooltip:bool
)->HeaderActions{
    let content=workflow_row_content(row);
    let gap=theme::WORKFLOW_CARD_SLOT_GAP;
    let toggle=theme::WORKFLOW_TOGGLE_ICON_WIDTH;
    let fixed=toggle+theme::WORKFLOW_SIGNAL_WIDTH
        +theme::WORKFLOW_MANAGE_WIDTH+theme::WORKFLOW_TRASH_WIDTH+4.0*gap;
    let title_width=(content.width()-fixed).max(0.0);
    let arrow=workflow_cell(content.left(),toggle,row);
    let title_rect=workflow_cell(arrow.right()+gap,title_width,row);
    let signal=workflow_cell(title_rect.right()+gap,theme::WORKFLOW_SIGNAL_WIDTH,row);
    let manage=workflow_cell(signal.right()+gap,theme::WORKFLOW_MANAGE_WIDTH,row);
    let delete=workflow_cell(manage.right()+gap,theme::WORKFLOW_TRASH_WIDTH,row);
    debug_assert!((content.right()-delete.right()).abs()<=0.01);
    debug_assert!((manage.left()-signal.right()-gap).abs()<=0.01);
    debug_assert!((delete.left()-manage.right()-gap).abs()<=0.01);

    let text_rect=Rect::from_min_max(
        Pos2::new(title_rect.left()+theme::WORKFLOW_TITLE_LEADING_INSET,title_rect.top()),
        Pos2::new((title_rect.right()-theme::WORKFLOW_TITLE_TRAILING_INSET).max(title_rect.left()+theme::WORKFLOW_TITLE_LEADING_INSET),
            title_rect.bottom()),
    );
    // Fit the actual allocated title slot; never limit by character count.
    // Full text is available only when the measured glyphs overflow.
    let title_ink_width=text_rect.width();
    let visible=workflow_title_fit(ui,title,title_ink_width);
    let galley=typography::workflow_dealer_galley(ui,&visible);
    ui.painter().with_shared_clip(text_rect).galley(
        Pos2::new(text_rect.left(),text_rect.center().y-galley.size().y/2.0),
        galley,theme::text_ink(theme::TextRole::Value,theme::TextState::Normal)
    );
    let title_response=crate::button::disclosure_at(ui,arrow.union(title_rect),
        workflow_widget_id("workflow-header",id,in_preview),arrow.center(),None,
        open,allow_title_tooltip&&visible!=title,title,crate::highlight::Geometry::Control);

    let block=workflow_control_rect(signal);
    theme::paint_bordered_surface(ui.painter(),block,theme::WORKFLOW_SIGNAL_BLOCK_RADIUS,
        theme::surface_palette(theme::SurfaceRole::WorkflowSignalBlock,theme::VisualState::Normal).fill,theme::surface_palette(theme::SurfaceRole::WorkflowSignalBlock,theme::VisualState::Normal).border);
    let lamp_width=theme::WORKFLOW_SIGNAL_SIZE;
    let lamp_height=theme::WORKFLOW_SIGNAL_HEIGHT;
    let lamp_span=lamp_width*STEP_NAMES.len() as f32
        +theme::WORKFLOW_SIGNAL_GAP*(STEP_NAMES.len()-1) as f32;
    for index in 0..STEP_NAMES.len(){
        let center=Pos2::new(
            block.left()+(block.width()-lamp_span)/2.0+lamp_width/2.0
                +index as f32*(lamp_width+theme::WORKFLOW_SIGNAL_GAP),
            block.center().y
        );
        let lamp=Rect::from_center_size(center,Vec2::new(lamp_width,lamp_height));
        let (fill,border)=workflow_signal_palette(stages,index);
        theme::paint_bordered_surface(ui.painter(),lamp,theme::WORKFLOW_SIGNAL_RADIUS,fill,border);
    }
    let manage_clicked=workflow_auxiliary_at(
        ui,id,workflow_control_rect(manage),
        crate::button::WorkflowAuxiliaryAction::Manage,
        can_manage,in_preview
    ).clicked();
    let delete_clicked=workflow_auxiliary_at(
        ui,id,workflow_control_rect(delete),
        crate::button::WorkflowAuxiliaryAction::Delete,
        can_delete,in_preview
    ).clicked();
    HeaderActions{
        title:title_response,manage:manage_clicked,delete:delete_clicked
    }
}
/// Compact one-touch button, 154×30pt at the 1080p reference, preserving
/// every stage label including "계좌 재안내 완료" without shrinking text.
/// This uses the shared Emphasized/disabled palette and 13pt action type,
/// but not egui's minimum text padding (which could enlarge the rectangle).
/// egui can replace a pending card's base widget with its foreground
/// hover-preview clone between pointer-down and pointer-up. The widget ID then
/// changes during one physical click, so Response::clicked() can lose it.
/// Recover that release only when it lands inside this exact control AND the
/// control's layer is the topmost layer at the pointer (never click through a
/// modal or another foreground window).
fn primary_release_inside(ui:&Ui,rect:Rect)->bool{
    let ctx=ui.ctx();
    let press_origin_id=Id::new("bando-workflow-primary-press-origin");
    let (pressed,released,clicked,origin,release_pos)=ctx.input(|input|{
        (
            input.pointer.button_pressed(egui::PointerButton::Primary),
            input.pointer.button_released(egui::PointerButton::Primary),
            input.pointer.button_clicked(egui::PointerButton::Primary),
            input.pointer.press_origin(),
            input.pointer.interact_pos()
        )
    });
    if pressed{
        ctx.data_mut(|data|data.insert_temp(press_origin_id,origin));
    }
    if !released{return false;}
    if !clicked{
        ctx.data_mut(|data|data.insert_temp(press_origin_id,None::<Pos2>));
        return false;
    }
    let Some(pos)=release_pos.filter(|pos|
        rect.contains(*pos) && ctx.layer_id_at(*pos)==Some(ui.layer_id())
    )else{return false;};
    let origin=ctx.data_mut(|data|{
        let origin=data.get_temp::<Option<Pos2>>(press_origin_id).flatten();
        data.insert_temp(press_origin_id,None::<Pos2>);
        origin
    });
    origin.is_some_and(|start|rect.contains(start)) && rect.contains(pos)
}
fn workflow_primary_at(
    ui:&mut Ui,id:&str,rect:Rect,text:&str,enabled:bool,in_preview:bool
)->(egui::Response,bool){
    let response=crate::button::workflow_fixed_action(
        ui,workflow_widget_id("workflow-stage-button",id,in_preview),rect,
        crate::button::WorkflowFixedAction::Stage(text),enabled
    );
    let clicked=enabled && (response.clicked() || primary_release_inside(ui,rect));
    (response,clicked)
}
/// The lower band is a true full-bleed #292929 surface. Shipping and money
/// share the bottom glyph edge, VAT appears above the amount only when used.
/// At the 394pt 1080p reference: shipping 44, price 132, one-touch 154,
/// undo 32, and gaps 6×3. Signal block left aligns to one-touch left;
/// delete and undo share a right edge. Currency text has 10pt clearance to
/// the one-touch button (6pt slot gap + 4pt inner ink inset).
pub(crate) fn workflow_action_line(
    ui:&mut Ui,lower:Rect,id:&str,shipments:usize,total:Option<i64>,
    vat:Option<&str>,button_text:Option<&str>,enabled:bool,
    undo_enabled:bool,in_preview:bool,payment_emphasis:bool,idle_caption:Option<&str>
)->(bool,bool,bool){
    let content=workflow_row_content(lower);
    let gap=theme::WORKFLOW_CARD_SLOT_GAP;
    let ship_width=theme::WORKFLOW_SHIPPING_WIDTH;
    let action_width=theme::WORKFLOW_CONTROL_WIDTH;
    let undo_width=theme::WORKFLOW_UNDO_WIDTH;
    let price_width=(content.width()-ship_width-action_width-undo_width-3.0*gap)
        .max(0.0);
    let shipping=workflow_cell(content.left(),ship_width,lower);
    let price=workflow_cell(shipping.right()+gap,price_width,lower);
    let action=workflow_cell(price.right()+gap,action_width,lower);
    let undo=workflow_cell(action.right()+gap,undo_width,lower);
    debug_assert!((content.right()-undo.right()).abs()<=0.01);
    debug_assert!((undo.left()-action.right()-gap).abs()<=0.01);
    // signal + manage + delete total width matches one-touch + undo.
    let upper_right_width=theme::WORKFLOW_SIGNAL_WIDTH
        +theme::WORKFLOW_MANAGE_WIDTH+theme::WORKFLOW_TRASH_WIDTH+2.0*gap;
    let lower_right_width=action_width+undo_width+gap;
    debug_assert!((upper_right_width-lower_right_width).abs()<=0.01);
    let shipping_text=format!("배송 {shipments}건");
    let amount=total.map(crate::display_format::display_won)
        .unwrap_or_else(||"금액 미확정".to_owned());
    workflow_compact_summary(ui,shipping,price,&shipping_text,&amount,
        vat,payment_emphasis,theme::TextState::value(total.is_some()),
        workflow_widget_id("workflow-shipping",id,in_preview),
        workflow_widget_id("workflow-money",id,in_preview));

    // A pending dealer match is automatic. The existing disabled controls
    // show the next action without creating a new business transition.
    if let Some(text)=button_text {
        let (response,clicked)=workflow_primary_at(
            ui,id,workflow_control_rect(action),text,enabled,in_preview
        );
        let undo_response=workflow_auxiliary_at(
            ui,id,workflow_control_rect(undo),
            crate::button::WorkflowAuxiliaryAction::PreviousStage,
            undo_enabled,in_preview
        );
        let undo_clicked=undo_response.clicked();
        if clicked{crate::floating_notice::action_rect(ui.ctx(),"reception.workflow",response.rect);}
        if undo_clicked{crate::floating_notice::clicked(ui.ctx(),"reception.workflow",&undo_response);}
        (clicked,response.hovered(),undo_clicked)
    }else{
        if let Some(caption)=idle_caption{
            workflow_idle_caption(ui,action,caption);
        }
        (false,false,false)
    }
}
/// Compact cards have an exact fixed extent, including the frame stroke.
pub(crate) fn compact_card_height()->f32{
    compact_band_height()+2.0*theme::SOFT_DIVIDER_WIDTH
}

/// Compact workflow money uses the shared semantic font and one-touch
/// geometry. The allocated price slot, rather than its text clip, bounds
/// the highlight so the currency suffix retains the same 4pt clearance.
fn workflow_compact_money(
    ui:&Ui,price:Rect,price_ink:Rect,bottom_y:f32,amount:&str,emphasis:bool,state:theme::TextState
)->bool{
    let color=if emphasis{crate::theme::one_touch_palette().text}else{theme::text_ink(theme::TextRole::Value,state)};
    let galley=ui.painter().layout_no_wrap(
        amount.to_owned(),typography::data_value_font(
            typography::DataValueKind::Money,typography::DataValueContext::CompactCard
        ),color
    );
    let pos=egui::pos2(price_ink.right()-galley.size().x,bottom_y-galley.size().y);
    let bounds=Rect::from_min_size(pos,galley.size());
    let highlight=crate::one_touch::value_rect(bounds,price);
    if emphasis{crate::one_touch::background(ui,highlight);}
    let clip=price_ink.intersect(ui.clip_rect());
    let clipped=text_exceeds_rect(galley.size(),clip);
    ui.painter().with_shared_clip(clip).galley(pos,galley,color);
    if emphasis{crate::one_touch::outline(ui,highlight);}
    clipped
}

/// Compact lower-band summary owns the price ink, shared baseline and
/// VAT anchor; the board supplies the unchanged slots and business values.
fn workflow_compact_summary(ui:&Ui,shipping:Rect,price:Rect,shipping_text:&str,amount:&str,
    vat:Option<&str>,payment_emphasis:bool,state:theme::TextState,shipping_id:egui::Id,money_id:egui::Id){
    let bottom_y=shipping.bottom()-theme::WORKFLOW_SUMMARY_BOTTOM_INSET;

    let ship_galley=ui.painter().layout_no_wrap(
        shipping_text.to_owned(),
        egui::FontId::proportional(typography::WORKFLOW_VAT_FONT_SIZE),
        theme::text_ink(theme::TextRole::Label,theme::TextState::Normal)
    );
    let shipping_clipped=crate::ui_primitives::text_exceeds_rect(ship_galley.size(),shipping.intersect(ui.clip_rect()));
    ui.painter().with_shared_clip(shipping).galley(
        egui::Pos2::new(shipping.left(),bottom_y-ship_galley.size().y),
        ship_galley,theme::text_ink(theme::TextRole::Label,theme::TextState::Normal)
    );
    crate::ui_primitives::overflow_region_tooltip(ui,shipping,
        shipping_id,shipping_clipped,shipping_text);

    // Keep the text clip and the highlight slot distinct; the common
    // renderer preserves the full currency padding within the price slot.
    let price_ink=price.shrink2(Vec2::new(theme::SPACE_4.min(price.width()/2.0),0.0));
    let money_clipped=workflow_compact_money(
        ui,price,price_ink,bottom_y,amount,payment_emphasis,state
    );
    if let Some(vat)=vat{
        let visible=if vat.starts_with('('){vat.to_owned()}
            else{format!("({vat})")};
        let vat_galley=ui.painter().layout_no_wrap(
            visible,egui::FontId::proportional(typography::WORKFLOW_VAT_FONT_SIZE),
            theme::workflow_text_ink(theme::WorkflowTextRole::Vat)
        );
        ui.painter().with_shared_clip(price_ink).galley(
            egui::Pos2::new(price_ink.right()-vat_galley.size().x,price.top()+theme::WORKFLOW_VAT_TOP_INSET),
            vat_galley,theme::workflow_text_ink(theme::WorkflowTextRole::Vat)
        );
    }
    crate::ui_primitives::overflow_region_tooltip(ui,price,
        money_id,money_clipped,amount);
}

/// Noninteractive retail marker occupies the existing unused action slot.
fn workflow_idle_caption(ui:&Ui,rect:Rect,caption:&str){
    let galley=ui.painter().layout_no_wrap(caption.to_owned(),
        egui::FontId::proportional(typography::FONT_METADATA),theme::text_ink(theme::TextRole::Label,theme::TextState::Normal));
    let x=rect.right()-galley.size().x;
    let _=paint_table_galley(ui,rect,x,galley,theme::text_ink(theme::TextRole::Label,theme::TextState::Normal));
}

/// Use the existing semantic numeric/body layout for shipment charges.
fn workflow_freight_text_job(text:&str,ink:Color32)->egui::text::LayoutJob{
    let mut parts=Vec::new();
    for (line_index,line) in text.split('\n').enumerate(){
        if line_index>0{parts.push(("\n",None));}
        for (index,part) in line.split(" / ").enumerate(){
            if index>0{parts.push((" / ",None));}
            if let Some(number)=part.strip_suffix("원"){
                parts.push((number,Some(typography::DataValueKind::Money)));
                parts.push(("원",None));
            }else{parts.push((part,None));}
        }
    }
    let mut job=typography::inline_body_values(&parts);
    for section in &mut job.sections{section.format.color=ink;}
    job
}

/// Keep the expanded shipment detail inset; the compact header and action
/// bands alone are full width. The shared inline table owns its border;
/// the symmetric detail padding is the only separation from the bands.
/// Neither selected nor hover preview changes the surrounding card's fixed geometry.
pub(crate) fn workflow_details<R>(
    ui:&mut Ui,body:impl FnOnce(&mut Ui)->R
)->R{
    ui.add_space(theme::WORKFLOW_CARD_PADDING_Y);
    let result=ui.horizontal(|row|{
        crate::ui_layout::apply_spacing_role(row,crate::ui_layout::SpacingRole::ExplicitHorizontal);
        row.add_space(theme::WORKFLOW_CARD_PADDING_X);
        let width=(row.available_width()-theme::WORKFLOW_CARD_PADDING_X).max(0.0);
        row.vertical(|details|{
            details.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::Fixed,width);
            crate::ui_layout::apply_spacing_role(details,crate::ui_layout::SpacingRole::WorkflowDetail);
            crate::table::inline(details,crate::table::InlineHeader::Shipment,body)
        }).inner
    }).inner;
    ui.add_space(theme::WORKFLOW_CARD_PADDING_Y);
    result
}
/// Native shipment rows share the SAME linked-preview fill, ink and inset
/// border as the source tokens, recipient values and item cells.
/// Orange remains reserved for an explicitly committed workflow selection.
/// The highlight is paint-only: no row height, width or scroll geometry changes.
fn shipment_row_fill(chosen:bool,previewed:bool)->egui::Color32{
    if chosen {
        // A confirmed choice must never be overwritten by a hover preview.
        theme::workflow_selected_row_fill()
    }else if previewed {
        theme::linked_preview_palette().fill
    }else {
        theme::surface_palette(theme::SurfaceRole::WorkflowDetailRow,theme::VisualState::Normal).fill
    }
}
/// Same shipment detail surface, multiline product renderer and cell
/// coordinates as Order History. The owner derives the palette from state.
pub fn workflow_shipment_row(
    ui:&mut Ui,name:&str,summary:&str,chosen:bool,previewed:bool,freight:Option<&str>,freight_emphasis:bool
)->egui::Response{
    let fill=shipment_row_fill(chosen,previewed);
    let outer=ui.available_width();
    let (widths,gap)=workflow_shipment_columns(outer);
    let preview_ink=if chosen{theme::workflow_text_ink(theme::WorkflowTextRole::SelectedRow)}
        else if previewed{theme::linked_preview_palette().text}else{theme::text_ink(theme::TextRole::Value,theme::TextState::Normal)};
    let summary_ink=if chosen{theme::text_ink(theme::TextRole::Value,theme::TextState::Normal)}else{preview_ink};
    let freight_ink=if freight_emphasis{crate::theme::one_touch_palette().text}else{theme::text_ink(theme::TextRole::Value,theme::TextState::Normal)};
    let name_galley=shipment_detail_product_galley(ui,widths[0],name,preview_ink);
    let product_galley=shipment_detail_product_galley(ui,widths[1],summary,summary_ink);
    let freight_text=freight.unwrap_or("—");
    let mut freight_job=workflow_freight_text_job(&freight_text.replace(" / ","\n"),freight_ink);
    freight_job.wrap.max_width=crate::table::workflow_shipment_freight_width(widths[2]);
    freight_job.wrap.break_anywhere=true;
    let freight_galley=ui.fonts_mut(|fonts|fonts.layout_job(freight_job));
    let height=shipment_detail_block_height(name_galley.size().y.max(product_galley.size().y)
        .max(freight_galley.size().y));
    let (block,response)=ui.shared_allocate_exact_size(Vec2::new(outer,height),Sense::hover());
    let [name_rect,product_rect,freight_rect]=shipment_detail_cells(block,&widths,gap);
    if previewed && !chosen{
        // Keep the existing preview fill; the linked outline replaces the
        // ordinary row border rather than layering over it.
        crate::highlight::paint_parts(ui.painter(),block,crate::highlight::Geometry::Shipment,
            Some(fill),crate::highlight::palette(crate::highlight::Role::LinkedPreview).stroke);
    }else{
        paint_shipment_detail_surface(ui,block,fill,chosen);
    }
    paint_shipment_detail_products(ui,name_rect,name_galley,preview_ink);
    paint_shipment_detail_products(ui,product_rect,product_galley,summary_ink);
    let x=crate::table::workflow_shipment_freight_x(freight_rect,freight_galley.size().x);
    let bounds=Rect::from_min_size(
        egui::pos2(x,freight_rect.center().y-freight_galley.size().y/2.0),freight_galley.size());
    let highlight=crate::one_touch::value_rect(bounds,freight_rect);
    if freight_emphasis{crate::one_touch::background(ui,highlight);}
    paint_table_galley(ui,freight_rect,x,freight_galley,freight_ink);
    if freight_emphasis{crate::one_touch::outline(ui,highlight);}
    response
}

#[cfg(test)]
mod workflow_freight_typography_tests{
    use super::*;
    #[test]
    fn nested_shipment_header_uses_master_height_and_shared_detail_columns(){
        let ctx=egui::Context::default();
        typography::install(&ctx);
        theme::install(&ctx);
        let _=ctx.run(egui::RawInput::default(),|ctx|{
            egui::CentralPanel::default().show(ctx,|ui|{
                ui.set_width(390.0);
                let header=management_inline_list_table_header(ui);
                assert_eq!(header.header_rect.height(),theme::MANAGEMENT_TABLE_HEADER_HEIGHT);
                assert_eq!(header.scrollbar_gutter,0.0);
                assert_eq!(header.header_content_rect,header.header_rect);
                let area=crate::table::master_header_begin(ui,header.header_rect,header.header_content_rect);
                let (widths,gap)=workflow_shipment_columns(header.table_width);
                let headings=shipment_detail_cells(area,&widths,gap);
                let block=Rect::from_min_size(
                    egui::pos2(header.header_rect.left(),header.header_rect.bottom()+8.0),
                    Vec2::new(header.table_width,90.0)
                );
                let body=shipment_detail_cells(block,&widths,gap);
                for (heading,cell) in headings.iter().zip(&body){
                    assert_eq!(heading.left(),cell.left());
                    assert_eq!(heading.right(),cell.right());
                }
                assert!((body[2].right()-(block.right()-theme::SPACE_12)).abs()<0.01);
            });
        });
    }
    #[test]
    fn freight_uses_semantic_money_and_stable_layout_in_both_states(){
        let text="4,000원 / —";
        let regular=workflow_freight_text_job(text,theme::text_ink(theme::TextRole::Value,theme::TextState::Normal));
        let emphasized=workflow_freight_text_job(text,crate::theme::one_touch_palette().text);
        assert_eq!(regular.text,text);
        assert_eq!(regular.sections.len(),emphasized.sections.len());
        let money=typography::data_value_font(typography::DataValueKind::Money,typography::DataValueContext::Form);
        assert_eq!(regular.sections[0].format.font_id,money);
        assert_eq!(regular.sections[0].format.line_height,Some(22.0));
        assert_eq!(regular.sections[1].format.font_id.family,egui::FontFamily::Proportional);
        for (a,b) in regular.sections.iter().zip(&emphasized.sections){
            assert_eq!(a.byte_range,b.byte_range);
            assert_eq!(a.format.font_id,b.format.font_id);
            assert_eq!(a.format.line_height,b.format.line_height);
        }
        let cod=workflow_freight_text_job("착불",theme::text_ink(theme::TextRole::Value,theme::TextState::Normal));
        assert_eq!(cod.sections[0].format.font_id.family,egui::FontFamily::Proportional);
    }
}

/// Native row IDs retain the original confirmed and pending identities.
#[derive(Clone,Copy)]
pub(crate) enum WorkflowShipmentTarget<'a>{
    Confirmed{shipment_id:&'a str,in_preview:bool},
    Pending{draft_id:&'a str,index:usize,in_preview:bool},
}
/// Consume the actual painted row rectangle, not a screen-local estimate.
pub(crate) fn workflow_shipment_hit(
    ui:&mut Ui,row:&Response,target:WorkflowShipmentTarget<'_>,
    hover_enabled:bool,chosen:bool,previewed:bool
)->Response{
    let id=match target{
        WorkflowShipmentTarget::Confirmed{shipment_id,in_preview}=>
            Id::new(("workflow-shipment",shipment_id,in_preview)),
        WorkflowShipmentTarget::Pending{draft_id,index,in_preview}=>
            Id::new(("pending-reception-row",draft_id,index,in_preview)),
    };
    let response=ui.interact(row.rect,id,Sense::click());
    #[cfg(test)]
    crate::ui_test_support::record_control_response(
        match target{
            WorkflowShipmentTarget::Confirmed{..}=>"workflow shipment row",
            WorkflowShipmentTarget::Pending{..}=>"pending shipment row",
        },&response,ui.clip_rect(),None
    );
    if hover_enabled{workflow_shipment_hover(ui,&response,chosen,previewed);}
    response
}

/// Same state precedence in draft bundles and confirmed orders.
fn workflow_shipment_hover(ui:&Ui,response:&Response,chosen:bool,previewed:bool){
    #[cfg(test)]
    crate::ui_test_support::record_highlight_target("workflow shipment",response.rect,ui.clip_rect());
    if !chosen && !previewed{
        // The common hover painter already records the action origin.
        crate::button::paint_button_hover(ui,response,crate::highlight::Geometry::Control);
    }else{
        crate::floating_notice::remember_response(ui.ctx(),response);
    }
}

#[cfg(test)]
mod compact_card_rendering_tests{
    use super::*;
    #[test]
    fn dealer_unconfirmed_is_empty_and_order_review_activates_first_lamp(){
        let empty=(egui::Color32::TRANSPARENT,egui::Color32::from_gray(124));
        let pending=(egui::Color32::from_gray(51),egui::Color32::from_gray(85));
        let current=(egui::Color32::from_rgb(233,154,53),egui::Color32::from_rgb(245,183,96));
        let done=(egui::Color32::from_rgb(73,166,106),egui::Color32::from_rgb(105,198,136));
        assert_eq!(empty.0,egui::Color32::TRANSPARENT);
        assert!(empty.1.r().saturating_sub(theme::surface_palette(theme::SurfaceRole::WorkflowSignalBlock,theme::VisualState::Normal).fill.r())>=80);
        for index in 0..STEP_NAMES.len(){
            assert_eq!(workflow_signal_palette(None,index),empty);
            assert_eq!(workflow_signal_palette(Some([false;4]),index),
                if index==0{current}else{empty});
            assert_eq!(workflow_signal_palette(Some([true,false,false,false]),index),
                if index==0{done}else if index==1{current}else{pending});
        }
    }

    #[test]
    fn independent_approved_stages_keep_their_green_lamps(){
        let done=(egui::Color32::from_rgb(73,166,106),egui::Color32::from_rgb(105,198,136));
        let current=(egui::Color32::from_rgb(233,154,53),egui::Color32::from_rgb(245,183,96));
        let stages=Some([false,false,true,true]);
        assert_eq!(workflow_signal_palette(stages,0),current);
        assert_eq!(workflow_signal_palette(stages,2),done);
        assert_eq!(workflow_signal_palette(stages,3),done);
    }

    #[test]
    fn primary_release_fallback_recovers_a_click_on_the_topmost_button_layer(){
        let ctx=egui::Context::default();
        let pos=Pos2::new(120.0,100.0);
        let rect=Rect::from_center_size(pos,Vec2::new(80.0,30.0));
        let screen=Rect::from_min_size(Pos2::ZERO,Vec2::new(400.0,300.0));
        let mut press=egui::RawInput::default();
        press.screen_rect=Some(screen);
        press.events=vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton{
                pos,button:egui::PointerButton::Primary,pressed:true,
                modifiers:egui::Modifiers::default()
            }
        ];
        let _=ctx.run(press,|ctx|{
            egui::CentralPanel::default().show(ctx,|ui|{
                let _=primary_release_inside(ui,rect);
            });
        });
        let mut release=egui::RawInput::default();
        release.screen_rect=Some(screen);
        release.events=vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton{
                pos,button:egui::PointerButton::Primary,pressed:false,
                modifiers:egui::Modifiers::default()
            }
        ];
        let mut detected=false;
        let _=ctx.run(release,|ctx|{
            egui::CentralPanel::default().show(ctx,|ui|{
                detected=primary_release_inside(ui,rect);
            });
        });
        assert!(detected,"a primary-button release inside the active control layer must be recovered");
    }

    #[test]
    fn compact_amount_hover_uses_common_padding_without_moving_text(){
        fn render(hover:bool,total:i64)->(Rect,Option<Rect>){
            let ctx=egui::Context::default();
            typography::install(&ctx);
            theme::install(&ctx);
            let output=ctx.run(egui::RawInput::default(),|ctx|{
                egui::CentralPanel::default().show(ctx,|ui|{
                    let (lower,_)=ui.shared_allocate_exact_size(
                        Vec2::new(420.0,theme::WORKFLOW_BOTTOM_HEIGHT),egui::Sense::hover());
                    workflow_action_line(ui,lower,"synthetic",1,Some(total),
                        None,None,false,false,false,hover,None);
                });
            });
            let amount=crate::display_format::display_won(total);
            let ink=output.shapes.iter().find_map(|s|match &s.shape{
                egui::Shape::Text(t) if t.galley.text()==amount.as_str()=>
                    Some(Rect::from_min_size(t.pos,t.galley.size())),
                _=>None
            }).expect("visible compact amount");
            let frame=output.shapes.iter().find_map(|s|match &s.shape{
                egui::Shape::Rect(r) if r.stroke.color==theme::one_touch_palette().border
                    && r.stroke.width==theme::ONE_TOUCH_BORDER_WIDTH=>Some(r.rect),
                _=>None
            });
            (ink,frame)
        }
        for total in [3_000,3_775_000,12_345_678]{
            let (normal,none)=render(false,total);
            let (hover,frame)=render(true,total);
            assert!(none.is_none());
            assert_eq!(normal,hover);
            assert_eq!(frame.unwrap(),hover.expand(theme::SPACE_4));
        }
    }

}

#[cfg(test)]
mod linked_highlight_palette_tests {
    use super::*;
    #[test]
    fn preview_row_matches_linked_source_recipient_and_item_palette() {
        assert_eq!(shipment_row_fill(false,true),theme::linked_preview_palette().fill);
        assert_ne!(shipment_row_fill(true,true),theme::linked_preview_palette().fill);
        assert_eq!(shipment_row_fill(false,false),theme::surface_palette(theme::SurfaceRole::WorkflowDetailRow,theme::VisualState::Normal).fill);
        assert_eq!(crate::source_highlight::ACTIVE_BORDER_WIDTH,2.0);
    }

    #[test]
    fn shared_selection_palette_preserves_selection_geometry_and_white_buttons() {
        use egui::Color32;
        assert_eq!(theme::selected_palette().border,Color32::from_rgb(245,158,11));
        assert_eq!(crate::highlight::palette(crate::highlight::Role::Selected).stroke.unwrap().color,theme::selected_palette().border);
        assert_eq!(theme::WORKFLOW_SELECTED_STRIPE,2.0);
        assert_eq!(theme::surface_palette(theme::SurfaceRole::WorkflowCard,theme::VisualState::Selected).fill,theme::surface_palette(theme::SurfaceRole::WorkflowCard,theme::VisualState::Normal).fill);
        assert_eq!(theme::surface_palette(theme::SurfaceRole::WorkflowCard,theme::VisualState::Normal).fill,theme::surface_palette(theme::SurfaceRole::Input,theme::VisualState::Normal).fill);
        assert_ne!(theme::surface_palette(theme::SurfaceRole::WorkflowCard,theme::VisualState::Normal).fill,theme::surface_palette(theme::SurfaceRole::Panel,theme::VisualState::Normal).fill);
        assert_eq!(theme::surface_palette(theme::SurfaceRole::Workspace,theme::VisualState::Normal).fill,Color32::from_rgb(16,16,16));
        assert_eq!(theme::surface_palette(theme::SurfaceRole::Panel,theme::VisualState::Normal).fill,Color32::from_rgb(24,24,24));
        assert_eq!(theme::surface_palette(theme::SurfaceRole::Input,theme::VisualState::Normal).fill,Color32::from_rgb(34,34,34));
        assert_eq!(theme::surface_palette(theme::SurfaceRole::Button,theme::VisualState::Normal).fill,Color32::from_rgb(41,41,41));
        assert_eq!(shipment_row_fill(true,false),Color32::from_rgb(48,42,34));
        let selected=crate::card::workflow_shipment_row_frame(shipment_row_fill(true,false),true);
        let normal=crate::card::workflow_shipment_row_frame(shipment_row_fill(false,false),false);
        assert_eq!(selected.fill,Color32::from_rgb(48,42,34));
        assert_eq!(selected.stroke.color,Color32::TRANSPARENT);
        assert_eq!(normal.stroke.color,theme::border_ink(theme::BorderRole::Divider));
        assert_eq!(selected.stroke.width,normal.stroke.width);
        assert_eq!(selected.inner_margin,normal.inner_margin);
        assert_eq!(selected.corner_radius,normal.corner_radius);
        assert_eq!(theme::workflow_text_ink(theme::WorkflowTextRole::SelectedRow),Color32::from_rgb(244,214,162));
        assert_eq!(shipment_row_fill(true,true),shipment_row_fill(true,false));
        assert_eq!(theme::ReviewTone::Action.palette(),(
            theme::selected_palette().fill,Color32::from_rgb(245,158,11),
            Color32::from_rgb(255,228,188),Color32::from_rgb(217,188,152)
        ));
        assert_eq!(theme::source_block_palette(theme::SourceBlockRole::ManualUnassigned).fill,Color32::from_rgb(214,214,214));
        assert_eq!(theme::primary_action_colors().0,Color32::WHITE);
    }
}


#[cfg(test)]
mod shipment_hit_contract_tests{
    use super::*;
    #[test]
    fn native_hit_consumes_painted_row_and_preserves_distinct_ids(){
        let ctx=crate::ui_test_support::test_context();
        let _=ctx.run(egui::RawInput::default(),|ctx|{
            egui::CentralPanel::default().show(ctx,|ui|{
                let row=workflow_shipment_row(ui,"수취인","◆ 상품",false,false,Some("4,000원"),false);
                let confirmed=workflow_shipment_hit(ui,&row,WorkflowShipmentTarget::Confirmed{shipment_id:"same",in_preview:false},false,false,false);
                assert_eq!(confirmed.rect,row.rect);
                assert_eq!(confirmed.id,Id::new(("workflow-shipment","same",false)));
                let row=workflow_shipment_row(ui,"수취인","◆ 상품",true,true,Some("4,000원"),false);
                let pending=workflow_shipment_hit(ui,&row,WorkflowShipmentTarget::Pending{draft_id:"same",index:0,in_preview:true},false,true,true);
                assert_eq!(pending.rect,row.rect);
                assert_eq!(pending.id,Id::new(("pending-reception-row","same",0usize,true)));
                assert_ne!(confirmed.id,pending.id);
                assert_eq!(confirmed.rect.size(),pending.rect.size());
            });
        });
    }
}
