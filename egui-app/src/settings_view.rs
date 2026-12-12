//! React SettingsView + SettingsPanel native UI. Controls, field keys,
 //! section order, dirty-tab guard and CAS saves match the original React
 //! implementation. The shared theme/components own visual tokens.
use crate::ui_layout::geometry::SharedAllocationExt as _;
use crate::{gateway::BandoGateway, settings_store, theme::{self,ButtonRole}, typography};
use crate::ui_layout::geometry::UiWidthPolicyExt;
use eframe::egui::{self,Align,Context,Layout,Ui,Vec2};
use serde_json::{json,Map,Value};
use std::{sync::{mpsc::{self,Receiver},Arc},thread};
#[path="account_fields.rs"]
mod account_fields;

#[derive(Copy,Clone,Eq,PartialEq)]
pub enum SettingsTab { Basic, Business, Accounts, Senders, Channels, Files, System, Origins }
impl SettingsTab{
    // Display order follows the approved setup workflow; fixture indices retain their historical meaning.
    const DISPLAY_ORDER:[Self;8]=[Self::Accounts,Self::Origins,Self::Senders,Self::Business,Self::Channels,Self::Basic,Self::Files,Self::System];
    #[cfg(test)]
    const ALL:[Self;8]=[Self::Basic,Self::Business,Self::Accounts,Self::Senders,Self::Channels,Self::Files,Self::System,Self::Origins];
    fn label(self)->&'static str {
        match self {
            Self::Basic=>"기본 설정",Self::Business=>"사업자 관리",Self::Accounts=>"계좌 관리",
            Self::Senders=>"송하인 관리",Self::Channels=>"판매 경로 관리",Self::Files=>"파일 관리",
            Self::System=>"시스템",Self::Origins=>"입출고지 관리"
        }
    }
}

#[derive(Clone,Copy,Eq,PartialEq)]
enum SaveKind{Regular,Scale}
type Pending=Receiver<Result<Value,String>>;
struct AddressReply{address:String,postcode:String,result:Value}

enum SenderModalKind{Edit,Transfer{source:String,counts:[usize;3],selected:[bool;3],new_mode:bool,choice:String}}
struct SenderModal{
    kind:SenderModalKind,row:Value,query:String,notice:String,
    pending:Option<Receiver<Result<Value,String>>>,
    location_selection:Option<std::collections::BTreeSet<String>>,
}
impl SenderModal{
    fn edit(row:Value)->Self{Self{kind:SenderModalKind::Edit,row,query:String::new(),notice:String::new(),pending:None,location_selection:None}}
    fn transfer(source:String,counts:[usize;3])->Self{Self{
        kind:SenderModalKind::Transfer{source,counts,selected:counts.map(|n|n>0),new_mode:false,choice:String::new()},
        row:json!({}),query:String::new(),notice:String::new(),pending:None,location_selection:None,
    }}
}
fn sender_identity(row:&Value)->[String;5]{
    ["name","postcode","address","phone","mobile"].map(|key|{
        let value=if key=="address"{sender_address(row)}else{field(row,key)};
        if matches!(key,"phone"|"mobile"|"postcode"){
            value.chars().filter(|c|!c.is_whitespace()&&*c!='-').collect()
        }else{value.split_whitespace().collect::<Vec<_>>().join(" ")}
    })
}
fn sender_complete(row:&Value)->bool{
    !field(row,"name").trim().is_empty()&&!field(row,"address").trim().is_empty()&&
        (!field(row,"phone").trim().is_empty()||!field(row,"mobile").trim().is_empty())
}
fn sender_caption(row:&Value)->String{
    let alias=field(row,"alias");
    let name=field(row,"name");
    if alias.trim().is_empty(){name}else{format!("{name} · {alias}")}
}
fn sender_address(row:&Value)->String{
    format!("{} {}",field(row,"address"),field(row,"detailAddress")).trim().to_owned()
}
fn legacy_sender_row(settings:&Value)->Value{
    json!({"name":field(settings,"senderName"),"address":field(settings,"senderAddress"),
        "postcode":field(settings,"senderPostcode"),"phone":field(settings,"senderPhone"),
        "mobile":field(settings,"senderMobile"),"officialAddress":settings["senderOfficialAddress"],
        "active":true})
}
struct AccountTransfer{
    source:String,revision:u64,counts:Option<[usize;4]>,selected:[bool;4],
    new_mode:bool,input:Value,choice:String,error:Option<String>,pending:Option<Pending>,
}

struct DispatchTransfer{
    source:String,revision:u64,counts:[usize;6],selected:[bool;5],choice:String,
}
struct ChannelModal{row:Value,other_platform:bool,business_locked:bool,error:Option<String>}
struct BusinessModal{
    row:Value,number_locked:bool,pending:Option<Receiver<Result<Value,String>>>,error:Option<String>,
}
struct DispatchModal{
    row:Value,mode_locked:bool,transfer:Option<DispatchTransfer>,pending:Option<Receiver<Result<Value,String>>>,error:Option<String>,
}
fn dispatch_name_key(row:&Value)->String{
    field(row,"name").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}
fn dispatch_duplicate(rows:&[Value],row:&Value)->bool{
    let name=dispatch_name_key(row);
    if rows.iter().any(|r|r["id"]==row["id"]&&dispatch_name_key(r)==name){return false;}
    rows.iter().any(|r|r["id"]!=row["id"]&&dispatch_name_key(r)==name)
}
fn dispatch_mode_label(row:&Value)->&'static str{
    if row["mode"]=="REQUEST"{"출고 요청"}else{"직접 출고"}
}
pub struct SettingsView{
    tab:SettingsTab,
    tab_snapshots:crate::view_state::NavigationSnapshots<8>,
    source:Value,
    draft:Value,
    loaded:bool,
    loading:crate::screen_refresh::ReadRefresh<Value>,
    saving:Option<(SaveKind,Pending)>,
    folder_picker:Option<(String,Receiver<Result<Option<String>,String>>)>,
    requested_tab:Option<SettingsTab>,
    switch_after_save:bool,
    reload_confirmation:bool,
    account_transfer:Option<AccountTransfer>,
    sender_modal:Option<SenderModal>,
    dispatch_modal:Option<DispatchModal>,
    business_modal:Option<BusinessModal>,
    channel_modal:Option<ChannelModal>,
    dispatch_usage_job:crate::latest_job::LatestJob<Value>,
    dispatch_usage_revision:Option<u64>,
    dispatch_usage:Value,
    pub error:Option<String>,
    notice:Option<String>,
    address_query:String,
    address_job:crate::latest_job::LatestJob<AddressReply>,
    address_install_job:crate::latest_job::LatestJob<String>,
}
fn settings(state:&Value)->&Value{
    state.get("settings").unwrap_or(&Value::Null)
}
fn field(value:&Value,key:&str)->String{
    value.get(key).and_then(Value::as_str).unwrap_or("").to_owned()
}
fn canonical(key:&str,value:Option<&Value>)->Value{
    match key{
        "uiScale"=>json!(value.and_then(Value::as_u64).unwrap_or(100)),
        "senderOfficialAddress"=>value.filter(|v|v.is_object()).cloned().unwrap_or(Value::Null),
        "priceTiers"=>{
            let mut slots=value.cloned().unwrap_or_else(||bando_data_access::price_tiers::slots(&Value::Null));
            for row in slots.as_array_mut().into_iter().flatten(){
                if let Some(name)=row["name"].as_str().map(|name|name.trim().to_owned()){row["name"]=json!(name);}
            }
            slots
        },
        "dispatchLocations"=>value.filter(|v|v.is_array()).cloned().unwrap_or_else(||json!([
            {"id":"STORE","name":"매장","mode":"DIRECT","active":true},
            {"id":"FACTORY","name":"공장","mode":"REQUEST","active":true}
        ])),
        "accounts"|"businessProfiles"|"senderProfiles"|"salesChannels"=>value.filter(|v|v.is_array())
            .cloned().unwrap_or_else(||json!([])),
        "brandAccounts"=>json!({
            "BANDOSTAND":value.and_then(|v|v.get("BANDOSTAND"))
                .and_then(Value::as_str).unwrap_or(""),
            "BANDOMALL":value.and_then(|v|v.get("BANDOMALL"))
                .and_then(Value::as_str).unwrap_or(""),
        }),
        _=>json!(value.and_then(Value::as_str).unwrap_or("")),
    }
}
const EDIT_KEYS:[&str;20]=[
    "uiScale","operatorName","senderName","senderAddress","senderPostcode",
    "senderPhone","senderMobile","senderOfficialAddress","accounts","defaultAccountId","brandAccounts",
    "excelDirectory","factoryReplyDirectory","orderImageInboxDirectory",
    "businessProfiles","senderProfiles","salesChannels","defaultBusinessId","dispatchLocations","priceTiers"
];
fn diff(saved:&Value,edited:&Value,only_scale:bool)->(Value,Value){
    let mut changes=Map::new();
    let mut expected=Map::new();
    for key in EDIT_KEYS{
        if only_scale && key!="uiScale"{continue;}
        let before=canonical(key,saved.get(key));
        let after=canonical(key,edited.get(key));
        if before==after{continue;}
        changes.insert(key.to_owned(),after);
        expected.insert(key.to_owned(),saved.get(key).cloned().unwrap_or(Value::Null));
    }
    if changes.contains_key("businessProfiles")&&edited["businessProfiles"].as_array().is_some_and(|rows|rows.iter().any(|r|
        r.get("legacyAccountKey").is_some()&&!saved["businessProfiles"].as_array().is_some_and(|old|old.iter().any(|b|
            b["id"]==r["id"]&&b["legacyAccountKey"]==r["legacyAccountKey"])))){
        for key in ["brandAccounts","defaultAccountId"]{
            changes.insert(key.into(),canonical(key,edited.get(key)));
            expected.insert(key.into(),saved.get(key).cloned().unwrap_or(Value::Null));
        }
    }
    if changes.contains_key("senderProfiles")&&bando_data_access::legacy_sender(saved).is_none()&&bando_data_access::legacy_sender(edited).is_some(){
        for key in ["senderName","senderAddress","senderPostcode","senderPhone","senderMobile","senderOfficialAddress"]{
            changes.insert(key.into(),canonical(key,edited.get(key)));
            expected.insert(key.into(),saved.get(key).cloned().unwrap_or(Value::Null));
        }
    }
    if changes.contains_key("senderAddress")||changes.contains_key("senderPostcode")||changes.get("senderOfficialAddress").is_some_and(Value::is_object){
        for key in ["senderAddress","senderPostcode","senderOfficialAddress"]{
            changes.insert(key.to_owned(),canonical(key,edited.get(key)));
            expected.insert(key.to_owned(),saved.get(key).cloned().unwrap_or(Value::Null));
        }
    }
    (Value::Object(changes),Value::Object(expected))
}
fn changed(saved:&Value,edited:&Value)->bool{
    !diff(saved,edited,false).0.as_object().is_none_or(Map::is_empty)
}
/// Prepare an explicit, non-destructive import of populated legacy settings.
/// Blank factory defaults are not evidence of a registered company.
fn legacy_directory_import_flags(draft:&Value)->(bool,bool){
    let name=draft["senderName"].as_str().unwrap_or("");
    let sender_present=!name.trim().is_empty() &&
        ["senderAddress","senderPostcode","senderPhone","senderMobile"].iter()
            .any(|key|!draft[*key].as_str().unwrap_or("").trim().is_empty());
    let bando_present=(sender_present&&name.trim()=="반도스탠드")||
        ["BANDOSTAND","BANDOMALL"].iter().any(|key|!draft["brandAccounts"][*key].as_str().unwrap_or("").is_empty());
    (sender_present&&draft["senderProfiles"].as_array().is_none_or(Vec::is_empty),
        bando_present&&draft["businessProfiles"].as_array().is_none_or(Vec::is_empty))
}
fn legacy_directory_import(draft:&Value)->Option<Value>{
    let (import_sender,import_business)=legacy_directory_import_flags(draft);
    if !import_sender&&!import_business{return None;}
    let name=field(draft,"senderName");
    let brand_account=|key:&str|field(&draft["brandAccounts"],key);
    let mut next=draft.clone();
    if import_sender{
        next["senderProfiles"]=json!([{
            "id":"legacy-default-sender","name":name,"active":true,
            "postcode":field(draft,"senderPostcode"),
            "address":field(draft,"senderAddress"),
            "phone":field(draft,"senderPhone"),"mobile":field(draft,"senderMobile"),
            "officialAddress":draft["senderOfficialAddress"].clone()
        }]);
    }
    if import_business{
        let mut profiles=Vec::new();
        for (key,id,name) in [
            ("BANDOSTAND","legacy-bandostand","반도스탠드"),
            ("BANDOMALL","legacy-bandomall","반도몰")
        ]{
            let account=brand_account(key);
            // Match the legacy account resolver: the ordinary business
            // falls back to the global default, never the mall account.
            let account=if key=="BANDOSTAND"&&account.is_empty(){field(draft,"defaultAccountId")}else{account};
            let mut row=json!({"id":id,"name":name,"active":true});
            if !account.is_empty(){
                row["accountId"]=json!(account);
            }
            // A shared sender is not automatically attributed to another company.
            if key=="BANDOSTAND"&&next["senderProfiles"].as_array().is_some_and(|rows|
                rows.iter().any(|row|field(row,"id")=="legacy-default-sender"&&field(row,"name")==name)){
                row["senderId"]=json!("legacy-default-sender");
            }
            profiles.push(row);
        }
        next["businessProfiles"]=json!(profiles);
    }
    Some(next)
}

fn account_complete(account:&Value)->bool {
    ["bank","number","holder"].iter().all(|field|
        account.get(field).and_then(Value::as_str)
            .is_some_and(|value|!value.trim().is_empty())
    )
}
/// A Settings text field keeps the shared 36pt input style but not the
/// available width of an entire management card.
fn edit_input_width(
    ui:&mut Ui,draft:&mut Value,key:&str,label:&str,width:f32
){
    let mut current=if key=="senderName"{
        canonical(key,draft.get(key)).as_str().unwrap_or("").to_owned()
    }else{field(draft,key)};
    let response=crate::popup::modal_labeled_row(ui,label,|line|{
        let width=width.min(line.available_width());
        if matches!(key,"senderPhone"|"senderMobile"){
            crate::input::phone_field(line,&mut current,width,None)
        }else{crate::input::flexible_text_field(line,&mut current,width,"")}
    });
    if response.changed(){
        if key=="senderAddress"&&field(draft,key)!=current{
            draft["senderPostcode"]=json!("");
            draft["senderOfficialAddress"]=Value::Null;
        }else if key=="senderPostcode"&&field(draft,key)!=current{
            draft["senderOfficialAddress"]=Value::Null;
        }else if key=="address"&&field(draft,key)!=current&&draft.get("postcode").is_some(){
            draft["postcode"]=json!("");
            if let Some(object)=draft.as_object_mut(){object.remove("officialAddress");}
        }else if key=="postcode"&&field(draft,key)!=current{
            if let Some(object)=draft.as_object_mut(){object.remove("officialAddress");}
        }
        draft[key]=json!(current);
    }
}
// Reserve the same gap and action geometry that the actual footer uses.
fn settings_save_reserve()->f32{
    crate::button::action_style(ButtonRole::Primary,true,false).0+theme::SPACE_8
}
fn account_table_columns()->[f32;4]{
    let [bank,number,holder]=theme::SETTINGS_ACCOUNT_FIELD_WIDTHS;
    [bank,number,holder,theme::SETTINGS_ACCOUNT_ACTION_COLUMN_WIDTH]
}
// Reserve ten rows of space; only actual account rows are painted.
const ACCOUNT_VISIBLE_ROWS:usize=10;

fn section(ui:&mut Ui,title:&str,body:impl FnOnce(&mut Ui)){
    crate::popup::modal_form_row_spacing(ui);
    crate::settings_help::heading(ui,title);
    crate::ui_primitives::section_divider(ui);
    body(ui);
}
fn card(ui:&mut Ui,title:&str,body:impl FnOnce(&mut Ui)){
    crate::card::measured_management_section_card(ui,|content|{
        section(content,title,body);
    });
}
fn account_display(account:&Value)->String{
    format!("{} {} {}",field(account,"bank"),field(account,"number"),field(account,"holder"))
}
fn directory_picker(ui:&mut Ui,row:&mut Value,key:&str,label:&str,options:&[Value],account:bool){
    let mut selected=field(row,key);
    let display=|item:&Value|if account{account_display(item)}else{field(item,"name")};
    let preview=options.iter().find(|item|field(item,"id")==selected)
        .map(display).unwrap_or_else(||"미지정".to_owned());
    crate::popup::modal_labeled_row_with_width(ui,label,theme::MODAL_FORM_WIDE_LABEL_WIDTH,|line|{
        crate::dropdown::management_dropdown(
            line,crate::dropdown::DropdownCaption::new(&preview,selected.is_empty()),
            line.available_width().min(theme::SETTINGS_ACCOUNT_PICKER_MAX_WIDTH),true,|choices|{
                crate::dropdown::management_dropdown_option(choices,&mut selected,String::new(),"미지정");
                for item in options{
                    if item["active"].as_bool()==Some(false)||(account&&!account_complete(item)){continue;}
                    crate::dropdown::management_dropdown_option(
                        choices,&mut selected,field(item,"id"),&display(item)
                    );
                }
            }
        );
    });
    if field(row,key)!=selected{row[key]=json!(selected);}
}
fn settings_title_row(
    ui:&mut Ui,conflict:bool,restore_enabled:bool
)->(bool,Option<egui::Rect>,egui::Rect,f32){
    let mut restore=false;
    let mut restore_rect=None;
    let mut title_rect=egui::Rect::NOTHING;
    let mut content_right=0.0;
    crate::ui_layout::management_page_title_top_gap(ui);
    crate::ui_layout::management_top_content(ui,|top|{
        let width=top.available_width().max(1.0);
        content_right=top.available_rect_before_wrap().right();
        let row=top.shared_allocate_ui_with_layout(
            Vec2::new(width,theme::ACTION_STANDARD_HEIGHT),
            Layout::left_to_right(Align::Center),
            |heading|{
                heading.label(typography::page_heading("설정"));
                if conflict{
                    heading.with_layout(Layout::right_to_left(Align::Center),|actions|{
                        let response=crate::button::action(
                            actions,"저장된 설정 불러오기",
                            ButtonRole::Standard,restore_enabled
                        );
                        restore_rect=Some(response.rect);
                        restore=response.clicked();
                    });
                }
            }
        );
        title_rect=row.response.rect;
    });
    (restore,restore_rect,title_rect,content_right)
}

