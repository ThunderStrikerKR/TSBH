//! Shared Settings registry composition, scoped to the Settings screen.
use crate::{theme,table};
use crate::ui_layout::geometry::{CardWidthPolicy,UiWidthPolicyExt};
use eframe::egui::{Align,Layout,Rect,Response,Ui,Vec2};

pub(super) const VISIBLE_ROWS:usize=10;
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Role{Account,Dispatch,Business,Channel,Sender}
impl Role{
    fn title(self)->&'static str{
        match self{Self::Account=>"입금 계좌",Self::Dispatch=>"입출고지 관리",
            Self::Business=>"사업자 관리",Self::Channel=>"판매 경로 관리",Self::Sender=>"송하인 정보"}
    }
    fn add_label(self)->&'static str{
        match self{Self::Account=>"＋ 계좌 추가",Self::Dispatch=>"＋ 입출고지 추가",
            Self::Business=>"＋ 사업자 추가",Self::Channel=>"＋ 판매 경로 추가",Self::Sender=>"＋ 송하인 추가"}
    }
    fn max_width(self)->f32{
        match self{
            Self::Account=>theme::SETTINGS_ACCOUNT_CARD_MAX_WIDTH,
            Self::Dispatch=>theme::SETTINGS_DISPATCH_CARD_MAX_WIDTH,
            Self::Business=>theme::SETTINGS_BUSINESS_CARD_MAX_WIDTH,
            Self::Channel=>theme::SETTINGS_CHANNEL_CARD_MAX_WIDTH,
            Self::Sender=>theme::SETTINGS_SENDER_CARD_MAX_WIDTH,
        }
    }
    fn action_width(self)->f32{
        match self{Self::Account=>theme::SETTINGS_ACCOUNT_ACTION_BUTTON_WIDTH,
            _=>theme::SETTINGS_DISPATCH_ACTION_BUTTON_WIDTH}
    }
}
/// Existing add event is resolved before rendering the body.
pub(super) fn show(ui:&mut Ui,role:Role,editable:bool,body:impl FnOnce(&mut Ui,bool)){
    let render=|ui:&mut Ui|{
        crate::card::measured_management_section_card(ui,|card|{
            let render_body=|form:&mut Ui|{
                crate::popup::modal_form_row_spacing(form);
                let width=form.available_width();
                let (_,added)=crate::ui_layout::fixed_row(form,Vec2::new(width,theme::ACTION_STANDARD_HEIGHT),
                    Layout::left_to_right(Align::Center),|header|{
                        crate::settings_help::heading(header,role.title());
                        header.with_layout(Layout::right_to_left(Align::Center),|actions|{
                            crate::button::action(actions,role.add_label(),theme::ButtonRole::Standard,
                                role==Role::Account||editable).clicked()
                        }).inner
                    });
                crate::ui_primitives::section_divider(form);
                if role==Role::Account{
                    crate::ui_layout::apply_spacing_role(form,crate::ui_layout::SpacingRole::AccountFields);
                }
                body(form,added);
            };
            if role==Role::Account{
                card.add_enabled_ui(editable,render_body);
            }else{render_body(card);}
        });
    };
    ui.scope(|ui|{
        let width=ui.available_width().min(role.max_width());
        ui.apply_shared_width(CardWidthPolicy::Bounded,width);
        render(ui);
    });
}
/// Settings lists are not worksheets.
pub(super) fn rows<const N:usize>(ui:&mut Ui,id:impl std::hash::Hash,labels:[&str;N],
    columns:table::RegistryColumns<N>,count:usize,reveal:Option<usize>,
    draw:impl FnMut(&mut Ui,[Rect;N],usize,Rect))->Rect{
    table::registry_table_reserved_rows(ui,id,labels,columns,VISIBLE_ROWS,count,reveal,|_|false,draw)
}
/// No raw Ui, width, spacing or painter is exposed to the action callback.
pub(super) struct Actions<'a>{ui:&'a mut Ui,role:Role}
impl Actions<'_>{
    pub(super) fn standard(&mut self,label:&str,enabled:bool)->Response{
        self.action(label,theme::ButtonRole::Standard,enabled)
    }
    pub(super) fn danger(&mut self,label:&str,enabled:bool)->Response{
        self.action(label,theme::ButtonRole::Danger,enabled)
    }
    fn action(&mut self,label:&str,kind:theme::ButtonRole,enabled:bool)->Response{
        crate::button::action_with_min_width(self.ui,label,kind,enabled,self.role.action_width())
    }
}
pub(super) fn actions<R>(ui:&mut Ui,cell:Rect,role:Role,draw:impl FnOnce(&mut Actions<'_>)->R)->R{
    table::registry_actions(ui,cell,|ui|{
        crate::ui_layout::apply_spacing_role(ui,crate::ui_layout::SpacingRole::Toolbar);
        draw(&mut Actions{ui,role})
    })
}
