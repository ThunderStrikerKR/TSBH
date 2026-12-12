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
    fn action_order(self)->&'static [ActionKind]{
        use ActionKind::*;
        // Right-to-left allocation; preserve the existing business order.
        match self{
            Self::Account=>&[Delete,Transfer],
            Self::Business|Self::Channel=>&[Delete,Toggle,Edit],
            Self::Dispatch|Self::Sender=>&[Delete,Toggle,Transfer,Edit],
        }
    }
    fn action_width(self)->f32{
        match self{Self::Account=>theme::SETTINGS_ACCOUNT_ACTION_BUTTON_WIDTH,
            _=>theme::SETTINGS_DISPATCH_ACTION_BUTTON_WIDTH}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum ActionKind{Delete,Toggle,Transfer,Edit}
impl ActionKind{
    fn caption(self,role:Role,active:bool)->&'static str{
        match self{
            Self::Delete=>"삭제",Self::Edit=>"수정",
            Self::Toggle=>if active{"중지"}else{"재개"},
            Self::Transfer=>if role==Role::Account{"이전"}else{"이관"},
        }
    }
    fn button_role(self)->theme::ButtonRole{
        if self==Self::Delete{theme::ButtonRole::Danger}else{theme::ButtonRole::Standard}
    }
}
/// The same closed action set supplies both measurement and drawing.
fn measured_action_width(ui:&Ui,role:Role)->f32{
    let minimum=role.action_width();
    role.action_order().iter().copied().fold(minimum,|width,kind|{
        let measure=|active|crate::button::registry_action_width(ui,
            kind.caption(role,active),kind.button_role(),minimum);
        let width=width.max(measure(true));
        if kind==ActionKind::Toggle{width.max(measure(false))}else{width}
    })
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
/// Single-use row token ties reservation to rendering. Screen callbacks
/// cannot substitute a smaller rectangle, width, or a different action role.
pub(super) struct RowActions{
    role:Role,width:f32,cell:Rect,
    #[cfg(test)]
    viewport:Rect,
    #[cfg(test)]
    index:usize,
}
/// Settings lists are not worksheets.
pub(super) fn rows<const N:usize>(ui:&mut Ui,role:Role,id:impl std::hash::Hash,labels:[&str;N],
    columns:table::RegistryColumns<N>,count:usize,reveal:Option<usize>,
    mut draw:impl FnMut(&mut Ui,[Rect;N],usize,Rect,RowActions))->Rect{
    let width=measured_action_width(ui,role);
    let columns=columns.with_registry_action_minimum(width,role.action_order().len());
    table::registry_table_reserved_rows(ui,id,labels,columns,VISIBLE_ROWS,count,reveal,|_|false,
        |row,cells,index,rect|{
            let action_row=RowActions{role,width,cell:cells[N-1],
                #[cfg(test)]
                viewport:row.clip_rect(),
                #[cfg(test)]
                index,
            };
            draw(row,cells,index,rect,action_row);
        })
}
/// No raw Ui, width, spacing, label or painter is exposed to the callback.
pub(super) struct Actions<'a>{ui:&'a mut Ui,row:RowActions,next:usize}
impl Actions<'_>{
    pub(super) fn delete(&mut self,enabled:bool)->Response{
        self.action(ActionKind::Delete,true,enabled)
    }
    pub(super) fn toggle(&mut self,active:bool,enabled:bool)->Response{
        self.action(ActionKind::Toggle,active,enabled)
    }
    pub(super) fn transfer(&mut self,enabled:bool)->Response{
        self.action(ActionKind::Transfer,true,enabled)
    }
    pub(super) fn edit(&mut self,enabled:bool)->Response{
        self.action(ActionKind::Edit,true,enabled)
    }
    fn action(&mut self,kind:ActionKind,active:bool,enabled:bool)->Response{
        assert_eq!(self.row.role.action_order().get(self.next),Some(&kind),
            "registry action must match the reserved role and order");
        self.next+=1;
        let label=kind.caption(self.row.role,active);
        let response=crate::button::action_with_min_width(self.ui,label,kind.button_role(),enabled,self.row.width);
        #[cfg(test)]
        crate::ui_test_support::record_registry_action(label,&response,self.row.cell,self.row.viewport,self.row.index);
        response
    }
}
pub(super) fn actions<R>(ui:&mut Ui,row:RowActions,draw:impl FnOnce(&mut Actions<'_>)->R)->R{
    table::registry_actions(ui,row.cell,|ui|{
        crate::ui_layout::apply_spacing_role(ui,crate::ui_layout::SpacingRole::Toolbar);
        let mut actions=Actions{ui,row,next:0};
        let result=draw(&mut actions);
        assert_eq!(actions.next,actions.row.role.action_order().len(),
            "all reserved registry actions must be drawn");
        result
    })
}