impl SettingsView{
    pub fn new(gateway:Arc<dyn BandoGateway>,ctx:Context)->Self{
        let mut loading=crate::screen_refresh::ReadRefresh::default();
        loading.submit_required(ctx,move||gateway.load_settings());
        Self{
            tab:SettingsTab::Basic,tab_snapshots:crate::view_state::NavigationSnapshots::new(0),source:Value::Null,draft:Value::Null,
            loaded:false,loading,saving:None,
            folder_picker:None,requested_tab:None,switch_after_save:false,
            reload_confirmation:false,account_transfer:None,sender_modal:None,dispatch_modal:None,business_modal:None,channel_modal:None,
            dispatch_usage_job:crate::latest_job::LatestJob::default(),dispatch_usage_revision:None,dispatch_usage:Value::Null,
            error:None,notice:None,address_query:String::new(),
            address_job:crate::latest_job::LatestJob::default(),
            address_install_job:crate::latest_job::LatestJob::default()
        }
    }
    pub(crate) fn suspend_navigation(&mut self,now:std::time::Instant){
        self.tab_snapshots.suspend(now);
        // A reception edit can change explicit directory references without
        // changing the operating settings revision.
        self.dispatch_usage_job.invalidate();self.dispatch_usage_revision=None;self.dispatch_usage=Value::Null;
    }
    fn sync_tab_navigation(&mut self){
        self.tab_snapshots.visit(self.tab as usize,std::time::Instant::now());
    }
    pub(crate) fn reset_navigation(&mut self){
        if self.dirty()||self.busy(){return;}
        self.tab=SettingsTab::Basic;self.tab_snapshots=crate::view_state::NavigationSnapshots::new(0);
    }
    pub fn dirty(&self)->bool{
        self.loaded && changed(settings(&self.source),&self.draft)
    }
    pub fn busy(&self)->bool{
        self.loading.pending()||self.saving.is_some()||
            self.folder_picker.is_some()||self.address_job.pending()||self.account_transfer.is_some()||self.sender_modal.is_some()||self.dispatch_modal.is_some()||self.business_modal.is_some()||self.channel_modal.is_some()
    }
    pub fn read_only(&self)->bool {
        self.loading.required() || self.source.get("readOnly").and_then(Value::as_bool).unwrap_or(true)
    }
    pub fn discard(&mut self){
        self.draft=settings(&self.source).clone();
        self.address_query.clear();
        self.error=None;
        self.requested_tab=None;
        self.switch_after_save=false;
    }
    fn reload(&mut self,gateway:Arc<dyn BandoGateway>,ctx:Context){
        // Keep the previous view until the requested reload is verified.
        self.loading.submit_required(ctx,move||gateway.load_settings());
    }
    pub fn poll(&mut self,ctx:&Context){
        if let Some(result)=self.dispatch_usage_job.poll(){
            match result{
                Ok(usage)=>self.dispatch_usage=usage,
                Err(error)=>{self.dispatch_usage=Value::Null;self.error=Some(error);}
            }
        }
        if let Some(Err(error))=self.address_install_job.poll(){
            crate::floating_notice::publish(ctx,"settings.action",crate::floating_notice::Tone::Error,error);
        }
        if let Some(answer)=self.address_job.poll(){
            match answer{
                Ok(AddressReply{address,postcode,result})=>{
                    if field(&self.draft,"senderAddress")==address&&field(&self.draft,"senderPostcode")==postcode{
                        self.draft["senderPostcode"]=result["postcode"].clone();
                        self.draft["senderOfficialAddress"]=result["officialAddress"].clone();
                        self.notice=Some("공식 우편번호를 확인했습니다. 설정을 저장하세요.".into());
                    }
                },
                Err(error)=>self.error=Some(error),
            }
        }
        match self.loading.poll(){
            Some(Ok(state))=>{
                self.draft=settings(&state).clone();
                self.source=state;
                self.dispatch_usage_job.invalidate();self.dispatch_usage_revision=None;self.dispatch_usage=Value::Null;
                self.loading.verified();
                self.loaded=true;self.error=None;
                self.apply_scale(ctx);
            }
            Some(Err(error))=>{self.error=Some(error);self.loaded=true;}
            None=>{}
        }
        if let Some((kind,rx))=self.saving.as_ref(){
            match rx.try_recv(){
                Ok(Ok(mut state))=>{
                    let notice=state.as_object_mut().and_then(|map|map.remove("saveNotice"))
                        .and_then(|value|value.as_str().map(str::to_owned));
                    let was_scale=*kind==SaveKind::Scale;
                    // A scale-only save may run while unrelated draft fields
                    // are dirty. Keep those employee edits untouched.
                    if was_scale{
                        self.source=state;
                        self.draft["uiScale"]=settings(&self.source)["uiScale"].clone();
                    }else{
                        self.source=state;
                        self.draft=settings(&self.source).clone();
                    }
                    self.saving=None;self.error=None;
                    crate::display_format::publish_dispatch_labels(ctx,settings(&self.source));
                    self.notice=Some(notice.unwrap_or_else(||"설정을 저장했습니다.".into()));
                    self.apply_scale(ctx);
                    if self.switch_after_save{
                        if let Some(next)=self.requested_tab.take(){self.tab=next;}
                        self.switch_after_save=false;
                    }
                }
                Ok(Err(error))=>{
                    self.saving=None;self.error=Some(error);
                    self.switch_after_save=false;
                }
                Err(mpsc::TryRecvError::Disconnected)=>{
                    self.saving=None;
                    self.error=Some("설정 저장 연결이 중단되었습니다.".into());
                    self.switch_after_save=false;
                }
                Err(mpsc::TryRecvError::Empty)=>{}
            }
        }
        if let Some((key,rx))=self.folder_picker.as_ref(){
            match rx.try_recv(){
                Ok(Ok(selected))=>{
                    if let Some(path)=selected{self.draft[key]=json!(path);}
                    self.folder_picker=None;
                }
                Ok(Err(error))=>{
                    self.error=Some(error);
                    self.folder_picker=None;
                }
                Err(mpsc::TryRecvError::Disconnected)=>{
                    self.error=Some("폴더 선택을 완료하지 못했습니다.".into());
                    self.folder_picker=None;
                }
                Err(mpsc::TryRecvError::Empty)=>{}
            }
        }
    }
    fn apply_scale(&self,ctx:&Context){
        if let Some(scale)=settings(&self.source).get("uiScale").and_then(Value::as_u64){
            if matches!(scale,90|100|110|125){
                ctx.set_zoom_factor(scale as f32/100.0);
            }
        }
    }
    pub fn save(&mut self,gateway:Arc<dyn BandoGateway>,ctx:Context){
        self.save_keys(gateway,ctx,SaveKind::Regular);
    }
    fn save_keys(&mut self,gateway:Arc<dyn BandoGateway>,ctx:Context,kind:SaveKind){
        if !self.loaded || self.busy() || self.read_only(){return;}
        let (changes,expected)=diff(
            settings(&self.source),&self.draft,kind==SaveKind::Scale
        );
        if changes.as_object().is_none_or(Map::is_empty){
            if self.switch_after_save{
                if let Some(tab)=self.requested_tab.take(){self.tab=tab;}
                self.switch_after_save=false;
            }
            return;
        }
        crate::floating_notice::dispatch_pointer(&ctx,"settings.action");
        let (tx,rx)=mpsc::channel();
        self.saving=Some((kind,rx));
        self.error=None;
        self.notice=None;
        thread::spawn(move||{
            let result=gateway.patch_settings(changes,expected);
            let _=tx.send(result);
            ctx.request_repaint();
        });
    }
    pub fn request_tab(&mut self,next:SettingsTab){
        if self.tab==next || self.busy(){return;}
        if self.dirty(){self.requested_tab=Some(next);}
        else{self.tab=next;}
    }
    pub fn has_tab_confirmation(&self)->bool{
        self.requested_tab.is_some()
    }
    pub fn show_tab_confirmation(
        &mut self,ctx:&Context,area:egui::Rect,gateway:Arc<dyn BandoGateway>
    ){
        if self.requested_tab.is_none(){return;}
        crate::popup::modal_backdrop(ctx,"settings-tab-changes-backdrop",false);
        match crate::popup::show_settings_save_confirmation(
            ctx,area,"settings-tab-unsaved","저장하지 않은 변경사항",
            "현재 탭에서 수정한 설정이 있습니다. 변경사항을 저장할까요?",
            "저장하고 이동",!self.busy(),!self.busy()&&!self.read_only()
        ){
            crate::popup::ChangeDecision::Cancel=>{
                self.requested_tab=None;
                self.switch_after_save=false;
            },
            crate::popup::ChangeDecision::Save=>{
                self.switch_after_save=true;
                self.save(gateway.clone(),ctx.clone());
            }
            crate::popup::ChangeDecision::Discard=>{
                self.draft=settings(&self.source).clone();
                if let Some(next)=self.requested_tab.take(){self.tab=next;}
            }
            crate::popup::ChangeDecision::Pending=>{}
        }
    }
    fn choose_folder(&mut self,key:&str,ctx:Context){
        if self.folder_picker.is_some()||self.saving.is_some()||self.read_only(){return;}
        crate::floating_notice::dispatch_pointer(&ctx,"settings.action");
        let key=key.to_owned();
        let (tx,rx)=mpsc::channel();
        self.folder_picker=Some((key.clone(),rx));
        thread::spawn(move||{
            #[cfg(target_os="windows")]
            let picked=(||->Result<Option<String>,String>{
                let Some(path)=rfd::FileDialog::new()
                    .set_title("폴더 선택").pick_folder() else{
                    return Ok(None);
                };
                let path=std::fs::canonicalize(&path)
                    .map_err(|_|"선택한 폴더에 접근할 수 없습니다.".to_owned())?;
                if !path.is_dir(){
                    return Err("파일이 아닌 폴더를 선택해야 합니다.".into());
                }
                if key=="excelDirectory"{
                    // The original Tauri choose_excel_directory creates
                    // these five top-level business folders when accepted.
                    for name in [
                        "공장 발송","매장 발송","공장 회신","상품 관리","거래처 관리"
                    ]{
                        let child=path.join(name);
                        std::fs::create_dir_all(&child)
                            .map_err(|e|format!("{name} 보관 폴더 생성 실패: {e}"))?;
                        let resolved=std::fs::canonicalize(&child)
                            .map_err(|_|"보관함 폴더를 확인할 수 없습니다.".to_owned())?;
                        if !resolved.starts_with(&path){
                            return Err("Excel 하위 폴더가 보관함 밖에 있습니다.".into());
                        }
                    }
                }
                Ok(Some(path.to_string_lossy().into_owned()))
            })();
            #[cfg(not(target_os="windows"))]
            let picked:Result<Option<String>,String>=Ok(None);
            let _=tx.send(picked);
            ctx.request_repaint();
        });
    }
    fn open_folder(&mut self,path:&str){
        if !std::path::Path::new(path).is_dir(){
            self.error=Some("설정된 보관함 폴더를 찾을 수 없습니다.".into());
            return;
        }
        #[cfg(target_os="windows")]
        {
            if open::that(path).is_err(){
                self.error=Some("보관함 폴더를 열 수 없습니다.".into());
            }
        }
        #[cfg(not(target_os="windows"))]
        {self.error=Some("폴더 열기는 Windows 환경에서 사용할 수 있습니다.".into());}
    }
    pub fn show_page(&mut self,ui:&mut Ui,gateway:Arc<dyn BandoGateway>){
        crate::ui_layout::apply_spacing_role(ui,crate::ui_layout::SpacingRole::ExplicitVertical);
        self.poll(ui.ctx());
        crate::floating_notice::sync(
            ui.ctx(),"settings.result","settings.action",
            crate::floating_notice::Tone::Success,self.notice.as_deref()
        );
        crate::floating_notice::sync(
            ui.ctx(),"settings.error","settings.action",
            crate::floating_notice::Tone::Error,self.error.as_deref()
        );
        // Conflict recovery stays in the existing title bar instead of
        // inserting a row between tabs and content on an async error.
        let conflict=self.error.as_deref().is_some_and(|error|
            error.contains("다른 화면에서 바뀌었습니다")
                ||error.contains("다른 작업에서 변경된 설정")
                ||error.contains("설정 충돌")
        );
        let (reload,_,_,_)=settings_title_row(
            ui,conflict,!self.busy()
        );
        if reload{self.reload_confirmation=true;}
        ui.add_space(theme::SPACE_8);
        let selected_tab=crate::ui_layout::management_top_content(ui,|top|{
            let width=top.available_width();
            crate::scrollbar::scroll_area(crate::scrollbar::ScrollAxes::Horizontal)
                .id_salt("settings-management-tabs")
                .max_width(width)
                .auto_shrink([false,true])
                .show(top,|tabs|crate::button::management_tabs(tabs,&SettingsTab::DISPLAY_ORDER.map(|tab|(tab.label(),self.tab==tab,true)))).inner
        });
        if let Some(tab)=selected_tab {
            self.request_tab(SettingsTab::DISPLAY_ORDER[tab]);
        }
        ui.add_space(theme::SPACE_12);
        self.sync_tab_navigation();
        ui.push_id(("settings-navigation",self.tab as usize,self.tab_snapshots.epoch(self.tab as usize)),|ui|{
        if !self.loaded || self.source.is_null(){
            crate::card::management_pending_primary_card(ui);
            return;
        }
        let editable=!self.read_only() && !self.busy();
        if self.tab==SettingsTab::Basic{
            self.show_basic(ui,editable,Arc::clone(&gateway));
        }else{
            let has_save=self.tab!=SettingsTab::System;
            let body_height=(ui.available_height()-if has_save{
                settings_save_reserve()
            }else{0.0}).max(1.0);
            crate::scrollbar::apply_management_scroll_role(ui,crate::scrollbar::ManagementScrollRole::Standard);
            crate::scrollbar::scroll_area(crate::scrollbar::ScrollAxes::Vertical)
                .id_salt(("settings-view",self.tab.label()))
                .max_height(body_height)
                .auto_shrink([false,false])
                .show(ui,|scroll|{
                    match self.tab{
                        SettingsTab::Business=>{
                            self.show_legacy_import(scroll,editable);
                            self.show_legacy_account_review(scroll,editable);
                            self.show_business_registry(scroll,editable,Arc::clone(&gateway));
                        },
                        SettingsTab::Accounts=>self.show_accounts(scroll,editable,Arc::clone(&gateway)),

                        SettingsTab::Senders=>{
                            self.show_sender_registry(scroll,editable);
                            self.show_legacy_sender_review(scroll,editable);
                        },
                        SettingsTab::Channels=>self.show_channel_registry(scroll,editable,Arc::clone(&gateway)),
                        SettingsTab::Files=>self.show_files(scroll,editable),
                        SettingsTab::System=>self.show_system(scroll),
                        SettingsTab::Origins=>self.show_dispatch_locations(scroll,editable,Arc::clone(&gateway)),
                        SettingsTab::Basic=>unreachable!(),
                    }
                });
            if has_save{self.save_bar(ui,gateway);}
        }
        });
    }
    /// Keep the save control outside the page viewport. The account list
    /// has its own bounded viewport; the page can still scroll at small sizes.
    fn show_basic(&mut self,ui:&mut Ui,editable:bool,gateway:Arc<dyn BandoGateway>){
        let body_height=(ui.available_height()-settings_save_reserve()).max(1.0);
        crate::scrollbar::apply_management_scroll_role(ui,crate::scrollbar::ManagementScrollRole::Standard);
        crate::scrollbar::scroll_area(crate::scrollbar::ScrollAxes::Vertical)
            .id_salt("settings-basic-body")
            .max_height(body_height)
            .auto_shrink([false,false])
            .show(ui,|body|{
                self.show_basic_body(body,editable,Arc::clone(&gateway));
            });
        self.save_bar(ui,gateway);
    }
    fn show_basic_body(&mut self,ui:&mut Ui,editable:bool,gateway:Arc<dyn BandoGateway>){
        self.show_work_settings(ui,editable,gateway);
        ui.add_space(theme::SPACE_12);
        self.show_price_tiers(ui,editable&&self.source["mode"]=="business");
    }
    fn show_price_tiers(&mut self,ui:&mut Ui,editable:bool){
        let mut slots=bando_data_access::price_tiers::slots(&self.draft);
        let mut changed=false;
        card(ui,"가격 단계 관리",|form|{
            form.add_enabled_ui(editable,|form|{
                let rows=slots.as_array_mut().expect("fixed price slots");
                for (index,row) in rows.iter_mut().enumerate(){
                    if row["active"]!=true{continue;}
                    form.push_id(("price-tier",index),|line|{
                        line.horizontal(|line|{
                            let mut name=field(row,"name");
                            if crate::input::flexible_text_field(line,&mut name,theme::SETTINGS_OPERATOR_FIELD_WIDTH,"").changed(){
                                row["name"]=json!(name);changed=true;
                            }
                            if index>=3&&crate::button::action(line,"삭제",ButtonRole::Quiet,true).clicked(){
                                row["name"]=json!(bando_data_access::price_tiers::name(settings(&self.source),bando_data_access::price_tiers::IDS[index]));
                                row["active"]=json!(false);changed=true;
                            }
                        });
                    });
                }
                if let Some(row)=rows.iter_mut().find(|row|row["active"]==false){
                    if crate::button::action(form,"가격 단계 추가",ButtonRole::Standard,true).clicked(){row["active"]=json!(true);changed=true;}
                }
            });
        });
        if changed{self.draft["priceTiers"]=slots;}
    }
    fn show_legacy_import(&mut self,ui:&mut Ui,editable:bool){
        let (_,business)=legacy_directory_import_flags(&self.draft);
        if !business{return;}
        card(ui,"기존 설정 이관",|form|{
            form.label(typography::body("기존 반도 사업자별 추천 계좌를 사업자 목록으로 가져옵니다. 기존 정보는 유지되며 저장 전 확인할 수 있습니다."));
            if crate::button::action(form,"기존 설정 가져오기",ButtonRole::Standard,editable).clicked(){
                let Some(mut import)=legacy_directory_import(&self.draft)else{return;};
                // Sender migration belongs to the sender registry review. Keep
                // the original business import and only existing sender links.
                if self.draft["senderProfiles"].as_array().is_none_or(Vec::is_empty){
                    import["senderProfiles"]=self.draft["senderProfiles"].clone();
                    if import["senderProfiles"].is_null(){
                        if let Some(map)=import.as_object_mut(){map.remove("senderProfiles");}
                    }
                    for row in import["businessProfiles"].as_array_mut().into_iter().flatten(){
                        if row["senderId"]=="legacy-default-sender"{row.as_object_mut().unwrap().remove("senderId");}
                    }
                }
                match bando_data_access::validate_business_directory(&import){
                    Ok(())=>{
                        self.draft=import;
                        self.error=None;
                        self.notice=Some("가져온 사업자 정보를 확인하고 저장하세요.".into());
                    }
                    Err(error)=>self.error=Some(error),
                }
            }
        });
        ui.add_space(theme::SPACE_12);
    }

