//! Order-scoped sender editing. The native quote supplies the effective sender.
use eframe::egui::{self,Rect,Ui};
use serde_json::Value as Party;
use crate::address_search_popup::{AddressParts,AddressSearchPopup,Choice};
#[derive(Default)]
pub(crate) struct SenderPanel{
    scope:(String,String),
    draft:Option<Party>,
    popup:Option<AddressSearchPopup>,
}
impl SenderPanel{
    pub(crate) fn searching(&self)->bool{self.popup.is_some()}
    pub(crate) fn show_search(&mut self,ctx:&egui::Context,area:Rect,nested:bool){
        if let Some(mut popup)=self.popup.take(){
            match popup.show(ctx,area,nested){
                Some(Choice::Selected(result))=>if let Some(row)=self.draft.as_mut(){
                    AddressParts::selected(row,&result);
                },
                Some(Choice::Cancelled)=>{},
                None=>self.popup=Some(popup),
            }
        }
    }
    pub(crate) fn show(&mut self,ui:&mut Ui,order:&str,row:&Party,quote:Option<&Party>,editable:bool)->Option<Party>{
        let rid=row["id"].as_str().unwrap_or_default();
        if self.scope.0!=order||self.scope.1!=rid{
            *self=Self{scope:(order.to_owned(),rid.to_owned()),..Default::default()};
        }
        let line=quote.and_then(|q|q["freightLines"].as_array()?.iter().find(|l|
            crate::quote_id_matches(q,l["recipientId"].as_str(),rid,"recognition:recipient:")));
        let method=row["_fulfillmentMethod"].as_str().or_else(||line.and_then(|l|l["fulfillmentMethod"].as_str()))
            .or_else(||row["fulfillmentMethod"].as_str());
        let parcel=method.map_or(row["quickDelivery"]!=true,|m|m=="PARCEL");
        let preview=line.map(|l|&l["senderPreview"]).unwrap_or(&Party::Null);
        let frozen=row.get("_deliverySender");
        let data=frozen.unwrap_or(preview);
        let custom=preview["source"]=="직접 입력"||row["deliverySender"].is_object();
        let source=if !parcel{"택배 송하인 미적용"}else if !data.is_object()||data["name"].as_str().unwrap_or_default().is_empty(){"송하인 확인 필요"}
            else if frozen.is_some(){"확정된 송하인"}else{preview["source"].as_str().unwrap_or("등록 송하인")};
        if !parcel{self.draft=None;}
        let editing=self.draft.is_some();
        let mut value=self.draft.clone().unwrap_or_else(||if parcel&&data.is_object(){data.clone()}else{serde_json::json!({})});
        let mut parts=AddressParts::restore(&value);
        let mut base=parts.as_ref().map(|p|p.base.clone()).unwrap_or_else(||value["address"].as_str().unwrap_or("").to_owned());
        let mut detail=parts.as_ref().map(|p|p.detail.clone());
        let (save,start,discard,search)=crate::composite_reception::sender_fields(ui,&mut value,&mut base,&mut detail,
            source,editing,editable&&!self.searching(),parcel&&frozen.is_none(),preview.is_object(),custom);
        if let (Some(p),Some(next))=(parts.as_mut(),detail){
            if p.detail!=next {p.detail=next;p.apply_detail(&mut value);}
        }
        if search{self.popup=Some(AddressParts::chooser(parts.as_ref(),&value));}
        let save=save.map(|v|if v.is_null(){Party::Null}else{value.clone()});
        self.draft=if (start||editing)&&!discard&&save.is_none(){Some(value)}else{None};
        save
    }
}


pub(crate) fn split(row:&Party)->Option<(String,String)>{
    AddressParts::restore(row).map(|p|(p.base,p.detail))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn delivery_sender_tab_keeps_card_height_and_row_identity(){
        for width in [340.0,615.0,800.0]{
            let ctx=crate::ui_test_support::test_context();
            let mut panel=SenderPanel::default();
            let row=json!({"id":"r","name":"수취인"});
            let quote=json!({"freightLines":[{"recipientId":"r","fulfillmentMethod":"PARCEL",
                "senderPreview":{"name":"송하인","address":"세종대로 175 201호","source":"거래처 정보","phone":"02-000-0000"}}]});
            let mut heights=Vec::new();
            for edit in [false,true]{
                if edit{panel.draft=Some(quote["freightLines"][0]["senderPreview"].clone());}
                let mut size=egui::Vec2::ZERO;
                let _=ctx.run(Default::default(),|ctx|{
                    egui::CentralPanel::default().show(ctx,|ui|{
                        size=ui.scope(|body|{
                            body.set_width(width);
                            crate::card::reception_section_with_header(body,"배송 정보",0.0,|head|{
                                crate::navigation::reception_recipient_navigator(head,"수취인",0,2,true);
                            },|fields|{
                                panel.show(fields,"o",&row,Some(&quote),true);
                            });
                        }).response.rect.size();
                    });
                });
                assert!(size.x<=width+1.0,"{width} {size:?}");
                assert!((size.y-crate::theme::RECEPTION_RECIPIENT_SECTION_HEIGHT).abs()<=1.0,"{width} {size:?}");
                heights.push(size.y);
            }
            assert_eq!(heights[0],heights[1]);
        }
    }
}
