//! Shared query selectors. The native engine owns identity matching and accounting.
use eframe::egui::Ui;
use serde_json::{json,Value};
use std::collections::BTreeMap;

#[derive(Clone,Default,PartialEq,Eq)]
pub(crate) struct BusinessScope{
    business:Option<String>,
    channel:Option<String>,
}
impl BusinessScope{
    pub(crate) fn payload(&self)->Value{
        json!({"businessId":self.business,"salesChannelId":self.channel})
    }
    pub(crate) fn active(&self)->bool{self.business.is_some()||self.channel.is_some()}
    pub(crate) fn show(&mut self,ui:&mut Ui,directory:&Value)->bool{
        let previous=self.clone();
        select(ui,"business-scope-business",&mut self.business,&directory["businessProfiles"],
            "전체 사업자","사업자 미지정");
        select(ui,"business-scope-channel",&mut self.channel,&directory["salesChannels"],
            "전체 판매 경로","판매 경로 미지정");
        *self!=previous
    }
}
fn select(ui:&mut Ui,salt:&str,current:&mut Option<String>,options:&Value,all:&str,missing:&str){
    let Some(options)=options.as_array() else{return;};
    if options.is_empty()&&current.is_none(){return;}
    let caption=match current.as_deref(){
        None=>all,
        Some("")=>missing,
        Some(id)=>options.iter().find(|row|row["id"].as_str()==Some(id))
            .and_then(|row|row["name"].as_str()).unwrap_or(id)
    }.to_owned();
    ui.push_id(salt,|ui|{
        crate::dropdown::management_dropdown(ui,&caption,
            crate::theme::MANAGEMENT_FILTER_DROPDOWN_WIDTH,true,|menu|{
            crate::dropdown::management_dropdown_option(menu,current,None,all);
            crate::dropdown::management_dropdown_option(menu,current,Some(String::new()),missing);
            for row in options{
                if let Some(id)=row["id"].as_str(){
                    crate::dropdown::management_dropdown_option(menu,current,Some(id.to_owned()),
                        row["name"].as_str().unwrap_or(id));
                }
            }
        });
    });
}

/// Include inactive directory entries and persisted historical IDs, even when
/// an entry no longer exists in the current settings. Never infer ownership.
pub(crate) fn directory(state:&Value)->Value{
    fn registered<'a>(state:&'a Value,key:&str)->BTreeMap<&'a str,&'a str>{
        let mut entries=BTreeMap::new();
        for row in state["settings"][key].as_array().into_iter().flatten(){
            if let Some(id)=row["id"].as_str().filter(|id|!id.is_empty()){
                entries.insert(id,row["name"].as_str().filter(|name|!name.is_empty()).unwrap_or(id));
            }
        }
        entries
    }
    fn historical<'a>(entries:&mut BTreeMap<&'a str,&'a str>,order:&'a Value,id_key:&str,name_key:&str){
        if let Some(id)=order[id_key].as_str().filter(|id|!id.is_empty()){
            entries.entry(id).or_insert_with(||order[name_key].as_str()
                .filter(|name|!name.is_empty()).unwrap_or(id));
        }
    }
    let mut businesses=registered(state,"businessProfiles");
    let mut channels=registered(state,"salesChannels");
    for order in state["orders"].as_array().into_iter().flatten(){
        historical(&mut businesses,order,"businessId","businessName");
        historical(&mut channels,order,"salesChannelId","salesChannelName");
    }
    let project=|entries:BTreeMap<&str,&str>|Value::Array(entries.into_iter()
        .map(|(id,name)|json!({"id":id,"name":name})).collect());
    json!({"businessProfiles":project(businesses),"salesChannels":project(channels)})
}