    /// Existing settings are reviewed in their new owner screen, never changed
    /// during load. A stable imported ID or a unique exact name is proposed;
    /// clicking an action and saving establishes the explicit durable binding.
    fn show_legacy_account_review(&mut self,ui:&mut Ui,editable:bool){
        if !bando_data_access::has_unresolved_legacy_accounts(&self.draft){return;}
        let mut chosen:Option<(String,String,String)>=None;
        card(ui,"기존 추천 계좌 정리",|form|{
            form.label(typography::body("사업자 주 사용 계좌로 기존 추천 설정을 정리합니다. 선택 후 저장해야 적용됩니다."));
            let accounts=self.draft["accounts"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            let profiles=self.draft["businessProfiles"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            let account_label=|id:&str|accounts.iter().find(|a|a["id"].as_str()==Some(id))
                .map(account_display).unwrap_or_else(||if id.is_empty(){"미지정".into()}else{format!("등록 정보 없음 ({id})")});
            for (key,legacy_id,name) in [("BANDOSTAND","legacy-bandostand","반도스탠드"),("BANDOMALL","legacy-bandomall","반도몰")]{
                if bando_data_access::legacy_account_business(&self.draft,key).is_some(){continue;}
                let brand=field(&self.draft["brandAccounts"],key);
                let default=field(&self.draft,"defaultAccountId");
                if brand.is_empty()&&default.is_empty(){continue;}
                let legacy=if brand.is_empty(){default}else{brand.clone()};
                let exact:Vec<&Value>=profiles.iter().filter(|r|field(r,"id")==legacy_id).collect();
                let candidates:Vec<&Value>=if exact.is_empty(){
                    profiles.iter().filter(|r|field(r,"name").trim()==name).collect()
                }else{exact};
                form.label(typography::body(name));
                form.label(typography::body(&format!("기존 추천: {}",account_label(&legacy))));
                if key=="BANDOMALL"&&brand.is_empty(){
                    form.label(typography::body("기존 정산 기본 계좌와 자동 안내의 미지정 상태가 다릅니다. 사용할 계좌를 직접 확인하세요."));
                }
                if candidates.len()!=1{
                    form.label(typography::body("대응 사업자를 하나로 확인할 수 없습니다. 사업자 등록 정보를 확인하세요."));
                    continue;
                }
                let row=candidates[0];let id=field(row,"id");let current=field(row,"accountId");
                if row["active"].as_bool()==Some(false)||row.get("legacyAccountKey").is_some(){
                    form.label(typography::body("사용 중인 미연결 사업자를 확인하세요."));
                    continue;
                }
                form.label(typography::body(&format!("{} 주 사용 계좌: {}",field(row,"name"),account_label(&current))));
                let valid=|id:&str|accounts.iter().any(|a|a["id"].as_str()==Some(id)&&account_complete(a));
                form.horizontal(|actions|{
                    if crate::button::action(actions,if current==legacy{"연결 유지"}else{"기존 추천 계좌 사용"},
                        ButtonRole::Standard,editable&&valid(&legacy)).clicked(){
                        chosen=Some((key.into(),id.clone(),legacy.clone()));
                    }
                    if current!=legacy&&crate::button::action(actions,"사업자 계좌 사용",ButtonRole::Standard,
                        editable&&valid(&current)).clicked(){
                        chosen=Some((key.into(),id.clone(),current.clone()));
                    }
                });
            }
        });
        if let Some((key,id,account))=chosen{
            let mut next=self.draft.clone();
            if let Some(row)=next["businessProfiles"].as_array_mut().and_then(|rows|rows.iter_mut().find(|r|r["id"].as_str()==Some(id.as_str()))){
                row["accountId"]=json!(account);row["legacyAccountKey"]=json!(key);
                match bando_data_access::project_legacy_accounts(&mut next).and_then(|_|bando_data_access::validate_business_directory(&next)){
                    Ok(())=>{self.draft=next;self.error=None;self.notice=Some("추천 계좌 연결을 확인하고 저장하세요.".into());}
                    Err(error)=>self.error=Some(error),
                }
            }
        }
        ui.add_space(theme::SPACE_12);
    }
    fn ensure_directory_usage(&mut self,ui:&Ui,gateway:Arc<dyn BandoGateway>)->Option<u64>{
        let revision=self.source["revision"].as_u64();
        if let Some(revision)=revision{
            if self.dispatch_usage_revision!=Some(revision){
                self.dispatch_usage_revision=Some(revision);self.dispatch_usage=Value::Null;
                let gateway=Arc::clone(&gateway);
                self.dispatch_usage_job.submit(ui.ctx().clone(),move||gateway.dispatch_location_usage(revision));
            }
        }
        revision
    }
    fn show_dispatch_locations(&mut self,ui:&mut Ui,editable:bool,gateway:Arc<dyn BandoGateway>){
        let revision=self.ensure_directory_usage(ui,gateway);
        let rows=canonical("dispatchLocations",self.draft.get("dispatchLocations")).as_array().cloned().unwrap_or_default();
        let saved=canonical("dispatchLocations",settings(&self.source).get("dispatchLocations"));
        let ready=self.dispatch_usage["revision"].as_u64()==revision&&self.dispatch_usage["locations"].is_object();
        let dirty=self.dirty();
        let mut open=None;let mut delete=None;let mut toggle=None;
        ui.scope(|ui|{
            let width=ui.available_width().min(theme::SETTINGS_DISPATCH_CARD_MAX_WIDTH);
            ui.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::Bounded,width);
            crate::card::measured_management_section_card(ui,|form|{
            crate::popup::modal_form_row_spacing(form);
            form.horizontal(|header|{
                crate::settings_help::heading(header,"입출고지 관리");
                header.with_layout(Layout::right_to_left(Align::Center),|actions|{
                    if crate::button::action(actions,"＋ 입출고지 추가",ButtonRole::Standard,editable).clicked(){
                        open=Some(DispatchModal{row:json!({"mode":"DIRECT","active":true}),mode_locked:false,transfer:None,pending:None,error:None});
                    }
                });
            });
            crate::ui_primitives::section_divider(form);
            crate::table::registry_table_min_rows(form,"dispatch-registry",["입출고지 명칭","주소","출고 방식",""],
                crate::table::RegistryColumns::balanced_text(theme::SETTINGS_DISPATCH_COLUMNS,3).left_text_headings(),
                10,rows.len(),|_|false,|row,cells,i,_|{
                    let location=&rows[i];let id=field(location,"id");let legacy=matches!(id.as_str(),"STORE"|"FACTORY");
                    let persisted=saved.as_array().is_some_and(|r|r.iter().any(|r|r["id"].as_str()==Some(id.as_str())));
                    let counts:Option<[usize;6]>=if !persisted{Some([0;6])}else if ready{
                        serde_json::from_value(self.dispatch_usage["locations"][&id].clone()).ok()
                    }else{None};
                    let channel_count=bando_data_access::channel_dispatch_reference_count(&self.draft,&id);
                    let used=counts.is_none_or(|c|c.iter().any(|n|*n>0))||!field(location,"senderId").is_empty()||channel_count>0;
                    let reason=if legacy{"기존 출고 방식에 연결된 출고지입니다.".to_owned()}else if let Some(c)=counts{
                        let mut reasons=["상품","개별 운임","배송 그룹","기본 송하인"].into_iter().zip(c)
                            .filter_map(|(name,n)|(n>0).then(||format!("{name} {n}개에서 사용 중"))).collect::<Vec<_>>();
                        if c[5]>0{reasons.push("기존 업무 기록에서 사용 중".into());}
                        if c[3]==0&&!field(location,"senderId").is_empty(){reasons.push("기본 송하인에서 사용 중".into());}
                        if channel_count>0{reasons.push(format!("판매 경로 {channel_count}개에서 사용 중"));}
                        reasons.join("\n")
                    }else{"입출고지 연결 정보 확인 중 또는 조회 실패".into()};
                    let active=location["active"]!=false;
                    let name=if active{field(location,"name")}else{format!("{} (사용 중지)",field(location,"name"))};
                    let values=[name,field(location,"address"),dispatch_mode_label(location).into()];
                    for (j,value) in values.iter().enumerate(){
                        crate::table::paint_management_text_cell(row,cells[j].shrink2(Vec2::new(theme::SPACE_2,0.0)),value,value,
                            if active{typography::ManagementTableCellRole::Text}else{typography::ManagementTableCellRole::Muted},
                            egui::Align2::LEFT_CENTER,(&id,j),false);
                    }
                    crate::table::registry_actions(row,cells[3],|actions|{
                        actions.spacing_mut().item_spacing.x=theme::SPACE_8;
                        let response=crate::button::action_with_min_width(actions,"삭제",ButtonRole::Danger,editable&&!legacy&&!used,theme::SETTINGS_DISPATCH_ACTION_BUTTON_WIDTH);
                        if response.clicked(){delete=Some(i);}else if legacy||used{let _=response.on_disabled_hover_text(&reason);}
                        let response=crate::button::action_with_min_width(actions,if active{"중지"}else{"재개"},ButtonRole::Standard,editable&&!legacy&&(!active||!used),theme::SETTINGS_DISPATCH_ACTION_BUTTON_WIDTH);
                        if response.clicked(){toggle=Some(i);}else if legacy||used{let _=response.on_disabled_hover_text(&reason);}
                        let transfer_reason=if self.source["mode"]!="business"{
                            Some("업무 DB에서만 입출고지를 이관할 수 있습니다.")
                        }else if dirty{
                            Some("설정을 저장한 후 이관하세요.")
                        }else if !editable{
                            Some("현재 설정을 변경할 수 없습니다.")
                        }else if counts.is_none()||revision.is_none(){
                            Some(if self.dispatch_usage_job.pending(){"연결 정보를 확인하고 있습니다."}
                                else{"연결 정보를 확인하지 못했습니다. 설정을 다시 불러오세요."})
                        }else if !counts.is_some_and(|c|c[..5].iter().any(|n|*n>0)){
                            Some("이관할 연결 정보가 없습니다.")
                        }else if !rows.iter().any(|r|r["id"]!=location["id"]&&r["active"]!=false){
                            Some("이관할 다른 활성 입출고지가 없습니다.")
                        }else{None};
                        let response=crate::button::action_with_min_width(actions,"이관",ButtonRole::Standard,transfer_reason.is_none(),theme::SETTINGS_DISPATCH_ACTION_BUTTON_WIDTH);
                        if response.clicked(){
                            if let (Some(revision),Some(counts))=(revision,counts){
                                open=Some(DispatchModal{row:location.clone(),mode_locked:true,transfer:Some(DispatchTransfer{
                                    source:id.clone(),revision,counts,selected:std::array::from_fn(|i|counts[i]>0),choice:String::new()
                                }),pending:None,error:None});
                            }
                        }else if let Some(reason)=transfer_reason{let _=response.on_disabled_hover_text(reason);}
                        if crate::button::action_with_min_width(actions,"수정",ButtonRole::Standard,editable,theme::SETTINGS_DISPATCH_ACTION_BUTTON_WIDTH).clicked(){
                            open=Some(DispatchModal{row:location.clone(),mode_locked:false,transfer:None,pending:None,error:None});
                        }
                    });
                });
            });
        });
        if let Some(i)=delete{let mut next=rows.clone();next.remove(i);self.draft["dispatchLocations"]=json!(next);}
        else if let Some(i)=toggle{let mut next=rows.clone();let active=next[i]["active"]!=false;next[i]["active"]=json!(!active);self.draft["dispatchLocations"]=json!(next);}
        if let Some(modal)=open{self.dispatch_modal=Some(modal);}
    }
    pub fn has_dispatch_modal(&self)->bool{self.dispatch_modal.is_some()}
    pub fn show_dispatch_modal(&mut self,ctx:&Context,area:egui::Rect,gateway:Arc<dyn BandoGateway>){
        let Some(mut modal)=self.dispatch_modal.take()else{return;};
        if let Some(rx)=modal.pending.as_ref(){
            let result=match rx.try_recv(){
                Ok(result)=>Some(result),
                Err(mpsc::TryRecvError::Disconnected)=>Some(Err("작업 연결이 중단되었습니다.".into())),
                Err(mpsc::TryRecvError::Empty)=>None,
            };
            if let Some(result)=result{
                modal.pending=None;
                match result{
                    Ok(state) if modal.transfer.is_some()=>{
                        self.source=state;self.draft=settings(&self.source).clone();
                        self.dispatch_usage_revision=None;self.error=None;self.notice=Some("입출고지 이관이 완료되었습니다.".into());
                        crate::display_format::publish_dispatch_labels(ctx,settings(&self.source));return;
                    }
                    Ok(address)=>{
                        if let Some(value)=address["normalizedAddress"].as_str().filter(|s|!s.trim().is_empty()){
                            modal.row["address"]=json!(value);modal.error=None;
                        }else{modal.error=Some("주소 검색 결과를 확인하지 못했습니다.".into());}
                    }
                    Err(error)=>modal.error=Some(error),
                }
            }
        }
        let rows=canonical("dispatchLocations",self.draft.get("dispatchLocations")).as_array().cloned().unwrap_or_default();
        let title=if modal.transfer.is_some(){"입출고지 이관"}else if field(&modal.row,"id").is_empty(){"입출고지 추가"}else{"입출고지 수정"};
        let busy=modal.pending.is_some();let mut cancel=false;let mut apply=false;let mut request=None;
        let width=crate::popup::modal_bounded_content_width(area.width(),560.0);
        let height=crate::popup::modal_editor_body_max_height(area.height()).min(460.0);
        crate::popup::modal_backdrop(ctx,"dispatch-editor-backdrop",false);
        crate::popup::modal_window(ctx,title,"dispatch-editor",area).fixed_size(egui::vec2(width,height+
            theme::MODAL_HEADER_HEIGHT+crate::popup::modal_workspace_footer_reserve()+theme::MODAL_MASTER_WORKSPACE_GAP))
            .show(ctx,|ui|{
                ui.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::Fixed,width);
                let (close,_,_)=crate::popup::modal_editor_workspace(ui,title,"닫기",!busy,|workspace|{
                    workspace.body_region(|host|{
                        crate::ui_layout::fixed_result_viewport(host,"dispatch-editor-body",height,|body|{
                            body.add_enabled_ui(!busy,|form|{
                                if let Some(transfer)=modal.transfer.as_mut(){
                                    section(form,"선택한 입출고지",|ui|{
                                        ui.label(typography::body(&field(&modal.row,"name")));
                                        ui.label(typography::caption(&field(&modal.row,"address")));
                                    });
                                    section(form,"이관 대상 입출고지",|ui|{
                                        let options=rows.iter().filter(|r|r["active"]!=false&&r["id"].as_str()!=Some(transfer.source.as_str())).collect::<Vec<_>>();
                                        let caption=options.iter().find(|r|r["id"].as_str()==Some(transfer.choice.as_str()))
                                            .map(|r|field(r,"name")).unwrap_or_else(||"입출고지 선택".into());
                                        crate::popup::modal_labeled_row(ui,"입출고지",|line|{
                                            let width=line.available_width();
                                            crate::dropdown::management_dropdown(line,&caption,width,!options.is_empty(),|menu|{
                                                for row in &options{crate::dropdown::management_dropdown_option(menu,&mut transfer.choice,field(row,"id"),&field(row,"name"));}
                                            });
                                        });
                                    });
                                    section(form,"이관 대상 정보",|ui|{
                                        let mut all=transfer.selected.iter().zip(transfer.counts).all(|(s,n)|n==0||*s);
                                        if crate::checkbox::checkbox(ui,&mut all,"전체 선택",true).changed(){
                                            transfer.selected=std::array::from_fn(|i|all&&transfer.counts[i]>0);
                                        }
                                        for (i,label) in ["상품별 출고지 지정","개별 운임","배송 그룹","기본 송하인","판매 경로 기본 출고지"].into_iter().enumerate(){
                                            let text=format!("{label}  {}개",transfer.counts[i]);
                                            crate::checkbox::checkbox(ui,&mut transfer.selected[i],&text,transfer.counts[i]>0);
                                        }
                                    });
                                    if !transfer.choice.is_empty()&&transfer.selected.iter().any(|v|*v){
                                        request=Some(json!({"revision":transfer.revision,"sourceId":transfer.source,"targetId":transfer.choice,
                                            "counts":transfer.counts,"selected":transfer.selected}));
                                    }
                                }else{
                                    section(form,"입출고지 정보",|ui|{
                                        let mut name=field(&modal.row,"name");
                                        let response=crate::popup::modal_labeled_row(ui,"입출고지 명칭",|line|{
                                            let width=line.available_width();
                                            crate::input::flexible_text_field(line,&mut name,width,"내부 사용자의 업무용 식별 명칭 (예: 매장1, 공장2, 창고)")
                                        });
                                        if response.changed(){modal.row["name"]=json!(name);modal.error=None;}
                                        let search_width=theme::SETTINGS_DISPATCH_ADDRESS_SEARCH_WIDTH;
                                        let search=|line:&mut Ui,address:&str|{
                                            crate::button::action_with_min_width(line,"주소 검색",ButtonRole::Standard,
                                                cfg!(windows)&&!address.trim().is_empty(),search_width).clicked()
                                        };
                                        let lookup=if ui.available_width()>=theme::MODAL_FORM_LABEL_WIDTH+2.0*theme::SPACE_8+2.0*search_width{
                                            let mut address=field(&modal.row,"address");
                                            let lookup=crate::popup::modal_labeled_row(ui,"주소",|line|{
                                                let input_width=(line.available_width()-search_width-theme::SPACE_8).max(1.0);
                                                let response=crate::input::flexible_text_field(line,&mut address,input_width,"");
                                                if response.changed(){
                                                    if field(&modal.row,"address")!=address&&modal.row.get("postcode").is_some(){
                                                        modal.row["postcode"]=json!("");
                                                        if let Some(object)=modal.row.as_object_mut(){object.remove("officialAddress");}
                                                    }
                                                    modal.row["address"]=json!(&address);
                                                }
                                                search(line,&address)
                                            });
                                            lookup
                                        }else{
                                            edit_input_width(ui,&mut modal.row,"address","주소",f32::INFINITY);
                                            let address=field(&modal.row,"address");
                                            search(ui,&address)
                                        };
                                        if lookup{
                                            let address=field(&modal.row,"address");
                                            let (tx,rx)=mpsc::channel();let ctx=ctx.clone();modal.pending=Some(rx);modal.error=None;
                                            thread::spawn(move||{let result=crate::address_service::lookup_exact_address(&address,&address,"");let _=tx.send(result);ctx.request_repaint();});
                                        }
                                        let mut mode=field(&modal.row,"mode");
                                        crate::popup::modal_labeled_row(ui,"출고 방식",|line|{
                                            let width=line.available_width();
                                            crate::dropdown::management_dropdown(line,dispatch_mode_label(&modal.row),width,!modal.mode_locked,|choices|{
                                                crate::dropdown::management_dropdown_option(choices,&mut mode,"DIRECT".into(),"직접 출고");
                                                crate::dropdown::management_dropdown_option(choices,&mut mode,"REQUEST".into(),"출고 요청");
                                            });
                                        });
                                        if mode!=field(&modal.row,"mode"){modal.row["mode"]=json!(mode);}
                                    });
                                }
                            });
                            let duplicate=modal.transfer.is_none()&&dispatch_duplicate(&rows,&modal.row);
                            let status=if busy{Some("처리 중…")}else if duplicate{Some("동일한 입출고지 명칭이 등록되어 있습니다.")}else{modal.error.as_deref()};
                            let status_width=body.available_width();
                            let _=crate::ui_layout::fixed_status_slot(body,status_width,theme::MANAGEMENT_COMPACT_ROW_HEIGHT,status,status,
                                theme::message_ink(theme::MessageInkRole::Danger));
                        });
                    });
                    workspace.footer(|left|{
                        if crate::button::action(left,"취소",ButtonRole::Standard,!busy).clicked(){cancel=true;}
                    },|right|{
                        let valid=if modal.transfer.is_some(){request.is_some()}else{
                            !field(&modal.row,"name").trim().is_empty()&&matches!(modal.row["mode"].as_str(),Some("DIRECT"|"REQUEST"))&&
                            !dispatch_duplicate(&rows,&modal.row)
                        };
                        apply=crate::button::action(right,if modal.transfer.is_some(){"이관 적용"}else{"적용"},ButtonRole::Primary,
                            valid&&!busy&&modal.pending.is_none()).clicked();
                    });
                });
                cancel|=close;
            });
        if cancel&&!busy&&modal.pending.is_none(){return;}
        if apply&&!busy&&modal.pending.is_none(){
            if let Some(request)=request{
                let (tx,rx)=mpsc::channel();let ctx=ctx.clone();modal.pending=Some(rx);modal.error=None;
                thread::spawn(move||{let result=gateway.transfer_dispatch(request);let _=tx.send(result);ctx.request_repaint();});
            }else if modal.transfer.is_none(){
                let mut next=rows;
                let mut row=modal.row.clone();
                let mut id=field(&row,"id");
                row["name"]=json!(field(&row,"name").trim());
                if id.is_empty(){id=settings_store::new_account_id();row["id"]=json!(id);}
                if let Some(old)=next.iter_mut().find(|r|r["id"].as_str()==Some(id.as_str())){*old=row;}
                else{next.push(row);}
                let mut draft=self.draft.clone();draft["dispatchLocations"]=json!(next);
                match bando_data_access::validate_business_directory(&draft){
                    Ok(())=>{self.draft=draft;self.error=None;return;}
                    Err(error)=>{modal.error=Some(error);}
                }
            }
        }
        self.dispatch_modal=Some(modal);
    }

