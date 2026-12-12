//! Settings-only composition. Business state and gateway calls stay in SettingsView.
use crate::{theme,typography};
use crate::ui_layout::geometry::{CardWidthPolicy,UiWidthPolicyExt as _};
use eframe::egui::{self,Align,Context,Layout,Ui,Vec2};

pub(super) fn transfer_dialog<R>(ctx:&Context,area:egui::Rect,busy:bool,
    render:impl FnOnce(&mut Ui,f32)->Option<R>,
)->(bool,Option<R>){
    let width=crate::popup::modal_bounded_content_width(area.width(),560.0);
    let height=crate::popup::modal_editor_body_max_height(area.height()).min(690.0);
    let mut cancel=false;
    let mut apply=None;
    crate::popup::modal_backdrop(ctx,"account-transfer-backdrop",false);
    crate::popup::modal_window(ctx,"계좌 이전","account-transfer",area).fixed_size(egui::vec2(width,height+
        theme::MODAL_HEADER_HEIGHT+crate::popup::modal_workspace_footer_reserve()+theme::MODAL_MASTER_WORKSPACE_GAP))
        .show(ctx,|ui|{
            ui.apply_shared_width(CardWidthPolicy::Fixed,width);
            let (close,_,_)=crate::popup::modal_editor_workspace(ui,"계좌 이전","닫기",!busy,|workspace|{
                let (_,result)=workspace.body_region(|host|
                    crate::ui_layout::fixed_result_viewport_with_stable_rail(host,"account-transfer-body",height,render));
                apply=result;
                workspace.footer(|left|{
                    if crate::button::action(left,"취소",theme::ButtonRole::Standard,!busy).clicked(){cancel=true;}
                },|right|{
                    if !crate::button::action(right,"이전 적용",theme::ButtonRole::Primary,!busy&&apply.is_some()).clicked(){apply=None;}
                });
            });
            cancel|=close;
        });
    (cancel,apply)
}

fn transfer_content_width(ui:&Ui,reserved:f32)->f32{
    reserved.min((ui.available_width()-theme::SPACE_4).max(1.0))
}

pub(super) fn transfer_form<R>(body:&mut Ui,reserved:f32,enabled:bool,draw:impl FnOnce(&mut Ui)->R)->R{
    body.add_enabled_ui(enabled,|form|{
        let width=transfer_content_width(form,reserved);
        form.apply_shared_width(CardWidthPolicy::Bounded,width);
        crate::popup::modal_master_controlled_spacing(form);
        draw(form)
    }).inner
}

fn stage<R>(form:&mut Ui,title:&str,draw:impl FnOnce(&mut Ui)->R)->R{
    form.scope(|content|{
        crate::popup::modal_form_row_spacing(content);
        crate::settings_help::heading(content,title);
        content.add_space(theme::SPACE_4);
        draw(content)
    }).inner
}

pub(super) fn transfer_summary(form:&mut Ui,identity:&str,number:&str){
    stage(form,"선택한 기존 계좌",|content|{
        let width=content.available_width();
        crate::ui_layout::fixed_row(content,Vec2::new(width,2.0*theme::INPUT_HEIGHT+theme::SPACING),
            Layout::top_down(Align::Min),|slot|{
                crate::card::section_frame().show(slot,|summary|{
                    let width=summary.available_width();
                    summary.apply_shared_width(CardWidthPolicy::FillAvailable,width);
                    summary.spacing_mut().item_spacing.y=theme::SPACE_4;
                    summary.add(crate::ui_primitives::truncated_label(typography::body(identity)));
                    summary.add(crate::ui_primitives::truncated_label(typography::section_heading(number)));
                });
            });
    });
    crate::ui_primitives::section_divider_symmetric(form,theme::SPACE_16);
}