    fn show_business_registry(&mut self,ui:&mut Ui,editable:bool,gateway:Arc<dyn BandoGateway>){
        let revision=self.ensure_directory_usage(ui,gateway);
        let rows=self.draft["businessProfiles"].as_array().cloned().unwrap_or_default();
        let saved=settings(&self.source)["businessProfiles"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let ready=self.dispatch_usage["revision"].as_u64()==revision&&self.dispatch_usage["businesses"].is_object();
        let mut open=None;let mut delete=None;let mut toggle=None;
        card(ui,"사업자 관리",|form|{
            form.with_layout(Layout::right_to_left(Align::Center),|actions|{
                if crate::button::action(actions,"＋ 사업자 추가",ButtonRole::Standard,editable).clicked(){
                    open=Some(BusinessModal{row:json!({"active":true}),number_locked:false,pending:None,error:None});
                }
            });
            crate::table::registry_table_min_rows(form,"business-registry",["상호명","사업자등록번호","대표자",""],
                crate::table::RegistryColumns::balanced_text([220.0,190.0,140.0,190.0],3),
                10,rows.len(),|_|false,|ui,cells,i,_|{
                    let row=&rows[i];let id=field(row,"id");
                    let persisted=saved.iter().any(|r|r["id"]==row["id"]);
                    let counts:Option<[usize;6]>=if !persisted{Some([0;6])}else if ready{
                        serde_json::from_value(self.dispatch_usage["businesses"][&id].clone()).ok()
                    }else{None};
                    let default=self.draft["defaultBusinessId"].as_str()==Some(id.as_str());
                    let channel=self.draft["salesChannels"].as_array().into_iter().flatten()
                        .any(|r|r["businessId"].as_str()==Some(id.as_str()));
                    let legacy=!field(row,"legacyAccountKey").is_empty();
                    let used=default||channel||legacy||counts.is_none_or(|c|c.iter().any(|n|*n>0));
                    let current=default||channel||legacy||counts.is_none_or(|c|c[..4].iter().any(|n|*n>0)||c[5]>0);
                    let reason=if let Some(c)=counts{
                        let mut reasons=Vec::new();
                        if default||c[0]>0{reasons.push("기본 사업자로 사용 중".to_owned());}
                        if channel||c[1]>0{reasons.push("판매 경로에서 사용 중".into());}
                        if c[2]>0{reasons.push(format!("거래처 {}개에서 사용 중",c[2]));}
                        if c[3]>0{reasons.push(format!("미확정 주문 {}건에서 사용 중",c[3]));}
                        if c[4]>0{reasons.push("상품군 또는 기존 업무 기록에서 사용 중".into());}
                        if legacy||c[5]>0{reasons.push("기존 추천 계좌에서 사용 중".into());}
                        reasons.join("\n")
                    }else{"사업자 연결 정보 확인 중 또는 조회 실패".to_owned()};
                    let active=row["active"]!=false;
                    let name=if active{field(row,"name")}else{format!("{} (사용 중지)",field(row,"name"))};
                    let values=[name,field(row,"registrationNo"),field(row,"representative")];
                    for (j,value) in values.iter().enumerate(){
                        crate::table::paint_management_text_cell(ui,cells[j].shrink2(Vec2::new(theme::SPACE_2,0.0)),value,value,
                            if active{typography::ManagementTableCellRole::Text}else{typography::ManagementTableCellRole::Muted},
                            egui::Align2::LEFT_CENTER,(&id,j),false);
                    }
                    crate::table::registry_actions(ui,cells[3],|actions|{
                        let response=crate::button::action(actions,"삭제",ButtonRole::Danger,editable&&!used);
                        if response.clicked(){delete=Some(i);}else if used{let _=response.on_disabled_hover_text(&reason);}
                        let response=crate::button::action(actions,if active{"중지"}else{"재개"},ButtonRole::Standard,editable&&(!active||!current));
                        if response.clicked(){toggle=Some(i);}else if active&&current{let _=response.on_disabled_hover_text(&reason);}
                        if crate::button::action(actions,"수정",ButtonRole::Standard,editable).clicked(){
                            open=Some(BusinessModal{row:row.clone(),number_locked:used&&!bando_data_access::business_registration_key(row).is_empty(),pending:None,error:None});
                        }
                    });
                });
        });
        if let Some(i)=delete{let mut next=rows.clone();next.remove(i);self.draft["businessProfiles"]=json!(next);}
        else if let Some(i)=toggle{let mut next=rows.clone();let active=next[i]["active"]!=false;next[i]["active"]=json!(!active);self.draft["businessProfiles"]=json!(next);}
        if let Some(modal)=open{self.business_modal=Some(modal);}
    }
    pub fn has_business_modal(&self)->bool{self.business_modal.is_some()}
    pub fn show_business_modal(&mut self,ctx:&Context,area:egui::Rect){
        let Some(mut modal)=self.business_modal.take()else{return;};
        if let Some(rx)=modal.pending.as_ref(){
            let result=match rx.try_recv(){
                Ok(result)=>Some(result),
                Err(mpsc::TryRecvError::Disconnected)=>Some(Err("주소 조회 연결이 중단되었습니다.".into())),
                Err(mpsc::TryRecvError::Empty)=>None,
            };
            if let Some(result)=result{
                modal.pending=None;
                match result{
                    Ok(address)=>{
                        if let Some(value)=address["normalizedAddress"].as_str().filter(|s|!s.trim().is_empty()){
                            if field(&modal.row,"address")!=value{
                                modal.row["address"]=json!(value);
                                if let Some(fields)=modal.row.as_object_mut(){fields.remove("officialAddress");fields.remove("postcode");}
                            }
                            modal.error=None;
                        }else{modal.error=Some("주소 검색 결과를 확인하지 못했습니다.".into());}
                    }
                    Err(error)=>modal.error=Some(error),
                }
            }
        }
        let rows=self.draft["businessProfiles"].as_array().cloned().unwrap_or_default();
        let accounts=self.draft["accounts"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let legacy_catalogs=self.dispatch_usage["legacyCatalogs"].as_array().into_iter().flatten()
            .filter(|item|!rows.iter().any(|r|r["id"]!=modal.row["id"]&&r["legacyCatalogKey"]==item["id"]))
            .cloned().collect::<Vec<_>>();
        let catalog_locked=settings(&self.source)["businessProfiles"].as_array().into_iter().flatten()
            .any(|r|r["id"]==modal.row["id"]&&r.get("legacyCatalogKey").is_some());
        let title=if field(&modal.row,"id").is_empty(){"사업자 등록"}else{"사업자 수정"};
        let busy=modal.pending.is_some();let mut cancel=false;let mut apply=false;
        let width=crate::popup::modal_bounded_content_width(area.width(),560.0);
        let height=crate::popup::modal_editor_body_max_height(area.height()).min(690.0);
        crate::popup::modal_backdrop(ctx,"business-editor-backdrop",false);
        crate::popup::modal_window(ctx,title,"business-editor",area).fixed_size(egui::vec2(width,height+
            theme::MODAL_HEADER_HEIGHT+crate::popup::modal_workspace_footer_reserve()+theme::MODAL_MASTER_WORKSPACE_GAP))
            .show(ctx,|ui|{
                ui.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::Fixed,width);
                let (close,_,_)=crate::popup::modal_editor_workspace(ui,title,"닫기",!busy,|workspace|{
                    workspace.body_region(|host|{
                        crate::ui_layout::fixed_result_viewport(host,"business-editor-body",height,|body|{
                            body.add_enabled_ui(!busy,|form|{
                                section(form,"사업자 정보",|ui|{
                                    edit_input_width(ui,&mut modal.row,"name","상호명",f32::INFINITY);
                                    let mut alias=field(&modal.row,"alias");
                                    let response=crate::popup::modal_labeled_row(ui,"관리용 별칭",|line|{
                                        let width=line.available_width();
                                        crate::input::flexible_text_field(line,&mut alias,width,"내부 사용자의 업무용 식별 명칭")
                                    });
                                    if response.changed(){modal.row["alias"]=json!(alias);}
                                    ui.add_enabled_ui(!modal.number_locked,|ui|{
                                        edit_input_width(ui,&mut modal.row,"registrationNo","사업자등록번호",f32::INFINITY);
                                    });
                                    edit_input_width(ui,&mut modal.row,"representative","대표자",f32::INFINITY);
                                    let old=field(&modal.row,"businessType");let mut kind=old.clone();
                                    crate::popup::modal_labeled_row(ui,"사업자 유형",|line|{
                                        let width=line.available_width();
                                        crate::dropdown::management_dropdown(line,if old.is_empty(){"미지정"}else{old.as_str()},width,true,|menu|{
                                            for value in ["","개인사업자","법인사업자"]{
                                                crate::dropdown::management_dropdown_option(menu,&mut kind,value.to_owned(),if value.is_empty(){"미지정"}else{value});
                                            }
                                        });
                                    });
                                    if kind!=old{modal.row["businessType"]=json!(kind);}
                                    for (key,label) in [("industry","업태"),("category","종목")]{
                                        edit_input_width(ui,&mut modal.row,key,label,f32::INFINITY);
                                    }
                                });
                                section(form,"주소 및 연락처",|ui|{
                                    edit_input_width(ui,&mut modal.row,"address","사업장 주소",f32::INFINITY);
                                    let address=field(&modal.row,"address");
                                    if crate::button::action(ui,"주소 검색",ButtonRole::Standard,cfg!(windows)&&!address.trim().is_empty()).clicked(){
                                        let (tx,rx)=mpsc::channel();let ctx=ctx.clone();modal.pending=Some(rx);modal.error=None;
                                        thread::spawn(move||{let result=crate::address_service::lookup_exact_address(&address,&address,"");let _=tx.send(result);ctx.request_repaint();});
                                    }
                                    for (key,label) in [("phone","전화번호"),("email","이메일")]{
                                        edit_input_width(ui,&mut modal.row,key,label,f32::INFINITY);
                                    }
                                });
                                section(form,"기본 업무 설정",|ui|{
                                    directory_picker(ui,&mut modal.row,"accountId","기본 입금 계좌",accounts,true);
                                    if !legacy_catalogs.is_empty(){
                                        ui.add_enabled_ui(!catalog_locked,|row|{
                                            directory_picker(row,&mut modal.row,"legacyCatalogKey","기존 상품군",&legacy_catalogs,false);
                                        });
                                        if field(&modal.row,"legacyCatalogKey").is_empty(){
                                            if let Some(fields)=modal.row.as_object_mut(){fields.remove("legacyCatalogKey");}
                                        }
                                    }
                                });
                            });
                            let validation=bando_data_access::business_registration_error(&rows,&modal.row);
                            let status=if busy{Some("처리 중…")}else{validation.or(modal.error.as_deref())};
                            let width=body.available_width();
                            let _=crate::ui_layout::fixed_status_slot(body,width,theme::MANAGEMENT_COMPACT_ROW_HEIGHT,status,status,
                                theme::message_ink(theme::MessageInkRole::Danger));
                        });
                    });
                    workspace.footer(|left|{
                        if crate::button::action(left,"취소",ButtonRole::Standard,!busy).clicked(){cancel=true;}
                    },|right|{
                        let valid=!field(&modal.row,"name").trim().is_empty()&&bando_data_access::business_registration_error(&rows,&modal.row).is_none();
                        apply=crate::button::action(right,"적용",ButtonRole::Primary,valid&&!busy&&modal.pending.is_none()).clicked();
                    });
                });
                cancel|=close;
            });
        if cancel&&!busy&&modal.pending.is_none(){return;}
        if apply&&!busy&&modal.pending.is_none(){
            let mut row=modal.row.clone();
            let mut id=field(&row,"id");
            row["name"]=json!(field(&row,"name").trim());
            if id.is_empty(){id=settings_store::new_account_id();row["id"]=json!(id);}
            let mut next=rows;
            if let Some(old)=next.iter_mut().find(|r|r["id"].as_str()==Some(id.as_str())){*old=row;}else{next.push(row);}
            let mut draft=self.draft.clone();draft["businessProfiles"]=json!(next);
            match bando_data_access::validate_business_directory(&draft){
                Ok(())=>{self.draft=draft;self.error=None;return;}
                Err(error)=>modal.error=Some(error),
            }
        }
        self.business_modal=Some(modal);
    }
    fn show_channel_registry(&mut self,ui:&mut Ui,editable:bool,gateway:Arc<dyn BandoGateway>){
        let revision=self.ensure_directory_usage(ui,gateway);
        let rows=self.draft["salesChannels"].as_array().cloned().unwrap_or_default();
        let saved=settings(&self.source)["salesChannels"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let businesses=self.draft["businessProfiles"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let locations=canonical("dispatchLocations",self.draft.get("dispatchLocations"));
        let ready=self.dispatch_usage["revision"].as_u64()==revision&&self.dispatch_usage["channels"].is_object();
        let mut open=None;let mut delete=None;let mut toggle=None;
        card(ui,"판매 경로 관리",|form|{
            form.with_layout(Layout::right_to_left(Align::Center),|actions|{
                if crate::button::action(actions,"＋ 판매 경로 추가",ButtonRole::Standard,editable).clicked(){
                    open=Some(ChannelModal{row:json!({"active":true}),other_platform:false,business_locked:false,error:None});
                }
            });
            crate::table::registry_table_min_rows(form,"channel-registry",["판매 경로 명칭","플랫폼","연결 사업자","기본 출고지",""],
                crate::table::RegistryColumns::balanced_text([180.0,140.0,160.0,140.0,190.0],4),
                10,rows.len(),|_|false,|ui,cells,i,_|{
                    let row=&rows[i];let id=field(row,"id");let active=row["active"]!=false;
                    let persisted=saved.iter().any(|r|r["id"]==row["id"]);
                    let counts:Option<[usize;2]>=if !persisted{Some([0;2])}else if ready{
                        serde_json::from_value(self.dispatch_usage["channels"][&id].clone()).ok()
                    }else{None};
                    let used=counts.is_none_or(|c|c.iter().any(|n|*n>0));
                    let current=counts.is_none_or(|c|c[0]>0);
                    let reason=if let Some(c)=counts{
                        if c[0]>0{format!("미확정 주문 {}건에서 사용 중",c[0])}
                        else{"기존 업무 기록에서 사용 중".to_owned()}
                    }else{"판매 경로 연결 정보 확인 중 또는 조회 실패".to_owned()};
                    let business=businesses.iter().find(|r|r["id"]==row["businessId"]).map(|r|field(r,"name")).unwrap_or_else(||"미지정".into());
                    let origin=locations.as_array().into_iter().flatten().find(|r|r["id"]==row["defaultDispatchLocationId"])
                        .map(|r|field(r,"name")).unwrap_or_else(||"미지정".into());
                    let name=if active{field(row,"name")}else{format!("{} (사용 중지)",field(row,"name"))};
                    let values=[name,field(row,"platform"),business,origin];
                    for (j,value) in values.iter().enumerate(){
                        crate::table::paint_management_text_cell(ui,cells[j].shrink2(Vec2::new(theme::SPACE_2,0.0)),value,value,
                            if active{typography::ManagementTableCellRole::Text}else{typography::ManagementTableCellRole::Muted},
                            egui::Align2::LEFT_CENTER,(&id,j),false);
                    }
                    crate::table::registry_actions(ui,cells[4],|actions|{
                        let response=crate::button::action(actions,"삭제",ButtonRole::Danger,editable&&!used);
                        if response.clicked(){delete=Some(i);}else if used{let _=response.on_disabled_hover_text(&reason);}
                        let can_resume=businesses.iter().any(|r|r["id"]==row["businessId"]&&r["active"]!=false);
                        let response=crate::button::action(actions,if active{"중지"}else{"재개"},ButtonRole::Standard,editable&&(if active{!current}else{can_resume}));
                        if response.clicked(){toggle=Some(i);}else if active&&current{let _=response.on_disabled_hover_text(&reason);}
                        if crate::button::action(actions,"수정",ButtonRole::Standard,editable).clicked(){
                            let platform=bando_data_access::sales_channel_platform_key(row);
                            open=Some(ChannelModal{row:row.clone(),other_platform:!matches!(platform.as_str(),""|"b2b"|"offline"|"kakao"|"cafe24"|"smartstore"|"coupang"),business_locked:current,error:None});
                        }
                    });
                });
        });
        if let Some(i)=delete{let mut next=rows.clone();next.remove(i);self.draft["salesChannels"]=json!(next);}
        else if let Some(i)=toggle{let mut next=rows.clone();let active=next[i]["active"]!=false;next[i]["active"]=json!(!active);self.draft["salesChannels"]=json!(next);}
        if let Some(modal)=open{self.channel_modal=Some(modal);}
    }
    pub fn has_channel_modal(&self)->bool{self.channel_modal.is_some()}
    pub fn show_channel_modal(&mut self,ctx:&Context,area:egui::Rect){
        let Some(mut modal)=self.channel_modal.take()else{return;};
        let rows=self.draft["salesChannels"].as_array().cloned().unwrap_or_default();
        let businesses=self.draft["businessProfiles"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let accounts=self.draft["accounts"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let locations=canonical("dispatchLocations",self.draft.get("dispatchLocations")).as_array().cloned().unwrap_or_default();
        let title=if field(&modal.row,"id").is_empty(){"판매 경로 등록"}else{"판매 경로 수정"};
        let mut cancel=false;let mut apply=false;
        let width=crate::popup::modal_bounded_content_width(area.width(),560.0);
        let height=crate::popup::modal_editor_body_max_height(area.height()).min(570.0);
        crate::popup::modal_backdrop(ctx,"channel-editor-backdrop",false);
        crate::popup::modal_window(ctx,title,"channel-editor",area).fixed_size(egui::vec2(width,height+
            theme::MODAL_HEADER_HEIGHT+crate::popup::modal_workspace_footer_reserve()+theme::MODAL_MASTER_WORKSPACE_GAP))
            .show(ctx,|ui|{
                ui.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::Fixed,width);
                let (close,_,_)=crate::popup::modal_editor_workspace(ui,title,"닫기",true,|workspace|{
                    workspace.body_region(|host|{
                        crate::ui_layout::fixed_result_viewport(host,"channel-editor-body",height,|body|{
                            let before=modal.row.clone();
                            section(body,"판매 경로 정보",|ui|{
                                let mut name=field(&modal.row,"name");
                                let response=crate::popup::modal_labeled_row(ui,"판매 경로 명칭",|line|{
                                    let width=line.available_width();
                                    crate::input::flexible_text_field(line,&mut name,width,"내부 사용자의 업무용 식별 명칭")
                                });
                                if response.changed(){modal.row["name"]=json!(name);}
                                let choices=[("b2b","B2B 접수"),("offline","오프라인"),("kakao","카카오톡"),("cafe24","카페24"),("smartstore","네이버 스마트스토어"),("coupang","쿠팡"),("other","기타")];
                                let current=bando_data_access::sales_channel_platform_key(&modal.row);
                                let mut selected=if modal.other_platform{"other".to_owned()}else{current};
                                let previous=selected.clone();
                                let caption=choices.iter().find(|(key,_)|*key==selected.as_str()).map(|(_,label)|*label).unwrap_or("선택");
                                crate::popup::modal_labeled_row(ui,"플랫폼",|line|{
                                    let width=line.available_width();
                                    crate::dropdown::management_dropdown(line,caption,width,true,|menu|{
                                        for (key,label) in choices{crate::dropdown::management_dropdown_option(menu,&mut selected,key.into(),label);}
                                    });
                                });
                                if selected!=previous{
                                    modal.other_platform=selected=="other";
                                    modal.row["platform"]=json!(if modal.other_platform{String::new()}else{choices.iter().find(|(key,_)|*key==selected.as_str()).map(|(_,label)|(*label).to_owned()).unwrap_or_default()});
                                }
                                if modal.other_platform{
                                    let mut custom=field(&modal.row,"platform");
                                    let response=crate::popup::modal_labeled_row(ui,"기타 플랫폼",|line|{
                                        let width=line.available_width();
                                        crate::input::flexible_text_field(line,&mut custom,width,"")
                                    });
                                    if response.changed(){modal.row["platform"]=json!(custom);}
                                }
                            });
                            section(body,"기본 업무 설정",|ui|{
                                ui.add_enabled_ui(!modal.business_locked,|ui|{directory_picker(ui,&mut modal.row,"businessId","연결 사업자",businesses,false);});
                                let mut account=field(&modal.row,"accountId");
                                let caption=accounts.iter().find(|r|r["id"].as_str()==Some(account.as_str())).map(account_display)
                                    .unwrap_or_else(||"사업자 기본 계좌 사용".into());
                                crate::popup::modal_labeled_row_with_width(ui,"입금 계좌",theme::MODAL_FORM_WIDE_LABEL_WIDTH,|line|{
                                    let width=line.available_width();
                                    crate::dropdown::management_dropdown(line,&caption,width,true,|menu|{
                                        crate::dropdown::management_dropdown_option(menu,&mut account,String::new(),"사업자 기본 계좌 사용");
                                        for row in accounts.iter().filter(|r|account_complete(r)){
                                            crate::dropdown::management_dropdown_option(menu,&mut account,field(row,"id"),&account_display(row));
                                        }
                                    });
                                });
                                if field(&modal.row,"accountId")!=account{modal.row["accountId"]=json!(account);}
                                directory_picker(ui,&mut modal.row,"defaultDispatchLocationId","기본 출고지",&locations,false);
                            });
                            if before!=modal.row{modal.error=None;}
                            let validation=bando_data_access::sales_channel_error(&self.draft,&rows,&modal.row);
                            let status=validation.or(modal.error.as_deref());
                            let width=body.available_width();
                            let _=crate::ui_layout::fixed_status_slot(body,width,theme::MANAGEMENT_COMPACT_ROW_HEIGHT,status,status,theme::message_ink(theme::MessageInkRole::Danger));
                        });
                    });
                    workspace.footer(|left|{
                        if crate::button::action(left,"취소",ButtonRole::Standard,true).clicked(){cancel=true;}
                    },|right|{
                        let valid=bando_data_access::sales_channel_error(&self.draft,&rows,&modal.row).is_none();
                        apply=crate::button::action(right,"적용",ButtonRole::Primary,valid).clicked();
                    });
                });
                cancel|=close;
            });
        if cancel{return;}
        if apply{
            let mut row=modal.row.clone();let mut id=field(&row,"id");
            row["name"]=json!(field(&row,"name").trim());
            if id.is_empty(){id=settings_store::new_account_id();row["id"]=json!(id);}
            let mut next=rows;
            if let Some(old)=next.iter_mut().find(|r|r["id"].as_str()==Some(id.as_str())){*old=row;}else{next.push(row);}
            let mut draft=self.draft.clone();draft["salesChannels"]=json!(next);
            match bando_data_access::validate_business_directory(&draft){
                Ok(())=>{self.draft=draft;self.error=None;return;}
                Err(error)=>modal.error=Some(error),
            }
        }
        self.channel_modal=Some(modal);
    }
    fn show_work_settings(
        &mut self,ui:&mut Ui,editable:bool,gateway:Arc<dyn BandoGateway>
    ){
        crate::card::measured_management_section_card(ui,|card|{
            let width=card.available_width();
            card.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::FillAvailable,width);
            card.add_enabled_ui(editable,|form|{
                section(form,"작업 환경",|content|{
                    crate::popup::modal_form_row_spacing(content);
                    self.scale_selector(content,Arc::clone(&gateway));
                    self.effect_selector(content);
                    edit_input_width(content,&mut self.draft,"operatorName","작업자 이름",theme::SETTINGS_OPERATOR_FIELD_WIDTH);
                    let businesses=self.draft["businessProfiles"].as_array().cloned().unwrap_or_default();
                    directory_picker(content,&mut self.draft,"defaultBusinessId","기본 사업자",&businesses,false);
                });
            });
        });
    }

    fn show_sender_registry(&mut self,ui:&mut Ui,editable:bool){
        let rows=self.draft["senderProfiles"].as_array().cloned().unwrap_or_default();
        let mut open=None;let mut delete=None;let mut toggle=None;
        card(ui,"송하인 정보",|form|{
            form.with_layout(Layout::right_to_left(Align::Center),|actions|{
                if crate::button::action(actions,"＋ 송하인 추가",ButtonRole::Standard,editable).clicked(){
                    open=Some(SenderModal::edit(json!({"active":true})));
                }
            });
            crate::table::registry_table_min_rows(form,"sender-registry",
                ["송하인","주소","연락처","상태",""],
                crate::table::RegistryColumns::balanced_text([160.0,270.0,145.0,78.0,250.0],3),
                10,rows.len(),|_|false,|row,cells,i,_|{
                    let sender=&rows[i];let id=field(sender,"id");
                    let counts=bando_data_access::sender_reference_counts(&self.draft,&id);
                    let legacy=sender["legacyDefault"]==true;
                    let used=counts.iter().any(|n|*n>0)||legacy;
                    let reasons=["사업자","판매 경로","출고지"].into_iter().zip(counts)
                        .filter_map(|(label,n)|(n>0).then_some(label)).chain(legacy.then_some("기존 기본 송하인")).collect::<Vec<_>>();
                    let reason=format!("{}에서 사용하는 송하인입니다. 연결을 변경한 후 삭제 또는 사용 중지하세요.",reasons.join(", "));
                    let active=sender["active"]!=false;
                    let contact=[field(sender,"phone"),field(sender,"mobile")].into_iter().filter(|s|!s.is_empty()).collect::<Vec<_>>().join(" / ");
                    let values=[sender_caption(sender),sender_address(sender),contact,if active{"사용 중".into()}else{"사용 중지".into()}];
                    for (j,value) in values.iter().enumerate(){
                        crate::table::paint_management_text_cell(row,cells[j].shrink2(Vec2::new(theme::SPACE_2,0.0)),value,value,
                            typography::ManagementTableCellRole::Text,egui::Align2::LEFT_CENTER,(&id,j),false);
                    }
                    crate::table::registry_actions(row,cells[4],|actions|{
                        let response=crate::button::action(actions,"삭제",ButtonRole::Danger,editable&&!used);
                        if response.clicked(){delete=Some(i);}
                        else if used{let _=response.on_disabled_hover_text(&reason);}
                        let response=crate::button::action(actions,if active{"중지"}else{"재개"},ButtonRole::Standard,editable&&(!active||!used));
                        if response.clicked(){toggle=Some(i);}
                        else if active&&used{let _=response.on_disabled_hover_text(&reason);}
                        let response=crate::button::action(actions,"이관",ButtonRole::Standard,editable&&counts.iter().any(|n|*n>0));
                        if response.clicked(){open=Some(SenderModal::transfer(id.clone(),counts));}
                        else if counts.iter().all(|n|*n==0){let _=response.on_disabled_hover_text("이관할 사업자·판매 경로·출고지 연결이 없습니다.");}
                        if crate::button::action(actions,"수정",ButtonRole::Standard,editable).clicked(){
                            open=Some(SenderModal::edit(sender.clone()));
                        }
                    });
                });
        });
        if let Some(i)=delete{
            if let Some(rows)=self.draft["senderProfiles"].as_array_mut(){rows.remove(i);}
        }else if let Some(i)=toggle{
            let active=rows[i]["active"]!=false;
            self.draft["senderProfiles"][i]["active"]=json!(!active);
        }
        if let Some(modal)=open{self.sender_modal=Some(modal);}
    }
    fn show_legacy_sender_review(&mut self,ui:&mut Ui,editable:bool){
        if bando_data_access::legacy_sender(&self.draft).is_some(){return;}
        let legacy=legacy_sender_row(&self.draft);
        let present=!field(&legacy,"name").trim().is_empty()&&["address","postcode","phone","mobile"].iter()
            .any(|key|!field(&legacy,key).trim().is_empty());
        if !present{return;}
        let rows=self.draft["senderProfiles"].as_array().cloned().unwrap_or_default();
        let exact:Vec<&Value>=rows.iter().filter(|r|r["active"]!=false&&sender_identity(r)==sender_identity(&legacy)).collect();
        let mut choice=None;
        card(ui,"기존 기본 송하인 정리",|form|{
            form.label(typography::body("기존 기본 송하인을 등록 목록에 연결합니다. 정리 후 저장하면 이 영역은 표시되지 않습니다."));
            form.label(typography::body(&format!("{}  {}",sender_caption(&legacy),sender_address(&legacy))));
            if exact.is_empty(){
                if crate::button::action(form,"기존 송하인 가져오기",ButtonRole::Standard,editable).clicked(){
                    let mut row=legacy.clone();row["id"]=json!(settings_store::new_account_id());row["legacyDefault"]=json!(true);
                    choice=Some(row);
                }
            }else{
                for row in exact{
                    if crate::button::action(form,&format!("등록된 송하인 연결: {}",sender_caption(row)),ButtonRole::Standard,editable).clicked(){
                        let mut row=row.clone();row["legacyDefault"]=json!(true);choice=Some(row);
                    }
                }
            }
        });
        if let Some(row)=choice{
            let mut next=self.draft.clone();
            let mut rows=rows;
            if let Some(old)=rows.iter_mut().find(|r|r["id"]==row["id"]){*old=row;}else{rows.push(row);}
            next["senderProfiles"]=json!(rows);
            match bando_data_access::project_legacy_sender(&mut next).and_then(|_|bando_data_access::validate_business_directory(&next)){
                Ok(())=>{self.draft=next;self.notice=Some("기존 송하인 연결을 확인하고 저장하세요.".into());self.error=None;}
                Err(error)=>self.error=Some(error),
            }
        }
        // Keep the old input/lookup available only until the user explicitly
        // reviews the import. Nothing is migrated during load.
        if bando_data_access::legacy_sender(&self.draft).is_none(){self.show_sender_settings(ui,editable);}
    }
    pub fn has_sender_modal(&self)->bool{self.sender_modal.is_some()}
    pub fn show_sender_modal(&mut self,ctx:&Context,area:egui::Rect){
        let Some(mut modal)=self.sender_modal.take()else{return;};
        if let Some(rx)=modal.pending.as_ref(){
            let answer=match rx.try_recv(){
                Ok(result)=>Some(result),
                Err(mpsc::TryRecvError::Disconnected)=>Some(Err("주소 조회 연결이 중단되었습니다.".into())),
                Err(mpsc::TryRecvError::Empty)=>None,
            };
            if let Some(answer)=answer{
                modal.pending=None;
                match answer{
                    Ok(result)=>{
                        modal.row["postcode"]=result["postcode"].clone();
                        modal.row["officialAddress"]=result["officialAddress"].clone();
                        modal.notice="공식 우편번호를 확인했습니다.".into();
                    }
                    Err(error)=>modal.notice=error,
                }
            }
        }
        let rows=self.draft["senderProfiles"].as_array().cloned().unwrap_or_default();
        let busy=modal.pending.is_some();
        let title=match &modal.kind{
            SenderModalKind::Edit=>if field(&modal.row,"id").is_empty(){"송하인 추가"}else{"송하인 수정"},
            SenderModalKind::Transfer{..}=>"송하인 이관",
        };
        let locations=matches!(&modal.kind,SenderModalKind::Edit).then(||
            canonical("dispatchLocations",self.draft.get("dispatchLocations")));
        if let Some(locations)=locations.as_ref(){
            let id=field(&modal.row,"id");
            modal.location_selection.get_or_insert_with(||locations.as_array().into_iter().flatten()
                .filter(|location|!id.is_empty()&&location["senderId"].as_str()==Some(id.as_str()))
                .map(|location|field(location,"id")).collect());
        }
        let mut cancel=false;let mut apply=false;let mut target=None;
        let width=crate::popup::modal_bounded_content_width(area.width(),560.0);
        let height=crate::popup::modal_editor_body_max_height(area.height()).min(690.0);
        crate::popup::modal_backdrop(ctx,"sender-editor-backdrop",false);
        crate::popup::modal_window(ctx,title,"sender-editor",area).fixed_size(egui::vec2(width,height+
            theme::MODAL_HEADER_HEIGHT+crate::popup::modal_workspace_footer_reserve()+theme::MODAL_MASTER_WORKSPACE_GAP))
            .show(ctx,|ui|{
                ui.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::Fixed,width);
                let (close,_,_)=crate::popup::modal_editor_workspace(ui,title,"닫기",!busy,|workspace|{
                    workspace.body_region(|host|{
                        crate::scrollbar::scroll_area(crate::scrollbar::ScrollAxes::Vertical)
                            .id_salt("sender-editor-body").max_height(height).min_scrolled_height(height)
                            .auto_shrink([false,false]).show(host,|body|{
                                body.add_enabled_ui(!busy,|form|{
                                    let mut editing=true;
                                    let mut source_id=String::new();
                                    if let SenderModalKind::Transfer{source,new_mode,choice,..}=&mut modal.kind{
                                        source_id=source.clone();
                                        section(form,"선택한 송하인",|ui|{
                                            let row=rows.iter().find(|r|r["id"].as_str()==Some(source.as_str())).unwrap_or(&Value::Null);
                                            ui.label(typography::body(&sender_caption(row)));
                                            ui.label(typography::body(&sender_address(row)));
                                        });
                                        section(form,"이관 대상 송하인",|ui|{
                                            if let Some(tab)=crate::button::management_tabs(ui,&[
                                                ("등록된 송하인 선택",!*new_mode,true),("신규 송하인 등록",*new_mode,true)]){
                                                if *new_mode!=(tab==1){*new_mode=tab==1;choice.clear();modal.row=json!({});modal.query.clear();modal.notice.clear();}
                                            }
                                            let options:Vec<&Value>=rows.iter().filter(|r|r["id"].as_str()!=Some(source.as_str())&&r["active"]!=false&&sender_complete(r)).collect();
                                            let caption=options.iter().find(|r|r["id"].as_str()==Some(choice.as_str()))
                                                .map(|r|sender_caption(r)).unwrap_or_else(||"송하인 선택".into());
                                            crate::popup::modal_labeled_row_with_width(ui,"등록된 송하인",theme::MODAL_FORM_WIDE_LABEL_WIDTH,|line|{
                                                let width=line.available_width();
                                                crate::dropdown::management_dropdown(line,&caption,width,!*new_mode,|menu|{
                                                    for row in options{
                                                        crate::dropdown::management_dropdown_option(menu,choice,field(row,"id"),
                                                            &format!("{} · {}",sender_caption(row),sender_address(row)));
                                                    }
                                                });
                                            });
                                            if !*new_mode{
                                                modal.row=rows.iter().find(|r|r["id"].as_str()==Some(choice.as_str())).cloned().unwrap_or_else(||json!({}));
                                            }
                                            editing=*new_mode;
                                        });
                                    }
                                    let old=modal.row.clone();
                                    form.add_enabled_ui(editing,|form|{
                                        section(form,"기본 정보",|ui|{
                                            for (key,label) in [("name","송하인 이름"),("alias","관리용 별칭")]{
                                                edit_input_width(ui,&mut modal.row,key,label,f32::INFINITY);
                                            }
                                        });
                                        section(form,"주소 정보",|ui|{
                                            for (key,label) in [("postcode","우편번호"),("address","주소"),("detailAddress","상세주소")]{
                                                edit_input_width(ui,&mut modal.row,key,label,f32::INFINITY);
                                            }
                                            crate::popup::modal_labeled_row(ui,"주소 검색",|line|{
                                                let width=line.available_width();
                                                crate::input::flexible_text_field(line,&mut modal.query,width,"동·호·층 제외");
                                            });
                                            if crate::button::action(ui,"공식 우편번호 조회",ButtonRole::Standard,
                                                cfg!(windows)&&!modal.query.trim().is_empty()&&!field(&modal.row,"address").trim().is_empty()).clicked(){
                                                let (tx,rx)=mpsc::channel();
                                                let keyword=modal.query.clone();let address=field(&modal.row,"address");let postcode=field(&modal.row,"postcode");
                                                let ctx=ctx.clone();
                                                modal.pending=Some(rx);modal.notice="주소 조회 중…".into();
                                                thread::spawn(move||{let result=crate::address_service::lookup_exact_address(&keyword,&address,&postcode);let _=tx.send(result);ctx.request_repaint();});
                                            }
                                        });
                                        section(form,"연락처 정보",|ui|{
                                            for (key,label) in [("phone","전화번호"),("mobile","휴대폰 번호")]{
                                                edit_input_width(ui,&mut modal.row,key,label,f32::INFINITY);
                                            }
                                        });
                                    });
                                    if old!=modal.row&&editing&&modal.pending.is_none(){modal.notice.clear();}
                                    let identity=sender_identity(&modal.row);
                                    let id=field(&modal.row,"id");
                                    let duplicates:Vec<&Value>=rows.iter().filter(|r|r["id"].as_str()!=Some(id.as_str())&&sender_identity(r)==identity).collect();
                                    let complete=sender_complete(&modal.row);
                                    let mut status=if !complete{"송하인 이름, 주소 및 연락처를 입력하세요.".to_owned()}else{modal.notice.clone()};
                                    match &mut modal.kind{
                                        SenderModalKind::Edit=>{
                                            if complete&&!duplicates.is_empty(){status="동일한 송하인이 이미 등록되어 있습니다. 기존 송하인을 사용하세요.".into();}
                                            if let (Some(locations),Some(selected))=(locations.as_ref(),modal.location_selection.as_mut()){
                                                section(form,"기본 송하인으로 사용할 출고지",|ui|{
                                                    let _=crate::ui_layout::fixed_result_viewport(ui,"sender-location-selection",
                                                        theme::MANAGEMENT_COMPACT_ROW_HEIGHT*5.0,|list|{
                                                            for location in locations.as_array().into_iter().flatten(){
                                                                let location_id=field(location,"id");
                                                                let owner=field(location,"senderId");
                                                                let other=!owner.is_empty()&&owner!=id;
                                                                let active=location["active"]!=false&&modal.row["active"]!=false;
                                                                let mut checked=selected.contains(&location_id);
                                                                list.push_id(&location_id,|line|{
                                                                    let width=line.available_width();
                                                                    let height=theme::MANAGEMENT_COMPACT_ROW_HEIGHT;
                                                                    let status=other.then(||{
                                                                        let label=rows.iter().find(|sender|sender["id"].as_str()==Some(owner.as_str()))
                                                                            .map(sender_caption).unwrap_or_else(||owner.clone());
                                                                        format!("{label}에서 사용 중")
                                                                    });
                                                                    let _=crate::ui_layout::fixed_row(line,Vec2::new(width,height),
                                                                        Layout::left_to_right(Align::Center),|row|{
                                                                            let (left,response)=crate::ui_layout::fixed_row(row,
                                                                                Vec2::new((width-theme::SPACE_8).max(0.0)*0.5,height),
                                                                                Layout::left_to_right(Align::Center),|cell|{
                                                                                    crate::checkbox::checkbox(cell,&mut checked,&field(location,"name"),active&&!other)
                                                                                });
                                                                            if let Some(status)=status.as_deref(){
                                                                                let rect=egui::Rect::from_min_max(
                                                                                    egui::pos2(left.right()+theme::SPACE_8,left.top()),
                                                                                    egui::pos2((left.left()+width).max(left.right()+theme::SPACE_8),left.bottom()));
                                                                                crate::table::paint_management_text_cell(row,rect,status,status,
                                                                                    typography::ManagementTableCellRole::Muted,egui::Align2::RIGHT_CENTER,
                                                                                    (&location_id,"sender-owner"),false);
                                                                                let _=response.on_disabled_hover_text(status);
                                                                            }else if !active{
                                                                                let _=response.on_disabled_hover_text("사용 중지 상태입니다.");
                                                                            }else if response.changed(){
                                                                                if checked{selected.insert(location_id.clone());}
                                                                                else{selected.remove(&location_id);}
                                                                            }
                                                                        });
                                                                });
                                                            }
                                                        });
                                                });
                                            }
                                            apply=complete&&duplicates.is_empty();
                                        }
                                        SenderModalKind::Transfer{counts,selected,new_mode,choice,..}=>{
                                            if *new_mode&&complete{
                                                if duplicates.iter().any(|r|r["id"].as_str()==Some(source_id.as_str())){
                                                    status="선택한 송하인과 동일합니다.".into();
                                                }else if duplicates.len()==1&&duplicates[0]["active"]!=false{
                                                    target=Some(duplicates[0].clone());
                                                    status="이미 등록된 송하인을 재사용합니다.".into();
                                                }else if duplicates.is_empty(){target=Some(modal.row.clone());}
                                                else{status="동일한 송하인이 여러 개이거나 사용 중지 상태입니다. 등록된 송하인을 직접 선택하세요.".into();}
                                            }else if !*new_mode{
                                                target=rows.iter().find(|r|r["id"].as_str()==Some(choice.as_str())&&choice.as_str()!=source_id.as_str()&&r["active"]!=false&&sender_complete(r)).cloned();
                                            }
                                            section(form,"이관 대상 정보",|ui|{
                                                let mut all=counts.iter().zip(*selected).all(|(n,s)|*n==0||s);
                                                if crate::checkbox::checkbox(ui,&mut all,"전체 선택",true).changed(){*selected=counts.map(|n|all&&n>0);}
                                                for (i,label) in ["사업자","판매 경로","출고지"].into_iter().enumerate(){
                                                    crate::checkbox::checkbox(ui,&mut selected[i],&format!("{label}  {}개",counts[i]),counts[i]>0);
                                                }
                                                let total:usize=counts.iter().zip(*selected).filter(|(_,s)|*s).map(|(n,_)|*n).sum();
                                                ui.label(typography::body(&format!("총 이관 대상  {total}개")));
                                            });
                                            apply=target.is_some()&&selected.iter().any(|s|*s);
                                        }
                                    }
                                    crate::scrollbar::scroll_area(crate::scrollbar::ScrollAxes::Vertical)
                                        .id_salt("sender-editor-notice").max_height(54.0).min_scrolled_height(54.0)
                                        .auto_shrink([false,false]).show(form,|ui|{ui.label(typography::body(&status));});
                                });
                            });
                    });
                    workspace.footer(|left|{
                        if crate::button::action(left,"취소",ButtonRole::Standard,!busy).clicked(){cancel=true;}
                    },|right|{
                        let enabled=apply&&!busy&&modal.pending.is_none();
                        apply=crate::button::action(right,if title=="송하인 이관"{"이관 적용"}else{"적용"},ButtonRole::Primary,enabled).clicked();
                    });
                });
                cancel|=close;
            });
        if cancel&&!busy&&modal.pending.is_none(){return;}
        if apply&&!busy&&modal.pending.is_none(){
            let mut next=self.draft.clone();
            let mut registry=rows;
            match modal.kind{
                SenderModalKind::Edit=>{
                    let mut row=modal.row.clone();
                    let mut id=field(&row,"id");
                    if id.is_empty(){id=settings_store::new_account_id();row["id"]=json!(id.clone());row["active"]=json!(true);}
                    if let Some(selected)=modal.location_selection.as_ref(){
                        let mut locations=canonical("dispatchLocations",next.get("dispatchLocations"));
                        let before=locations.clone();
                        for location in locations.as_array_mut().into_iter().flatten(){
                            let location_id=field(location,"id");
                            let owner=field(location,"senderId");
                            if location["active"]==false||row["active"]==false{continue;}
                            if selected.contains(&location_id){
                                if !owner.is_empty()&&owner!=id{
                                    self.error=Some("다른 송하인이 연결된 출고지는 이관 기능을 사용하세요.".into());
                                    return;
                                }
                                if owner.is_empty(){location["senderId"]=json!(id.clone());}
                            }else if owner==id{
                                location["senderId"]=json!("");
                            }
                        }
                        if locations!=before{next["dispatchLocations"]=locations;}
                    }
                    if let Some(old)=registry.iter_mut().find(|r|r["id"].as_str()==Some(id.as_str())){*old=row;}
                    else{registry.push(row);}
                }
                SenderModalKind::Transfer{source,selected,..}=>{
                    let Some(mut row)=target else{return;};
                    let mut id=field(&row,"id");
                    if id.is_empty(){id=settings_store::new_account_id();row["id"]=json!(id.clone());row["active"]=json!(true);registry.push(row);}
                    for (i,key) in ["businessProfiles","salesChannels","dispatchLocations"].into_iter().enumerate(){
                        if selected[i]{
                            for item in next[key].as_array_mut().into_iter().flatten(){
                                if item["senderId"].as_str()==Some(source.as_str()){item["senderId"]=json!(id);}
                            }
                        }
                    }
                }
            }
            next["senderProfiles"]=json!(registry);
            match bando_data_access::project_legacy_sender(&mut next).and_then(|_|bando_data_access::validate_business_directory(&next)){
                Ok(())=>{self.draft=next;self.error=None;self.notice=Some("송하인 변경 내용을 확인하고 저장하세요.".into());}
                Err(error)=>self.error=Some(error),
            }
            return;
        }
        self.sender_modal=Some(modal);
    }
    fn show_sender_settings(&mut self,ui:&mut Ui,editable:bool){
        crate::card::measured_management_section_card(ui,|card|{
            let width=card.available_width();
            card.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::FillAvailable,width);
            card.add_enabled_ui(editable,|form|{
                section(form,"기존 기본 송하인",|content|{
                    crate::popup::modal_form_row_spacing(content);
                    for (key,label,width) in [
                        ("senderName","상호명",theme::SETTINGS_SENDER_NAME_WIDTH),
                        ("senderPostcode","우편번호",theme::SETTINGS_SENDER_POSTCODE_WIDTH),
                        ("senderAddress","주소",f32::INFINITY),
                        ("senderPhone","전화번호",theme::RECIPIENT_MOBILE_INPUT_WIDTH),
                        ("senderMobile","휴대폰 번호",theme::RECIPIENT_MOBILE_INPUT_WIDTH),
                    ]{
                        edit_input_width(content,&mut self.draft,key,label,width);
                    }
                    self.show_sender_address_lookup(content,editable);
                });
            });
        });
    }
    fn begin_address_job(&mut self,ctx:&Context,work:impl FnOnce()->Result<AddressReply,String>+Send+'static){
        self.error=None;self.notice=None;
        crate::floating_notice::dispatch_pointer(ctx,"settings.action");
        self.address_job.submit(ctx.clone(),work);
    }
    fn show_sender_address_lookup(&mut self,ui:&mut Ui,editable:bool){
        let enabled=editable&&cfg!(windows)&&!self.address_job.pending();
        crate::popup::modal_labeled_row(ui,"기본 주소 검색",|line|{
            let width=line.available_width();
            crate::input::flexible_text_field(line,&mut self.address_query,width,"동·호·층 제외");
        });
        if crate::button::action(ui,"공식 우편번호 조회",ButtonRole::Standard,
            enabled&&!self.address_query.trim().is_empty()&&!field(&self.draft,"senderAddress").trim().is_empty()).clicked(){
            let keyword=std::mem::take(&mut self.address_query);
            let address=field(&self.draft,"senderAddress");
            let postcode=field(&self.draft,"senderPostcode");
            self.begin_address_job(ui.ctx(),move||{
                let result=crate::address_service::lookup_exact_address(&keyword,&address,&postcode)?;
                Ok(AddressReply{address,postcode,result})
            });
        }
    }
    fn scale_selector(&mut self,ui:&mut Ui,gateway:Arc<dyn BandoGateway>){
        let mut scale=self.draft.get("uiScale").and_then(Value::as_u64)
            .unwrap_or(100);
        crate::popup::modal_labeled_row(ui,"전체 UI 크기",|line|{
        crate::dropdown::management_dropdown(
            line,&format!("{scale}%"),
            theme::MANAGEMENT_FILTER_DROPDOWN_WIDTH.min(line.available_width()),
            !self.read_only()&&!self.busy(),|choices|{
                for candidate in [90u64,100,110,125]{
                    crate::dropdown::management_dropdown_option(
                        choices,&mut scale,candidate,&format!("{candidate}%")
                    );
                }
            }
        );
        });
        if self.draft.get("uiScale").and_then(Value::as_u64)!=Some(scale){
            self.draft["uiScale"]=json!(scale);
            // React persists only uiScale immediately. Unrelated edits
            // remain dirty, and the per-field CAS is preserved.
            self.save_keys(gateway,ui.ctx().clone(),SaveKind::Scale);
        }
    }
    fn effect_selector(&mut self,ui:&mut Ui){
        use crate::ui_effects::{self,EffectLevel};
        let before=ui_effects::level(ui.ctx());
        let mut next=before;
        crate::popup::modal_labeled_row(ui,"UI 이펙트 수준",|line|{
            crate::dropdown::management_dropdown(line,before.label(),
                theme::MANAGEMENT_FILTER_DROPDOWN_WIDTH.min(line.available_width()),
                !self.read_only()&&!self.busy(),|choices|{
                    for candidate in EffectLevel::ALL{
                        crate::dropdown::management_dropdown_option(choices,&mut next,candidate,candidate.label());
                    }
                });
        });
        if before!=next{
            crate::floating_notice::dispatch_pointer(ui.ctx(),"settings.action");
            match crate::window_state::save_effect_level(next){
                Ok(())=>{
                    ui_effects::set_level(ui.ctx(),next);
                    crate::floating_notice::publish(ui.ctx(),"settings.action",
                        crate::floating_notice::Tone::Success,"UI 이펙트 수준을 저장했습니다.");
                }
                Err(error)=>crate::floating_notice::publish(ui.ctx(),"settings.action",
                    crate::floating_notice::Tone::Error,format!("UI 이펙트 설정 저장 실패: {error}")),
            }
        }
    }
    fn show_accounts(&mut self,ui:&mut Ui,editable:bool,gateway:Arc<dyn BandoGateway>){
        ui.scope(|ui|{
        let width=ui.available_width().min(theme::SETTINGS_ACCOUNT_CARD_MAX_WIDTH);
        ui.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::Bounded,width);
        crate::card::measured_management_section_card(ui,|card|{
            card.add_enabled_ui(editable,|form|{
                crate::popup::modal_form_row_spacing(form);
                let mut added_account=None;
                form.horizontal(|header|{
                    crate::settings_help::heading(header,"입금 계좌");
                    header.with_layout(Layout::right_to_left(Align::Center),|actions|{
                        if crate::button::action(
                            actions,"＋ 계좌 추가",ButtonRole::Standard,true
                        ).clicked(){
                            let mut accounts=self.draft.get("accounts")
                                .and_then(Value::as_array).cloned().unwrap_or_default();
                            let id=settings_store::new_account_id();
                            accounts.push(json!({
                                "id":id,"bank":"","number":"","holder":""
                            }));
                            added_account=Some(id);
                            self.draft["accounts"]=json!(accounts);
                        }
                    });
                });
                crate::ui_primitives::section_divider(form);
                crate::ui_layout::apply_spacing_role(form,crate::ui_layout::SpacingRole::AccountFields);
                self.show_account_rows(form,ACCOUNT_VISIBLE_ROWS,Arc::clone(&gateway),added_account.as_deref());
            });
        });
        });
    }
    /// One account per compact registry row. The common table owns the
    /// header, row height, clipping and both scroll axes.
    fn show_account_rows(&mut self,ui:&mut Ui,visible:usize,gateway:Arc<dyn BandoGateway>,added_account:Option<&str>){
        let mut accounts=self.draft.get("accounts")
            .and_then(Value::as_array).cloned().unwrap_or_default();
        let deletion_reason=|id:&str|->Option<String>{
            let mut references=Vec::new();
            for (key,label) in [("businessProfiles","사업자"),("salesChannels","판매 경로")]{
                if self.draft[key].as_array().is_some_and(|rows|
                    rows.iter().any(|row|row["accountId"].as_str()==Some(id))){
                    references.push(label);
                }
            }
            if self.source["usedAccounts"].as_array().is_some_and(|ids|
                ids.iter().any(|value|value.as_str()==Some(id))){
                references.push("거래처");
            }
            if bando_data_access::unresolved_legacy_account_count(&self.draft,id)>0{references.push("미정리 기존 추천 설정");}
            (!references.is_empty()).then(||format!(
                "{}에서 사용하는 계좌입니다. 해당 계좌 연결을 변경한 후 삭제하세요.",
                references.join(", ")
            ))
        };
        let mut delete=None;
        let mut transfer=None;
        let clean=!self.dirty();
        let count=accounts.len();
        let reveal=added_account.and_then(|id|accounts.iter().position(|account|account["id"].as_str()==Some(id)));
        let _account_viewport=crate::table::registry_table_reserved_rows(
            ui,"settings-bank-account-list",["은행명","계좌번호","예금주",""],
            crate::table::RegistryColumns::balanced_text(account_table_columns(),3).left_text_headings(),
            visible,count,reveal,|_|false,|row,cells,index,_|{
                let account=&mut accounts[index];
                let id=field(account,"id");
                for (column,key) in ["bank","number","holder"].into_iter().enumerate(){
                    let cell=cells[column];
                    let edit_rect=cell.shrink2(Vec2::new(theme::SPACE_2,
                        (cell.height()-theme::INPUT_HEIGHT).max(0.0)/2.0));
                    let mut current=field(account,key);
                    let bank=field(account,"bank");
                    let clip=row.clip_rect().intersect(cell);
                    let enabled=row.is_enabled();
                    let stored_number=settings(&self.source)["accounts"].as_array().into_iter().flatten()
                        .find(|stored|stored["id"].as_str()==Some(id.as_str()))
                        .and_then(|stored|stored["number"].as_str());
                    let response=crate::table::control_cell(row,(&id,key),edit_rect,clip,
                        Layout::left_to_right(Align::Center),enabled,true,|editor|{
                            account_fields::edit(editor,key,&bank,&mut current,edit_rect.width(),true,stored_number)
                        });
                    if key=="bank"&&added_account==Some(id.as_str())&&response.enabled(){
                        response.request_focus();
                        response.scroll_to_me(None);
                    }
                    if response.changed(){account[key]=json!(current);}
                }
                crate::table::registry_actions(row,cells[3],|actions|{
                    let reason=deletion_reason(&id);
                    let response=crate::button::action_with_min_width(actions,"삭제",ButtonRole::Danger,reason.is_none(),theme::SETTINGS_ACCOUNT_ACTION_BUTTON_WIDTH);
                    if let Some(reason)=reason{
                        let _=response.on_disabled_hover_text(reason);
                    }else if response.clicked(){
                        delete=Some(index);
                    }
                    let linked=deletion_reason(&id).is_some();
                    let action=crate::button::action_with_min_width(actions,"이전",ButtonRole::Standard,linked&&clean,theme::SETTINGS_ACCOUNT_ACTION_BUTTON_WIDTH);
                    if action.clicked(){transfer=Some(id.clone());}
                    else if !linked||!clean{let _=action.on_disabled_hover_text(if !clean{"계좌 설정을 저장한 후 이전하세요."}else{"이전할 계좌 연결이 없습니다."});}
                });
            });
        #[cfg(test)]
        crate::ui_test_support::record("account viewport",_account_viewport);
        if let Some(index)=delete{
            let id=field(&accounts[index],"id");
            if let Some(reason)=deletion_reason(&id){
                self.error=Some(reason);
            }else{
                accounts.remove(index);
                let brand=self.draft.get_mut("brandAccounts");
                if let Some(map)=brand.and_then(Value::as_object_mut){
                    for key in ["BANDOSTAND","BANDOMALL"]{
                        if map.get(key).and_then(Value::as_str)==Some(id.as_str()){
                            map.insert(key.into(),json!(""));
                        }
                    }
                }
                if field(&self.draft,"defaultAccountId")==id{
                    self.draft["defaultAccountId"]=json!("");
                }
            }
        }
        self.draft["accounts"]=json!(accounts);
        if let Some(id)=transfer{
            if !self.dirty(){self.begin_account_transfer(id,gateway,ui.ctx().clone());}
            else{self.error=Some("계좌 설정을 저장한 후 이전하세요.".into());}
        }
    }

    fn begin_account_transfer(&mut self,source:String,gateway:Arc<dyn BandoGateway>,ctx:Context){
        let Some(revision)=self.source["revision"].as_u64() else{return;};
        let (tx,rx)=mpsc::channel();
        let id=source.clone();
        thread::spawn(move||{let result=gateway.preview_account_transfer(revision,&id);let _=tx.send(result);ctx.request_repaint();});
        self.account_transfer=Some(AccountTransfer{source,revision,counts:None,selected:[false;4],
            new_mode:false,input:json!({}),choice:String::new(),error:None,pending:Some(rx)});
    }
    pub fn has_account_transfer(&self)->bool{self.account_transfer.is_some()}
    pub fn show_account_transfer(&mut self,ctx:&Context,area:egui::Rect,gateway:Arc<dyn BandoGateway>){
        let Some(mut transfer)=self.account_transfer.take() else{return;};
        if let Some(rx)=transfer.pending.as_ref(){
            let answer=match rx.try_recv(){
                Ok(result)=>Some(result),
                Err(mpsc::TryRecvError::Disconnected)=>Some(Err("계좌 이전 연결이 중단되었습니다.".into())),
                Err(mpsc::TryRecvError::Empty)=>None
            };
            if let Some(answer)=answer{
                transfer.pending=None;
                match answer{
                    Ok(result) if result.get("settings").is_some()=>{
                        self.source=result;self.draft=settings(&self.source).clone();
                        self.error=None;self.notice=Some("계좌 이전이 완료되었습니다.".into());
                        return;
                    }
                    Ok(result)=>{
                        match serde_json::from_value::<[usize;4]>(result["counts"].clone()){
                            Ok(counts)=>{transfer.counts=Some(counts);transfer.selected=counts.map(|n|n>0);}
                            Err(_)=>transfer.error=Some("이전 대상 수를 확인하지 못했습니다.".into()),
                        }
                    }
                    Err(error)=>transfer.error=Some(error),
                }
            }
        }
        let accounts=self.draft["accounts"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let source=accounts.iter().find(|a|a["id"].as_str()==Some(transfer.source.as_str())).unwrap_or(&Value::Null);
        let source_identity=bando_data_access::account_identity(source);
        let eligible=|a:&Value|a["id"].as_str()!=Some(transfer.source.as_str())&&account_complete(a)&&
            bando_data_access::account_identity(a).is_some_and(|key|Some(key)!=source_identity);
        let mut cancel=false;let mut apply=None;
        let busy=transfer.pending.is_some();
        let width=crate::popup::modal_bounded_content_width(area.width(),560.0);
        let height=crate::popup::modal_editor_body_max_height(area.height()).min(690.0);
        crate::popup::modal_backdrop(ctx,"account-transfer-backdrop",false);
        crate::popup::modal_window(ctx,"계좌 이전","account-transfer",area).fixed_size(egui::vec2(width,height+
            theme::MODAL_HEADER_HEIGHT+crate::popup::modal_workspace_footer_reserve()+theme::MODAL_MASTER_WORKSPACE_GAP))
            .show(ctx,|ui|{
                ui.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::Fixed,width);
                let (close,_,_)=crate::popup::modal_editor_workspace(ui,"계좌 이전","닫기",!busy,|workspace|{
                    workspace.body_region(|host|{
                        // Reserve a native solid rail outside the form's content.
                        crate::scrollbar::apply_management_scroll_role(host,crate::scrollbar::ManagementScrollRole::Standard);
                        let rail=theme::scroll_rail_geometry(theme::ScrollRailRole::Standard);
                        // Keep the content width stable whether the native rail is visible or not.
                        let content_width=(host.available_width()-rail.width-rail.inner_margin-rail.outer_margin-theme::SPACE_4).max(1.0);
                        crate::ui_layout::fixed_result_viewport(host,"account-transfer-body",height,|body|{
                                body.add_enabled_ui(!busy&&transfer.counts.is_some(),|form|{
                                    // Standard solid rail supplies 4pt inner margin. Keep an
                                    // additional 4pt content gutter so controls never touch it.
                                    let form_width=content_width.min((form.available_width()-theme::SPACE_4).max(1.0));
                                    form.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::Bounded,form_width);
                                    // Stage boundaries own their exact spacing, while each form keeps native row spacing.
                                    form.spacing_mut().item_spacing.y=0.0;
                                    // The origin is an identity, not a validation message or
                                    // an editor. Keep its account number as the primary value.
                                    form.scope(|content|{
                                        crate::popup::modal_form_row_spacing(content);
                                        crate::settings_help::heading(content,"선택한 기존 계좌");
                                        content.add_space(theme::SPACE_4);
                                        let width=content.available_width();
                                        let number=field(source,"number");
                                        let identity=format!("{} / {}",field(source,"bank"),field(source,"holder"));
                                        crate::ui_layout::fixed_row(content,Vec2::new(width,2.0*theme::INPUT_HEIGHT+theme::SPACING),
                                            Layout::top_down(Align::Min),|slot|{
                                                crate::card::section_frame().show(slot,|summary|{
                                                    let width=summary.available_width();
                                                    summary.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::FillAvailable,width);
                                                    summary.spacing_mut().item_spacing.y=theme::SPACE_4;
                                                    summary.add(crate::ui_primitives::truncated_label(typography::body(&identity)));
                                                    summary.add(crate::ui_primitives::truncated_label(typography::section_heading(&number)));
                                                });
                                            });
                                    });
                                    crate::ui_primitives::section_divider_symmetric(form,theme::SPACE_16);
                                    form.scope(|content|{
                                        crate::popup::modal_form_row_spacing(content);
                                        crate::settings_help::heading(content,"다음 연결 정보를 이전합니다.");
                                        content.add_space(theme::SPACE_4);
                                        let counts=transfer.counts.unwrap_or([0;4]);
                                        let all_available=counts.iter().any(|n|*n>0);
                                        let mut all=all_available&&counts.iter().zip(transfer.selected).all(|(n,s)|*n==0||s);
                                        let toolbar_width=content.available_width();
                                        let (_,mut result)=crate::ui_layout::fixed_row(content,Vec2::new(toolbar_width,theme::INPUT_HEIGHT),
                                            Layout::left_to_right(Align::Center),|toolbar|{
                                                if crate::checkbox::checkbox(toolbar,&mut all,"전체 선택",all_available).changed(){
                                                    transfer.selected=counts.map(|n|all&&n>0);
                                                }
                                                // Reserve the original result area without painting a stale total.
                                                use crate::ui_layout::geometry::{AlignedUiBuilderExt as _,SharedUiClipExt as _};
                                                let rect=crate::ui_layout::geometry::aligned_rect(toolbar.available_rect_before_wrap());
                                                let mut result=toolbar.new_child(egui::UiBuilder::new()
                                                    .id_salt("account-transfer-selection-total")
                                                    .aligned_max_rect(rect)
                                                    .layout(Layout::right_to_left(Align::Center)));
                                                result.restrict_shared_clip(rect.intersect(toolbar.clip_rect()));
                                                result.spacing_mut().item_spacing.x=theme::SPACE_4;
                                                result
                                            });
                                        let legacy=bando_data_access::has_unresolved_legacy_accounts(&self.draft);
                                        let draw=|ui:&mut Ui,selected:&mut [bool;4],i:usize,label:&str|{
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
                                                crate::popup::modal_body_pair_with_gap(group,&mut transfer.selected,214.0,theme::SPACE_24,
                                                    |left,selected|{
                                                        draw(left,selected,0,"사업자 기본 계좌");
                                                        draw(left,selected,2,"거래처 추천 계좌");
                                                    },
                                                    |right,selected|{
                                                        draw(right,selected,1,"판매 경로 기본 계좌");
                                                        if legacy{draw(right,selected,3,"미정리 기존 추천 계좌");}
                                                    });
                                            });
                                        // Compute and paint the result only after every selection control has run.
                                        let total:usize=counts.iter().zip(transfer.selected).filter(|(_,s)|*s).map(|(n,_)|*n).sum();
                                        result.label(typography::body("선택됨"));
                                        result.label(typography::subsection_heading(&format!("{total}개")));
                                        content.label(typography::caption("기존 입금 안내 및 과거 거래 기록은 변경되지 않습니다."));
                                    });
                                    crate::ui_primitives::section_divider_symmetric(form,theme::SPACE_16);
                                    let mut valid_new=false;
                                    let mut existing=None;
                                    form.scope(|content|{
                                        crate::popup::modal_form_row_spacing(content);
                                        crate::settings_help::heading(content,"변경할 계좌");
                                        content.add_space(theme::SPACE_4);
                                        let mut focus_new_bank=false;
                                        if let Some(tab)=crate::button::management_tabs(content,&[
                                            ("등록된 계좌 선택",!transfer.new_mode,true),("신규 계좌 등록",transfer.new_mode,true)
                                        ]){
                                            if transfer.new_mode!=(tab==1){
                                                transfer.new_mode=tab==1;
                                                focus_new_bank=transfer.new_mode;
                                                transfer.choice.clear();transfer.input=json!({});transfer.error=None;
                                            }
                                        }
                                        // The outer viewport reserves the modal height. Only
                                        // actual controls/messages contribute to scroll extent.
                                        let (new_ok,existing_account)=content.scope(|fields|{
                                        crate::popup::modal_form_row_spacing(fields);
                                        let old=transfer.input.clone();
                                        if !transfer.new_mode{
                                            transfer.input=accounts.iter().find(|a|a["id"].as_str()==Some(transfer.choice.as_str())).cloned().unwrap_or_else(||json!({}));
                                        }
                                        if transfer.new_mode{
                                            for (key,label) in [("bank","은행명"),("number","계좌번호"),("holder","예금주")]{
                                                let mut current=field(&transfer.input,key);
                                                let bank=field(&transfer.input,"bank");
                                                let response=crate::popup::modal_labeled_row(fields,label,|line|{
                                                    let width=line.available_width();
                                                    account_fields::edit(line,key,&bank,&mut current,width,false,None)
                                                });
                                                // Request native focus once on entry, never on subsequent input frames.
                                                if focus_new_bank&&key=="bank"&&response.enabled(){response.request_focus();}
                                                if response.changed(){transfer.input[key]=json!(current);}
                                            }
                                        }
                                        if transfer.new_mode&&old!=transfer.input{transfer.choice.clear();transfer.error=None;}
                                    let identity=bando_data_access::account_identity(&transfer.input);
                                    let matching:Vec<&Value>=if transfer.new_mode&&identity.is_some(){accounts.iter().filter(|a|bando_data_access::account_identity(a)==identity).collect()}else{Vec::new()};
                                    let self_match=transfer.new_mode&&identity.is_some()&&identity==source_identity;
                                    let complete=account_complete(&transfer.input)&&identity.is_some();
                                    let exact=matching.len()==1&&matching[0]["holder"].as_str().map(str::trim)==transfer.input["holder"].as_str().map(str::trim);
                                    let options:Vec<&Value>=if transfer.new_mode{matching.iter().copied().filter(|a|eligible(a)).collect()}else{accounts.iter().filter(|a|eligible(a)).collect()};
                                    let auto=transfer.new_mode&&complete&&!self_match&&exact;
                                    if auto{transfer.choice=field(matching[0],"id");}
                                    let selected_account=options.iter().find(|a|a["id"].as_str()==Some(transfer.choice.as_str())).copied();
                                    let caption=selected_account.map(account_display).unwrap_or_else(||"계좌 선택".into());
                                    // Existing mode: the selector is the only account display.
                                    // New mode: reveal it only for a duplicate requiring a decision.
                                    if !transfer.new_mode||(complete&&!self_match&&!matching.is_empty()&&!auto){
                                    crate::popup::modal_labeled_row(fields,"등록된 계좌",|line|{
                                        let width=line.available_width();
                                        crate::dropdown::management_dropdown(line,&caption,width,!options.is_empty()&&!auto&&!self_match,|choices|{
                                            for row in &options{
                                                let id=field(row,"id");
                                                let label=if matching.len()>1{format!("{} [{}]",account_display(row),id)}else{account_display(row)};
                                                crate::dropdown::management_dropdown_option(choices,&mut transfer.choice,id,&label);
                                            }
                                        });
                                    });
                                    }
                                    let existing=options.iter().find(|a|a["id"].as_str()==Some(transfer.choice.as_str())).copied();
                                    let valid_new=transfer.new_mode&&complete&&!self_match&&matching.is_empty();
                                    let valid_existing=existing.is_some()&&!self_match&&(!transfer.new_mode||complete);
                                    let status=if self_match{"선택한 계좌와 동일한 계좌로 이전할 수 없습니다.".into()}
                                        else if !transfer.new_mode{
                                            if options.is_empty(){"이전 가능한 등록 계좌가 없습니다.".into()}
                                            else{String::new()}
                                        }
                                        else if !complete{
                                            if account_complete(&transfer.input)&&identity.is_none(){
                                                "계좌번호는 숫자와 하이픈, 공백만 입력할 수 있습니다.".into()
                                            }else{String::new()}
                                        }
                                        else if matching.is_empty(){"신규 계좌를 등록하고 연결 정보를 이전합니다.".into()}
                                        else if auto{"이미 등록된 계좌입니다. 신규 등록 없이 사용합니다.".into()}
                                        else if valid_existing{"선택한 등록 계좌로 연결 정보를 이전합니다.".into()}
                                        else if matching.len()>1{"동일한 계좌가 여러 개 있습니다. 등록 계좌를 직접 선택하세요.".into()}
                                        else{format!("등록된 예금주: {}. 등록된 계좌를 선택하거나 입력값을 수정하세요.",field(matching[0],"holder"))};
                                    // A message belongs to the visible form; absent
                                    // messages must not create invisible scrollable rows.
                                    if !status.is_empty(){
                                        let state=if self_match||(transfer.new_mode&&account_complete(&transfer.input)&&identity.is_none()){theme::TextState::Error}
                                            else if transfer.new_mode&&complete&&!matching.is_empty()&&(auto||!valid_existing){theme::TextState::ActionRequired}
                                            else{theme::TextState::Normal};
                                        fields.label(typography::caption_with_state(&status,state)).on_hover_text(&status);
                                    }
                                    (valid_new,existing.filter(|_|valid_existing))
                                        }).inner;
                                        valid_new=new_ok;
                                        existing=existing_account;
                                    });
                                    if (valid_new||existing.is_some())&&transfer.selected.iter().any(|v|*v){
                                        let mut request=json!({"sourceId":transfer.source,"revision":transfer.revision,
                                            "counts":transfer.counts,"selected":transfer.selected});
                                        if let Some(existing)=existing{request["existingId"]=existing["id"].clone();}
                                        else{request["newAccount"]=transfer.input.clone();}
                                        apply=Some(request);
                                    }
                                });
                                let error_width=content_width.min((body.available_width()-theme::SPACE_4).max(1.0));
                                let message=transfer.error.as_deref().or(if busy{Some("처리 중…")}else{None});
                                if message.is_some_and(|text|!text.trim().is_empty()){
                                    crate::ui_layout::fixed_status_slot(body,error_width,42.0,message,message,
                                        if transfer.error.is_some(){theme::message_ink(theme::MessageInkRole::Danger)}
                                        else{theme::text_ink(theme::TextRole::Value,theme::TextState::Normal)});
                                }
                            });
                    });
                    workspace.footer(|left|{
                        if crate::button::action(left,"취소",ButtonRole::Standard,!busy).clicked(){cancel=true;}
                    },|right|{
                        if !crate::button::action(right,"이전 적용",ButtonRole::Primary,!busy&&apply.is_some()).clicked(){apply=None;}
                    });
                });
                cancel|=close;
            });
        if cancel&&!busy{return;}
        if let Some(mut request)=apply.filter(|_|!busy){
            if request["newAccount"].is_object(){request["newAccount"]["id"]=json!(settings_store::new_account_id());}
            let (tx,rx)=mpsc::channel();
            let ctx=ctx.clone();transfer.error=None;transfer.pending=Some(rx);
            thread::spawn(move||{let result=gateway.transfer_account(request);let _=tx.send(result);ctx.request_repaint();});
        }
        self.account_transfer=Some(transfer);
    }
    fn show_files(&mut self,ui:&mut Ui,editable:bool){
        let sections=[
            ("excelDirectory","Excel 보관함 위치",
              "설정되지 않음","보관함 폴더 선택"),
            ("factoryReplyDirectory","공장 회신 자동 수신 폴더",
              "미설정: 수동 Excel 업로드만 사용","수신 폴더 선택"),
            ("orderImageInboxDirectory","발주 이미지 자동 수신 폴더",
              "미설정: 이미지 폴더 자동 수신 중지","수신 폴더 선택"),
        ];
        // Each folder is an independent setting group using the same card
        // header and body geometry as the basic and data tabs.
        for (index,(key,title,empty,button)) in sections.iter().enumerate(){
            if index>0{ui.add_space(theme::SPACE_12);}
            card(ui,title,|area|{
                let value=field(&self.draft,key);
                let displayed=if value.is_empty(){*empty}else{value.as_str()};
                let mut draw_actions=|buttons:&mut Ui|{
                    if crate::button::action(
                        buttons,button,ButtonRole::Standard,
                        editable&&self.folder_picker.is_none()
                    ).clicked(){
                        self.choose_folder(key,buttons.ctx().clone());
                    }
                    // React's "보관함 열기" uses the SAVED Excel path
                    // (state.settings), not a newly chosen unsaved draft.
                    let saved_excel=field(settings(&self.source),"excelDirectory");
                    if index==0 && !saved_excel.is_empty(){
                        if crate::button::action(
                            buttons,"보관함 열기",ButtonRole::Standard,true
                        ).clicked(){
                            self.open_folder(&saved_excel);
                        }
                    }else if index>0 && !value.is_empty(){
                        if crate::button::action(buttons,"자동 수신 중지",
                            ButtonRole::Quiet,editable).clicked(){
                            self.draft[*key]=json!("");
                        }
                    }
                };
                let actions_width=theme::MANAGEMENT_EXCEL_TOOLBAR_ACTIONS_WIDTH;
                if area.available_width()>=actions_width+theme::MANAGEMENT_SEARCH_MIN_WIDTH+theme::SPACE_12{
                    crate::ui_layout::management_toolbar_pair(area,crate::ui_layout::ToolbarPair{
                        search_id:"settings-path",actions_id:"settings-path-actions",
                        narrow_search_id:"settings-path-narrow",narrow_actions_id:"settings-path-actions-narrow",
                        stack_width:actions_width+theme::MANAGEMENT_SEARCH_MIN_WIDTH+theme::SPACE_12,
                        search_max:f32::INFINITY,actions_width,narrow_actions_first:false,
                        actions_rtl:true,clip:true,
                    },|slot,part|match part{
                        crate::ui_layout::ToolbarPart::Search=>{
                            slot.add(crate::ui_primitives::truncated_label(typography::body(displayed)));
                        }
                        crate::ui_layout::ToolbarPart::Actions=>draw_actions(slot),
                    });
                }else{
                    area.add(crate::ui_primitives::truncated_label(typography::body(displayed)));
                    area.with_layout(Layout::right_to_left(Align::Center).with_main_wrap(true),draw_actions);
                }
                if *key=="factoryReplyDirectory"{
                    let saved=settings(&self.source);
                    let root=field(saved,"factoryReplyDirectory");
                    if !root.is_empty(){
                        for location in saved["dispatchLocations"].as_array().into_iter().flatten(){
                            let id=field(location,"id");
                            if id=="FACTORY"||field(location,"mode")!="REQUEST"||location["active"]==false{continue;}
                            if let Ok((folder,_))=bando_data_access::excel_aggregate_jobs::reply_job_origin(&id)
                                .and_then(|key|bando_data_access::excel_aggregate_jobs::reply_archive_parts(&key)){
                                let path=std::path::Path::new(&root).join(folder);
                                area.label(typography::body(&format!("{} 회신 수신",field(location,"name"))));
                                let display=path.to_string_lossy();
                                area.add(crate::ui_primitives::truncated_label(typography::body(display.as_ref())));
                            }
                        }
                    }
                }
            });
        }
    }
    fn save_bar(&mut self,ui:&mut Ui,gateway:Arc<dyn BandoGateway>){
        ui.add_space(theme::SPACE_8);
        ui.horizontal(|bar|{
            bar.with_layout(Layout::right_to_left(Align::Center),|actions|{
                let response=crate::button::action(
                    actions,"설정 저장",
                    ButtonRole::Primary,!self.read_only()&&!self.busy()&&self.dirty()
                );
                if response.clicked(){
                    self.save(gateway.clone(),actions.ctx().clone());
                }

            });
        });
    }
    pub fn has_reload_confirmation(&self)->bool{
        self.reload_confirmation
    }
    pub fn show_reload_confirmation(
        &mut self,ctx:&Context,area:egui::Rect,gateway:Arc<dyn BandoGateway>
    ){
        if self.reload_confirmation{
            crate::popup::modal_backdrop(ctx,"settings-reload-backdrop",false);
            crate::popup::show_decision_window(ctx,"저장된 설정 불러오기","settings-reload-confirm",area,|ui|{
                crate::popup::decision_workspace(ui,|decision|{
                    if decision.header("저장된 설정 불러오기","취소",true
                    ){self.reload_confirmation=false;}
                    decision.body(|ui|{
                        ui.label(typography::body(
                            "입력 중인 설정을 닫고 저장된 설정을 다시 불러올까요?"
                        ));
                    });
                    decision.actions(|actions|{
                        if crate::button::action(
                            actions,"불러오기",ButtonRole::Primary,true
                        ).clicked(){
                            self.reload_confirmation=false;
                            self.reload(Arc::clone(&gateway),ctx.clone());
                        }
                    });
                });
            });
            return;
        }
    }
    fn show_system(&mut self,ui:&mut Ui){
        card(ui,"주소 데이터 관리",|area|{
            let updating=crate::address_service::syncing()||self.address_install_job.pending();
            let enabled=cfg!(windows)&&!updating;
            let status=crate::address_service::display_status();
            area.label(typography::body(&status));
            area.label(typography::body("설치 후 매일 첫 실행 시 자동으로 갱신합니다."));
            if updating{area.ctx().request_repaint_after(std::time::Duration::from_millis(500));}
            if crate::button::action(area,"주소 데이터 설치·업데이트",ButtonRole::Primary,enabled).clicked(){
                crate::floating_notice::dispatch_pointer(area.ctx(),"settings.action");
                self.address_install_job.submit(area.ctx().clone(),||crate::address_service::synchronize(true));
            }
        });
        card(ui,"프로그램 정보",|area|{
            let version=env!("CARGO_PKG_VERSION");
            crate::popup::modal_form_row_spacing(area);
            crate::popup::modal_labeled_row(area,"현재 버전",|line|{
                line.label(typography::body(&format!("v{version}")));
            });
            crate::popup::modal_labeled_row(area,"빌드 ID",|line|{
                line.add(crate::ui_primitives::truncated_label(typography::body(
                    option_env!("BANDO_BUILD_ID").unwrap_or("미지정")
                )));
            });
        });
    }
}