pub(super) fn transfer_choices(form:&mut Ui,counts:[usize;3],selected:&mut [bool;3]){
    stage(form,"다음 연결 정보를 이전합니다.",|content|{
        let all_available=counts.iter().any(|n|*n>0);
        let mut all=all_available&&counts.iter().zip(*selected).all(|(n,s)|*n==0||s);
        crate::ui_layout::fixed_row_with_deferred_trailing(content,"account-transfer-selection-total",selected,
            |toolbar,selected|{
                if crate::checkbox::checkbox(toolbar,&mut all,"전체 선택",all_available).changed(){
                    *selected=counts.map(|n|all&&n>0);
                }
            },
            |content,selected|{
                let draw=|ui:&mut Ui,selected:&mut [bool;3],i:usize,label:&str|{
                    let width=ui.available_width();
                    crate::ui_layout::fixed_row(ui,Vec2::new(width,theme::INPUT_HEIGHT),
                        Layout::left_to_right(Align::Center),|row|{
                            row.add_enabled_ui(counts[i]>0,|choice|{
                                crate::checkbox::checkbox(choice,&mut selected[i],label,true);
                            });
                            row.with_layout(Layout::right_to_left(Align::Center),|quantity|{
                                quantity.add_enabled_ui(counts[i]>0,|value|{
                                    value.label(typography::body(&format!("{}개",counts[i])));
                                });
                            });
                        });
                };
                theme::role_surface_frame(theme::SurfaceRole::RaisedInset,theme::VisualState::Normal,theme::SECTION_RADIUS)
                    .inner_margin(theme::SPACE_12 as i8).stroke(egui::Stroke::NONE)
                    .show(content,|group|{
                        let width=group.available_width();
                        group.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::FillAvailable,width);
                        group.spacing_mut().item_spacing.y=0.0;
                        crate::popup::modal_body_pair_with_gap(group,selected,214.0,theme::SPACE_24,
                            |left,selected|{
                                draw(left,selected,0,"사업자 기본 계좌");
                                draw(left,selected,2,"거래처 추천 계좌");
                            },
                            |right,selected|{
                                draw(right,selected,1,"판매 경로 기본 계좌");
                            });
                    });
            },
            |result,selected|{
                let total:usize=counts.iter().zip(*selected).filter(|(_,s)|*s).map(|(n,_)|*n).sum();
                result.label(typography::body("선택됨"));
                result.label(typography::subsection_heading(&format!("{total}개")));
            });
        content.label(typography::caption("기존 입금 안내 및 과거 거래 기록은 변경되지 않습니다."));
    });
    crate::ui_primitives::section_divider_symmetric(form,theme::SPACE_16);
}

pub(super) fn transfer_target<R>(form:&mut Ui,draw:impl FnOnce(&mut Ui)->R)->R{
    stage(form,"변경할 계좌",draw)
}

pub(super) fn transfer_status(ui:&mut Ui,status:&str,state:theme::TextState){
    let response=ui.add(crate::ui_primitives::label_for_explicit_tooltip(typography::caption_with_state(status,state)));
    let overflow=crate::ui_primitives::text_exceeds_rect(response.rect.size(),response.rect.intersect(ui.clip_rect()));
    crate::ui_primitives::overflow_tooltip(response,overflow,status);
}

pub(super) fn transfer_error(body:&mut Ui,reserved:f32,error:Option<&str>,busy:bool){
    let width=transfer_content_width(body,reserved);
    let message=error.or(if busy{Some("처리 중…")}else{None});
    if message.is_some_and(|text|!text.trim().is_empty()){
        crate::ui_layout::fixed_status_slot(body,width,42.0,message,message,
            if error.is_some(){theme::message_ink(theme::MessageInkRole::Danger)}
            else{theme::text_ink(theme::TextRole::Value,theme::TextState::Normal)});
    }
}


/// Fixed half-row checkbox and owner caption; business selection remains in SettingsView.
pub(super) fn sender_location_row(line:&mut Ui,id:&str,label:&str,checked:&mut bool,
    active:bool,status:Option<&str>)->bool{
    let width=line.available_width();
    let height=theme::MANAGEMENT_COMPACT_ROW_HEIGHT;
    crate::ui_layout::fixed_row(line,Vec2::new(width,height),
        Layout::left_to_right(Align::Center),|row|{
            let (left,response)=crate::ui_layout::fixed_row(row,
                Vec2::new((width-theme::SPACE_8).max(0.0)*0.5,height),
                Layout::left_to_right(Align::Center),|cell|{
                    crate::checkbox::checkbox(cell,checked,label,active&&status.is_none())
                });
            if let Some(status)=status{
                crate::table::sender_location_owner_status(row,left,width,status,(id,"sender-owner"));
                let _=response.on_disabled_hover_text(status);
                false
            }else if !active{
                let _=response.on_disabled_hover_text("사용 중지 상태입니다.");
                false
            }else{response.changed()}
        }).1
}