#[cfg(test)]
mod management_async_layout_tests{
    use super::*;

    #[test]
    fn settings_account_row_budget_tracks_shared_geometry(){
        assert_eq!(ACCOUNT_VISIBLE_ROWS,10);
        assert_eq!(settings_save_reserve(),
            crate::button::action_style(ButtonRole::Primary,true,false).0+theme::SPACE_8);
    }

    #[test]
    fn conflict_restore_action_stays_in_fixed_title_slot_without_moving_tabs(){
        fn measure(conflict:bool)->(f32,f32,f32,egui::Rect,Option<egui::Rect>,f32){
            let ctx=Context::default();
            crate::typography::install(&ctx);
            let mut measured=None;
            let mut raw=egui::RawInput::default();
            raw.screen_rect=Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,Vec2::new(1280.0,720.0)
            ));
            let _=ctx.run(raw,|ctx|{
                egui::CentralPanel::default().show(ctx,|ui|{
                    ui.set_width(1248.0);
                    let (clicked,button,title,right)=settings_title_row(
                        ui,conflict,true
                    );
                    assert!(!clicked);
                    let title_bottom=ui.cursor().top();
                    ui.add_space(theme::SPACE_8);
                    let tabs_top=ui.cursor().top();
                    crate::ui_layout::management_top_content(ui,|top|{
                        crate::button::management_tabs(top,&[
                            ("기본 설정",true,true),
                            ("파일 관리",false,true),
                            ("시스템",false,true)
                        ]);
                    });
                    let tabs_bottom=ui.cursor().top();
                    measured=Some((
                        title_bottom,tabs_top,tabs_bottom,title,button,right
                    ));
                });
            });
            measured.expect("settings title and tabs were rendered")
        }
        let source=include_str!("settings_view.rs");
        let page=source.split("pub fn show_page(").nth(1).unwrap()
            .split("let selected_tab=").next().unwrap();
        assert!(page.contains("settings_title_row("));
        let normal=measure(false);
        let conflict=measure(true);
        let near=|a:f32,b:f32|(a-b).abs()<=0.5;
        assert!(near(normal.0,conflict.0),
            "conflict action changed the title row bottom");
        assert!(near(normal.1,conflict.1),
            "conflict action moved the settings tabs");
        assert!(near(normal.2,conflict.2),
            "conflict action changed the tab row height");
        assert!(near(normal.3.top(),conflict.3.top()));
        assert!(near(normal.3.bottom(),conflict.3.bottom()));
        assert!(near(conflict.3.height(),theme::ACTION_STANDARD_HEIGHT));
        let button=conflict.4.expect("conflict state must expose restore action");
        assert!(near(button.right(),conflict.5),
            "restore action is not aligned to the title content's right edge");
        assert!(near(button.height(),theme::ACTION_STANDARD_HEIGHT));
        assert!(near(button.center().y,conflict.3.center().y));
    }
}

#[cfg(test)]
impl SettingsView {
    pub(crate) fn geometry_fixture(gateway:Arc<dyn BandoGateway>,ctx:egui::Context,tab:usize,loaded:bool)->Self{
        let mut page=Self::new(gateway,ctx);
        page.loading.reset();page.tab=SettingsTab::ALL[tab];page.loaded=loaded;if loaded{page.source=serde_json::json!({"settings":{},"readOnly":true,"dataAvailable":false});page.draft=serde_json::json!({});}
        page
    }

    pub(crate) fn geometry_begin_read(&mut self)->Box<dyn FnOnce(Result<usize,String>)>{
        let finish=self.loading.geometry_begin_read();
        self.error=None;
        Box::new(move |answer|{
            let result=answer.map(|count|{
                let accounts=(0..count).map(|i|json!({"id":format!("geometry-account-{i}"),
                    "bank":"합성 은행","number":format!("TEST-{i:04}"),"holder":"검증 전용"})).collect::<Vec<_>>();
                let folder=if count==0{String::new()}else{"C:/geometry-only/long-synthetic-path/not-a-real-directory".repeat(3)};
                json!({"settings":{"accounts":accounts,"brandAccounts":{},
                    "excelDirectory":folder.clone(),"factoryReplyDirectory":folder.clone(),
                    "orderImageInboxDirectory":folder},"readOnly":true,"dataAvailable":false})
            });
            finish(result);
        })
    }
    pub(crate) fn geometry_read_failed(&self)->bool{self.error.is_some()}
}
