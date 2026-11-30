//! React SettingsView + SettingsPanel native UI. Controls, field keys,
 //! section order, dirty-tab guard and CAS saves match the original React
 //! implementation. The shared theme/components own visual tokens.
use crate::ui_layout::geometry::SharedAllocationExt as _;
use crate::{gateway::BandoGateway, settings_store, theme::{self,ButtonRole}, typography};
use crate::ui_layout::geometry::UiWidthPolicyExt;
use eframe::egui::{self,Align,Context,Layout,Ui,Vec2};
use serde_json::{json,Map,Value};
use std::{sync::{mpsc::{self,Receiver},Arc},thread};

#[derive(Copy,Clone,Eq,PartialEq)]
pub enum SettingsTab { Basic, Files, Data, System }
impl SettingsTab{
    const ALL:[Self;4]=[Self::Basic,Self::Files,Self::Data,Self::System];
    fn label(self)->&'static str {
        match self {
            Self::Basic=>"기본 설정",Self::Files=>"파일 관리",
            Self::Data=>"데이터 관리",Self::System=>"시스템"
        }
    }
}

#[derive(Clone,Copy,Eq,PartialEq)]
enum SaveKind{Regular,Scale}
type Pending=Receiver<Result<Value,String>>;

pub struct SettingsView{
    tab:SettingsTab,
    tab_snapshots:crate::view_state::NavigationSnapshots<4>,
    source:Value,
    draft:Value,
    loaded:bool,
    loading:crate::screen_refresh::ReadRefresh<Value>,
    saving:Option<(SaveKind,Pending)>,
    folder_picker:Option<(String,Receiver<Result<Option<String>,String>>)>,
    data_request:Option<(String,Pending)>,
    archive:Option<Vec<Value>>,
    archive_cache:crate::screen_refresh::ViewProjectionCache<String,Vec<usize>>,
    archive_query:String,
    archive_open:bool,
    backups:Vec<String>,
    preview_backups:Vec<String>,
    backup_refresh_after_create:Option<&'static str>,
    restore_target:Option<(String,bool)>,
    draft_recovery_request:Option<String>,
    draft_recovery_pending:Option<Receiver<Result<crate::preview_store::DraftRecovery,String>>>,
    recovered_source:Option<crate::preview_store::WorkingSource>,
    restored:bool,
    requested_tab:Option<SettingsTab>,
    switch_after_save:bool,
    reload_confirmation:bool,
    pub error:Option<String>,
    notice:Option<String>,
}
fn settings(state:&Value)->&Value{
    state.get("settings").unwrap_or(&Value::Null)
}
fn field(value:&Value,key:&str)->String{
    value.get(key).and_then(Value::as_str).unwrap_or("").to_owned()
}
// Keep the effective path empty when paused, but persist the last selected
// directory in the same settings CAS. Existing inbox consumers need no change.
fn paused_directory_key(key:&str)->Option<&'static str>{
    match key{
        "factoryReplyDirectory"=>Some("factoryReplyPausedDirectory"),
        "orderImageInboxDirectory"=>Some("orderImageInboxPausedDirectory"),
        _=>None,
    }
}
fn toggle_auto_receive(settings:&mut Value,key:&str){
    let Some(paused_key)=paused_directory_key(key) else{return;};
    let active=field(settings,key);
    let paused=field(settings,paused_key);
    if !active.is_empty(){
        settings[paused_key]=json!(active);
        settings[key]=json!("");
    }else if !paused.is_empty(){
        settings[key]=json!(paused);
        settings[paused_key]=json!("");
    }
}
fn canonical(key:&str,value:Option<&Value>)->Value{
    match key{
        "uiScale"=>json!(value.and_then(Value::as_u64).unwrap_or(100)),
        "accounts"=>value.filter(|v|v.is_array())
            .cloned().unwrap_or_else(||json!([])),
        "brandAccounts"=>json!({
            "BANDOSTAND":value.and_then(|v|v.get("BANDOSTAND"))
                .and_then(Value::as_str).unwrap_or(""),
            "BANDOMALL":value.and_then(|v|v.get("BANDOMALL"))
                .and_then(Value::as_str).unwrap_or(""),
        }),
        "senderName"=>{
            let value=value.and_then(Value::as_str).filter(|v|!v.is_empty())
                .unwrap_or("반도스탠드");
            json!(value)
        },
        _=>json!(value.and_then(Value::as_str).unwrap_or("")),
    }
}
const EDIT_KEYS:[&str;15]=[
    "uiScale","operatorName","senderName","senderAddress","senderPostcode",
    "senderPhone","senderMobile","accounts","defaultAccountId","brandAccounts",
    "excelDirectory","factoryReplyDirectory","orderImageInboxDirectory",
    "factoryReplyPausedDirectory","orderImageInboxPausedDirectory"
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
    (Value::Object(changes),Value::Object(expected))
}
fn changed(saved:&Value,edited:&Value)->bool{
    !diff(saved,edited,false).0.as_object().is_none_or(Map::is_empty)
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
        crate::input::flexible_text_field(line,&mut current,width,"")
    });
    if response.changed(){draft[key]=json!(current);}
}
// Reserve the same gap and action geometry that the actual footer uses.
fn settings_save_reserve()->f32{
    crate::button::action_style(ButtonRole::Primary,true,false).0+theme::SPACE_8
}
fn account_table_columns()->[f32;4]{
    let [bank,number,holder]=theme::SETTINGS_ACCOUNT_FIELD_WIDTHS;
    [bank,number,holder,theme::PRODUCT_TABLE_ACTION_WIDTH]
}
fn account_table_min_width()->f32{
    account_table_columns().iter().sum::<f32>()+3.0*theme::SPACE_8
        +2.0*(theme::SECTION_PADDING+theme::FRAME_STROKE_WIDTH)
        +crate::scrollbar::management_table_scroll_style().allocated_width()
}
fn account_visible_rows(count:usize,budget:f32,wide_recommendations:bool)->usize{
    // One header, two section boundaries, the recommendation controls and
    // the card insets precede/follow the fixed-height row viewport.
    let recommendation_rows=if wide_recommendations{1.0}else{2.0};
    let chrome=2.0*(theme::SECTION_PADDING+theme::FRAME_STROKE_WIDTH)
        +theme::SECTION_HEADER_HEIGHT+2.0*theme::SECTION_DIVIDER_HEIGHT
        +theme::MANAGEMENT_TABLE_HEADER_HEIGHT
        +recommendation_rows*(theme::INPUT_HEIGHT+theme::SPACING);
    let capacity=((budget-chrome)/theme::MANAGEMENT_COMPACT_ROW_HEIGHT)
        .floor().max(1.0) as usize;
    count.max(1).min(capacity).min(6)
}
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
/// Both brand recommendation selectors share the same account master
/// and are stacked vertically for consistent settings-form flow.
fn recommendation_picker(ui:&mut Ui,draft:&mut Value,key:&str,label:&str){
    let mut selected=draft.pointer(&format!("/brandAccounts/{key}"))
        .and_then(Value::as_str).unwrap_or("").to_owned();
    let options=draft.get("accounts").and_then(Value::as_array)
        .cloned().unwrap_or_default();
    let preview=options.iter().find(|account|field(account,"id")==selected)
        .map(account_display).unwrap_or_else(||"계좌 선택".to_owned());
    crate::popup::modal_labeled_row_with_width(ui,label,theme::MODAL_FORM_WIDE_LABEL_WIDTH,|line|{
    crate::dropdown::management_dropdown(
        line,crate::dropdown::DropdownCaption::new(&preview,
            selected.is_empty()||!options.iter().any(|account|field(account,"id")==selected)),
        line.available_width().min(theme::SETTINGS_ACCOUNT_PICKER_MAX_WIDTH),
        true,|choices|{
            crate::dropdown::management_dropdown_option(
                choices,&mut selected,String::new(),"계좌 선택"
            );
            for account in &options{
                if account_complete(account){
                    crate::dropdown::management_dropdown_option(
                        choices,&mut selected,field(account,"id"),
                        &account_display(account)
                    );
                }
            }
        }
    );
    });
    if !draft.get("brandAccounts").is_some_and(Value::is_object){
        draft["brandAccounts"]=json!({"BANDOSTAND":"","BANDOMALL":""});
    }
    draft["brandAccounts"][key]=json!(selected);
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
            folder_picker:None,data_request:None,
            archive:None,archive_cache:Default::default(),archive_query:String::new(),archive_open:false,
            backups:Vec::new(),preview_backups:Vec::new(),backup_refresh_after_create:None,
            restore_target:None,draft_recovery_request:None,draft_recovery_pending:None,
            recovered_source:None,restored:false,
            requested_tab:None,switch_after_save:false,
            reload_confirmation:false,
            error:None,notice:None
        }
    }
    pub(crate) fn suspend_navigation(&mut self,now:std::time::Instant){self.tab_snapshots.suspend(now);}
    fn sync_tab_navigation(&mut self){
        if self.tab_snapshots.visit(self.tab as usize,std::time::Instant::now())&&self.tab==SettingsTab::Data{
            self.archive_query.clear();self.archive_open=false;
        }
    }
    pub(crate) fn reset_navigation(&mut self){
        if self.dirty()||self.busy(){return;}
        self.tab=SettingsTab::Basic;self.tab_snapshots=crate::view_state::NavigationSnapshots::new(0);self.archive_query.clear();self.archive_open=false;
    }
    pub(crate) fn restore_pending(&self)->bool{
        self.draft_recovery_request.is_some()||self.draft_recovery_pending.is_some()||
            self.data_request.as_ref().is_some_and(|(action,_)|matches!(action.as_str(),"restore"|"preview-recover-records"))
    }
    pub(crate) fn take_draft_recovery_request(&mut self)->Option<String>{
        self.draft_recovery_request.take()
    }
    pub(crate) fn begin_draft_recovery(&mut self,result:Result<Receiver<Result<crate::preview_store::DraftRecovery,String>>,String>){
        match result{
            Ok(receiver)=>{self.draft_recovery_pending=Some(receiver);self.error=None;}
            Err(error)=>{self.restore_target=None;self.error=Some(error);}
        }
    }
    pub(crate) fn take_recovered_source(&mut self)->Option<crate::preview_store::WorkingSource>{
        self.recovered_source.take()
    }
    pub fn take_restored(&mut self)->bool{
        std::mem::take(&mut self.restored)
    }
    pub fn dirty(&self)->bool{
        self.loaded && changed(settings(&self.source),&self.draft)
    }
    pub fn busy(&self)->bool{
        self.loading.pending()||self.saving.is_some()||
            self.folder_picker.is_some()||self.data_request.is_some()||self.restore_pending()
    }
    pub fn read_only(&self)->bool {
        self.loading.required() || self.source.get("readOnly").and_then(Value::as_bool).unwrap_or(true)
    }
    fn data_available(&self)->bool {
        self.source.get("dataAvailable").and_then(Value::as_bool)
            .unwrap_or(false)
    }
    pub fn discard(&mut self){
        self.draft=settings(&self.source).clone();
        self.error=None;
        self.requested_tab=None;
        self.switch_after_save=false;
    }
    fn data_action(
        &mut self,operation:&str,filename:Option<String>,
        gateway:Arc<dyn BandoGateway>,ctx:Context
    ){
        if self.data_request.is_some(){return;}
        crate::floating_notice::dispatch_pointer(&ctx,"settings.action");
        let (tx,rx)=mpsc::channel();
        self.data_request=Some((operation.to_owned(),rx));
        self.error=None;
        let operation=operation.to_owned();
        thread::spawn(move||{
            let result=gateway.settings_data(&operation,filename.as_deref());
            let _=tx.send(result);
            ctx.request_repaint();
        });
    }
    fn reload(&mut self,gateway:Arc<dyn BandoGateway>,ctx:Context){
        // Keep the previous view until the requested reload is verified.
        self.loading.submit_required(ctx,move||gateway.load_settings());
    }
    pub fn poll(&mut self,ctx:&Context,gateway:Arc<dyn BandoGateway>){
        if let Some(outcome)=self.draft_recovery_pending.as_ref().map(|rx|rx.try_recv()){
            let result=match outcome{
                Ok(result)=>Some(result),
                Err(mpsc::TryRecvError::Disconnected)=>Some(Err("발주서 복구 작업이 중단되었습니다.".into())),
                Err(mpsc::TryRecvError::Empty)=>None,
            };
            if let Some(result)=result{
                self.draft_recovery_pending=None;
                self.restore_target=None;
                match result{
                    Ok(recovered)=>{
                        self.notice=Some(format!("발주서 복구 {}건, 복구 제외 {}건",recovered.added,recovered.excluded));
                        self.recovered_source=Some(recovered.source);
                        self.error=None;
                    }
                    Err(error)=>self.error=Some(error),
                }
            }
        }
        match self.loading.poll(){
            Some(Ok(state))=>{
                self.draft=settings(&state).clone();
                self.source=state;
                self.loading.verified();
                self.loaded=true;self.error=None;
                self.apply_scale(ctx);
            }
            Some(Err(error))=>{self.error=Some(error);self.loaded=true;}
            None=>{}
        }
        if let Some((kind,rx))=self.saving.as_ref(){
            match rx.try_recv(){
                Ok(Ok(state))=>{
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
                    self.notice=Some("설정을 저장했습니다.".into());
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
        if let Some((action,receiver))=self.data_request.as_ref(){
            match receiver.try_recv(){
                Ok(Ok(payload))=>{
                    let kind=action.clone();
                    self.data_request=None;
                    match kind.as_str(){
                        "archive"=>{
                            self.archive=payload.as_array().cloned();self.archive_cache.invalidate();
                            self.archive_query.clear();
                            self.archive_open=true;
                        }
                        "backups"=>{
                            self.backups=payload.as_array().cloned()
                                .unwrap_or_default().iter()
                                .filter_map(Value::as_str).map(str::to_owned).collect();
                        }
                        "preview-backups"=>{
                            self.preview_backups=payload.as_array().cloned()
                                .unwrap_or_default().iter()
                                .filter_map(Value::as_str).map(str::to_owned).collect();
                        }
                        "backup"|"preview-backup"=>{
                            self.notice=Some(format!(
                                "백업 완료: {}",payload.as_str().unwrap_or("")
                            ));
                            self.backup_refresh_after_create=Some(
                                if kind=="preview-backup"{"preview-backups"}else{"backups"}
                            );
                        }
                        "preview-recover-records"=>{
                            self.restore_target=None;
                            self.notice=Some(format!("기록 복구 완료: OCR {}건, 접수 정정 {}건, 이미지 접수 {}건",
                                payload["ocr"].as_u64().unwrap_or(0),
                                payload["audit"].as_u64().unwrap_or(0),
                                payload["receipts"].as_u64().unwrap_or(0)));
                        }
                        "restore"=>{
                            self.restore_target=None;
                            self.notice=Some(
                                "백업을 복구했습니다. 주문 내역을 다시 확인하세요.".into()
                            );
                            self.restored=true;
                            self.archive=None;self.archive_cache.invalidate();self.backups.clear();
                            self.reload(Arc::clone(&gateway),ctx.clone());
                        }
                        _=>{}
                    }
                }
                Ok(Err(error))=>{
                    if matches!(action.as_str(),"restore"|"preview-recover-records"){self.restore_target=None;}
                    self.data_request=None;
                    self.error=Some(error);
                }
                Err(mpsc::TryRecvError::Disconnected)=>{
                    if matches!(action.as_str(),"restore"|"preview-recover-records"){self.restore_target=None;}
                    self.data_request=None;
                    self.error=Some("데이터 관리 연결이 중단되었습니다.".into());
                }
                Err(mpsc::TryRecvError::Empty)=>{}
            }
        }
        if self.data_request.is_none(){
            if let Some(operation)=self.backup_refresh_after_create.take(){
                self.data_action(operation,None,Arc::clone(&gateway),ctx.clone());
            }
        }
        if let Some((key,rx))=self.folder_picker.as_ref(){
            match rx.try_recv(){
                Ok(Ok(selected))=>{
                    if let Some(path)=selected{
                        self.draft[key]=json!(path);
                        if let Some(paused_key)=paused_directory_key(key){
                            self.draft[paused_key]=json!("");
                        }
                    }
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
        match crate::popup::show_save_confirmation(
            ctx,area,"settings-tab-unsaved","저장하지 않은 변경사항",
            "현재 탭에서 수정한 설정이 있습니다. 변경사항을 저장할까요?",
            "저장하고 이동",!self.busy(),!self.busy()&&!self.read_only()
        ){
            crate::popup::ChangeDecision::Cancel=>self.requested_tab=None,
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
        self.poll(ui.ctx(),Arc::clone(&gateway));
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
        let selected_tab=crate::ui_layout::management_top_content(ui,|top|
            crate::button::management_tabs(top,&[
                ("기본 설정",self.tab==SettingsTab::Basic,true),
                ("파일 관리",self.tab==SettingsTab::Files,true),
                ("데이터 관리",self.tab==SettingsTab::Data,true),
                ("시스템",self.tab==SettingsTab::System,true),
            ])
        );
        if let Some(tab)=selected_tab {
            self.request_tab(SettingsTab::ALL[tab]);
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
            let has_save=self.tab==SettingsTab::Files;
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
                        SettingsTab::Files=>self.show_files(scroll,editable),
                        SettingsTab::Data=>self.show_data(
                            scroll,Arc::clone(&gateway)
                        ),
                        SettingsTab::System=>self.show_system(scroll),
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
                self.show_basic_body(body,editable,Arc::clone(&gateway),body_height);
            });
        self.save_bar(ui,gateway);
    }
    fn show_basic_body(&mut self,ui:&mut Ui,editable:bool,gateway:Arc<dyn BandoGateway>,body_height:f32){
        let available_width=ui.available_width();
        // Keep the existing compact settings pane width; it now sits on the right.
        if let Some((right_width,left_width))=crate::card::fixed_and_remaining_columns(
            available_width,theme::SETTINGS_BASIC_LEFT_PANE_WIDTH,theme::SPACE_12,
            account_table_min_width()
        ){
            ui.horizontal(|row|{
                crate::ui_layout::apply_spacing_role(row,crate::ui_layout::SpacingRole::FormColumns);
                row.vertical(|left|{
                    left.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::Fixed,left_width);
                    self.show_accounts(left,editable,body_height);
                });
                row.vertical(|right|{
                    right.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::Fixed,right_width);
                    self.show_work_settings(right,editable,Arc::clone(&gateway));
                    right.add_space(theme::SPACE_12);
                    self.show_sender_settings(right,editable);
                });
            });
        }else{
            self.show_accounts(ui,editable,body_height);
            ui.add_space(theme::SPACE_12);
            self.show_work_settings(ui,editable,Arc::clone(&gateway));
            ui.add_space(theme::SPACE_12);
            self.show_sender_settings(ui,editable);
        }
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
                    edit_input_width(content,&mut self.draft,"operatorName","작업자 이름",theme::SETTINGS_OPERATOR_FIELD_WIDTH);
                });
            });
        });
    }
    fn show_sender_settings(&mut self,ui:&mut Ui,editable:bool){
        crate::card::measured_management_section_card(ui,|card|{
            let width=card.available_width();
            card.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::FillAvailable,width);
            card.add_enabled_ui(editable,|form|{
                section(form,"반도스탠드 정보",|content|{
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
                });
            });
        });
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
    fn show_accounts(&mut self,ui:&mut Ui,editable:bool,card_budget:f32){
        crate::card::measured_management_section_card(ui,|card|{
            card.add_enabled_ui(editable,|form|{
                crate::popup::modal_form_row_spacing(form);
                form.horizontal(|header|{
                    crate::settings_help::heading(header,"입금 계좌");
                    header.with_layout(Layout::right_to_left(Align::Center),|actions|{
                        if crate::button::action(
                            actions,"＋ 계좌 추가",ButtonRole::Standard,true
                        ).clicked(){
                            let mut accounts=self.draft.get("accounts")
                                .and_then(Value::as_array).cloned().unwrap_or_default();
                            accounts.push(json!({
                                "id":settings_store::new_account_id(),
                                "bank":"","number":"","holder":""
                            }));
                            self.draft["accounts"]=json!(accounts);
                        }
                    });
                });
                crate::ui_primitives::section_divider(form);
                let picker_width=theme::SETTINGS_ACCOUNT_PICKER_MAX_WIDTH+
                    theme::MODAL_FORM_WIDE_LABEL_WIDTH+theme::SPACE_8;
                let wide_recommendations=form.available_width()>=2.0*picker_width+theme::SPACE_12;
                let count=self.draft.get("accounts").and_then(Value::as_array).map_or(0,Vec::len);
                let visible=account_visible_rows(count,card_budget,wide_recommendations);
                crate::ui_layout::apply_spacing_role(form,crate::ui_layout::SpacingRole::AccountFields);
                self.show_account_rows(form,visible);
                crate::ui_primitives::section_divider(form);
                let recommendations=[
                    ("BANDOSTAND","반도스탠드 추천 계좌"),
                    ("BANDOMALL","반도몰 추천 계좌")
                ];
                if wide_recommendations{
                    form.horizontal(|row|{
                        crate::ui_layout::apply_spacing_role(row,crate::ui_layout::SpacingRole::FormColumns);
                        for (key,label) in recommendations{
                            row.vertical(|col|{
                                col.apply_shared_width(crate::ui_layout::geometry::CardWidthPolicy::Fixed,picker_width);
                                recommendation_picker(col,&mut self.draft,key,label);
                            });
                        }
                    });
                }else{
                    for (key,label) in recommendations{
                        recommendation_picker(form,&mut self.draft,key,label);
                    }
                }
            });
        });
    }
    /// One account per compact registry row. The common table owns the
    /// header, row height, clipping and both scroll axes.
    fn show_account_rows(&mut self,ui:&mut Ui,visible:usize){
        let mut accounts=self.draft.get("accounts")
            .and_then(Value::as_array).cloned().unwrap_or_default();
        let mut delete=None;
        let count=accounts.len();
        let _account_viewport=crate::table::registry_table_min_rows(
            ui,"settings-bank-account-list",["은행명","계좌번호","예금주",""],
            crate::table::RegistryColumns::balanced_text(account_table_columns(),3),
            visible,count,|_|false,|row,cells,index,_|{
                let account=&mut accounts[index];
                let id=field(account,"id");
                for (column,key) in ["bank","number","holder"].into_iter().enumerate(){
                    let cell=cells[column];
                    let edit_rect=cell.shrink2(Vec2::new(theme::SPACE_2,
                        (cell.height()-theme::INPUT_HEIGHT).max(0.0)/2.0));
                    let mut current=field(account,key);
                    let clip=row.clip_rect().intersect(cell);
                    let enabled=row.is_enabled();
                    let response=crate::table::control_cell(row,(&id,key),edit_rect,clip,
                        Layout::left_to_right(Align::Center),enabled,true,|editor|{
                            crate::input::flexible_text_field(editor,&mut current,edit_rect.width(),"")
                        });
                    if response.changed(){account[key]=json!(current);}
                }
                crate::table::registry_actions(row,cells[3],|actions|{
                    if crate::button::action(actions,"계좌 삭제",ButtonRole::Danger,true).clicked(){
                        delete=Some(index);
                    }
                });
            });
        #[cfg(test)]
        crate::ui_test_support::record("account viewport",_account_viewport);
        if let Some(index)=delete{
            let id=field(&accounts[index],"id");
            let used=self.source.get("usedAccounts")
                .and_then(Value::as_array)
                .is_some_and(|ids|ids.iter().any(|v|v.as_str()==Some(id.as_str())));
            if used{
                self.error=Some(
                    "이 계좌를 사용하는 거래처가 있습니다. 거래처 설정을 변경한 후 삭제하세요.".into()
                );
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
                let paused=paused_directory_key(key).map(|key|field(&self.draft,key)).unwrap_or_default();
                let is_paused=value.is_empty()&&!paused.is_empty();
                let paused_display=format!("수신 중지: {paused}");
                let displayed=if is_paused{paused_display.as_str()}
                    else if value.is_empty(){*empty}else{value.as_str()};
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
                    }else if index>0 && (!value.is_empty()||is_paused){
                        if crate::button::action(buttons,
                            if is_paused{"자동 수신 재개"}else{"자동 수신 중지"},
                            ButtonRole::Quiet,editable&&self.folder_picker.is_none()).clicked(){
                            toggle_auto_receive(&mut self.draft,key);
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
            });
        }
    }
    fn save_bar(&mut self,ui:&mut Ui,gateway:Arc<dyn BandoGateway>){
        ui.add_space(theme::SPACE_8);
        ui.horizontal(|bar|{
            bar.with_layout(Layout::right_to_left(Align::Center),|actions|{
                let response=crate::button::action(
                    actions,"설정 저장",
                    ButtonRole::Primary,!self.read_only()&&!self.busy()
                );
                if response.clicked(){
                    self.save(gateway.clone(),actions.ctx().clone());
                }

            });
        });
    }
    fn show_data(&mut self,ui:&mut Ui,gateway:Arc<dyn BandoGateway>){
        let business=self.source.get("mode").and_then(Value::as_str)==Some("business");
        let reading=self.data_request.is_some()||self.loading.pending();
        card(ui,"접수 원문 감사 보관함",|panel|{
            panel.with_layout(Layout::right_to_left(Align::Center),|actions|{
                if crate::button::action(actions,
                    "감사 기록 열기",ButtonRole::Standard,
                    business&&self.data_available()&&!reading
                ).clicked(){
                    self.data_action("archive",None,Arc::clone(&gateway),actions.ctx().clone());
                }
            });
        });
        ui.add_space(theme::SPACE_12);
        for (preview,title,backup_action,list_action) in [
            (false,"데이터 백업 및 복구","backup","backups"),
            (true,"접수·학습 데이터 백업 및 복구","preview-backup","preview-backups"),
        ]{
        if preview{ui.add_space(theme::SPACE_12);}
        card(ui,title,|panel|{
            panel.with_layout(Layout::right_to_left(Align::Center).with_main_wrap(true),|actions|{
                if crate::button::action(actions,"지금 백업",ButtonRole::Standard,
                    business&&self.data_available()&&!self.read_only()&&!reading).clicked(){
                    self.data_action(
                        backup_action,None,Arc::clone(&gateway),actions.ctx().clone()
                    );
                }
                if crate::button::action(actions,"백업 목록",ButtonRole::Standard,
                    business&&self.data_available()&&!reading).clicked(){
                    self.data_action(
                        list_action,None,Arc::clone(&gateway),actions.ctx().clone()
                    );
                }
            });
            let restore_allowed=business&&self.data_available()&&!self.read_only()&&!reading;
            let mut chosen_backup=None;
            let backups=if preview{&self.preview_backups}else{&self.backups};
            if !backups.is_empty(){
                crate::ui_primitives::section_divider(panel);
                let count=backups.len();
                crate::table::registry_table(panel,if preview{"settings-preview-backup-list"}else{"settings-backup-list"},
                    ["백업 파일","보관 규정",""],
                    [theme::CATALOG_SEARCH_WIDTH/2.0,theme::SETTINGS_ACCOUNT_PICKER_MAX_WIDTH,
                        theme::MANAGEMENT_TOOLBAR_ACTIONS_WIDTH/1.5],
                    count.min(6) as f32*theme::MANAGEMENT_COMPACT_ROW_HEIGHT,
                    count,|_|false,|row,cells,index,_|{
                        let filename=&backups[index];
                        let name=std::path::Path::new(filename).file_name()
                            .and_then(|p|p.to_str()).unwrap_or(filename);
                        let policy=if name.starts_with("monthly-"){
                            "월간 최초 자동 백업 (영구 보관)"
                        }else if name.starts_with("auto-"){
                            "일반 자동 백업 (30일 보관)"
                        }else if name.starts_with("pre-restore-"){
                            "복원 직전 안전 백업 (영구 보관)"
                        }else if name.starts_with("manual-"){
                            "수동 백업 (영구 보관)"
                        }else{
                            "기존 백업 (자동 삭제 안 함)"
                        };
                        crate::table::registry_cell(row,cells[0],name,
                            typography::ManagementTableCellRole::Text,false,(index,"backup-name"));
                        crate::table::registry_cell(row,cells[1],policy,
                            typography::ManagementTableCellRole::Muted,false,(index,"backup-policy"));
                        crate::table::registry_actions(row,cells[2],|actions|{
                            if crate::button::action(actions,if preview{"복구"}else{"이 백업으로 복구"},
                                ButtonRole::Standard,restore_allowed).clicked(){
                                chosen_backup=Some(filename.clone());
                            }
                        });
                    });
            }
            if let Some(filename)=chosen_backup{self.restore_target=Some((filename,preview));}
        });
        }
        // A help-only card has no usable content while contextual help is
        // suspended. Keep its entry ready for the approved help review.
        if crate::settings_help::HELP_ICONS_ENABLED{
            ui.add_space(theme::SPACE_12);
            card(ui,"업무 데이터 저장",|_panel|{});
        }
    }
    pub fn has_data_modal(&self)->bool{
        self.archive_open||self.restore_target.is_some()||self.reload_confirmation
    }
    pub fn show_data_modals(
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
        if self.archive_open{
            crate::popup::modal_backdrop(ctx,"settings-audit-backdrop",false);
            crate::popup::modal_window(ctx,
                "접수 원문 감사 보관함","settings-audit-records",area
            ).default_width(theme::MODAL_DEFAULT_MAX_WIDTH.min(area.width())).show(ctx,|ui|{

                crate::popup::modal_flow_workspace(ui,|workspace|{
                    if workspace.header("접수 원문 감사 보관함","닫기",true
                    ){self.archive_open=false;}
                    workspace.body_region(|ui|{
                        crate::scrollbar::apply_management_scroll_role(ui,crate::scrollbar::ManagementScrollRole::Standard);
                        let search_width=ui.available_width();
                        crate::input::management_search_field(
                            ui,&mut self.archive_query,search_width,
                            "원문 / 담당자 / 주문 ID 검색"
                        );
                        let needle=self.archive_query.trim().to_lowercase();
                        let indices=self.archive_cache.get(needle.clone(),||{
                            self.archive.as_ref().into_iter().flatten().enumerate()
                                .filter(|(_,row)|needle.is_empty()||row.to_string().to_lowercase().contains(&needle))
                                .map(|(i,_)|i).collect()
                        });
                        let matches=indices.iter().filter_map(|&i|self.archive.as_ref().and_then(|rows|rows.get(i))).collect::<Vec<_>>();
                        ui.label(typography::caption(&format!("{}건 조회",matches.len())));
                        let results_height=crate::popup::modal_list_max_height(
                            ui,area.height(),area.height()*0.62,false
                        );
                        crate::scrollbar::scroll_area(crate::scrollbar::ScrollAxes::Vertical).id_salt("settings-audit-records-scroll")
                            .max_height(results_height)
                            .show(ui,|entries|{
                                for row in matches{
                                    let id=field(row,"id");
                                    let order_id=field(row,"orderId");
                                    let record=&row["record"];
                                    let at=field(record,"at");
                                    let actor=record.get("actor").and_then(Value::as_str)
                                        .filter(|v|!v.is_empty()).unwrap_or("담당자 미확인");
                                    let correction=id.starts_with("correction:")||
                                        id.starts_with("legacy-correction:");
                                    let unverified=record.get("verified")==Some(&Value::Bool(false));
                                    let title=format!(
                                        "{} / {} / {} / {}{}",
                                        order_id,at,actor,
                                        if correction{"원문 정정"}else{"최초 접수"},
                                        if unverified{" (과거 자료 / 독립 감사 미확인)"}else{""}
                                    );
                                    crate::button::collapsing_header(title)
                                        .show(entries,|detail|{
                                        if correction{
                                            detail.label(typography::field_label(
                                                "정정 전 작업용 원문"
                                            ));
                                            detail.add(egui::Label::new(typography::body(
                                                &field(record,"before")
                                            )).selectable(true));
                                            detail.label(typography::field_label(
                                                "정정 후 작업용 원문"
                                            ));
                                            detail.add(egui::Label::new(typography::body(
                                                &field(record,"after")
                                            )).selectable(true));
                                            detail.label(typography::caption(&format!(
                                                "정정 사유: {}",
                                                record.get("reason").and_then(Value::as_str)
                                                    .filter(|v|!v.is_empty())
                                                    .unwrap_or("과거 기록 / 사유 미확인")
                                            )));
                                        }else{
                                            detail.label(typography::field_label(
                                                "최초 접수 원문"
                                            ));
                                            detail.add(egui::Label::new(typography::body(
                                                &field(record,"original")
                                            )).selectable(true));
                                        }
                                    });
                                }
                            });
                    });
                });
            });
        }
        if let Some((filename,preview))=self.restore_target.clone(){
            crate::popup::modal_backdrop(ctx,"settings-restore-backdrop",false);
            crate::popup::show_decision_window(ctx,"데이터 복구 확인","settings-restore-confirm",area,|ui|{
                crate::popup::decision_workspace(ui,|decision|{
                    if decision.header("데이터 복구 확인","취소",!self.busy()
                    ){self.restore_target=None;}
                    decision.body(|ui|{
                        ui.label(typography::body(
                            if self.restore_pending(){
                                "데이터를 복구하고 있습니다. 복구가 완료되면 업무를 다시 시작합니다."
                            }else if preview{
                                "기록 복구: 누락된 OCR 학습, 접수 정정, 이미지 접수 기록을 추가합니다.\n\n발주서 복구: 백업에만 남아 있는 미확정 발주서를 복구합니다. 이전에 삭제한 발주서도 나타날 수 있으며 금액은 다시 확인해야 합니다.\n\n현재 발주서와 운영 주문은 그대로 유지됩니다."
                            }else{
                                "선택한 백업 시점으로 업무 데이터를 복구할까요?\n\n현재 데이터는 자동으로 백업되며, 주문내역과 변경 기록도 해당 시점으로 돌아갑니다.\n\n접수·학습 DB, 실제 이미지 파일과 현재 이미지 이동 기록은 되돌리지 않습니다. 복원 후 발주 이미지와 주문 상태를 확인하세요."
                            }
                        ));
                    });
                    decision.actions(|actions|{
                        let enabled=self.data_available()&&!self.read_only()&&!self.busy();
                        if preview && crate::button::action(actions,"발주서 복구",ButtonRole::Standard,enabled).clicked(){
                            self.draft_recovery_request=Some(filename.clone());
                            ctx.request_repaint();
                        }
                        if crate::button::action(actions,if preview{"기록 복구"}else{"이 백업으로 복구"},
                            if preview{ButtonRole::Standard}else{ButtonRole::Danger},
                            enabled&&!self.restore_pending()).clicked(){
                            self.data_action(
                                if preview{"preview-recover-records"}else{"restore"},Some(filename),
                                Arc::clone(&gateway),ctx.clone()
                            );
                        }
                    });
                });
            });
        }
    }
    fn show_system(&mut self,ui:&mut Ui){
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
    fn automatic_receive_pause_survives_save_and_resumes_the_same_folder(){
        for key in ["factoryReplyDirectory","orderImageInboxDirectory"]{
            let paused_key=paused_directory_key(key).unwrap();
            let mut saved=json!({});
            saved[key]=json!("C:/inbox");
            let mut draft=saved.clone();
            toggle_auto_receive(&mut draft,key);
            assert_eq!(draft[key],"");
            assert_eq!(draft[paused_key],"C:/inbox");
            let (changes,expected)=diff(&saved,&draft,false);
            assert_eq!(changes.as_object().unwrap().len(),2);
            let paused=bando_data_access::apply_settings_changes(
                json!({"settings":saved}),false,&changes,&expected).unwrap();
            let mut resumed=paused["settings"].clone();
            toggle_auto_receive(&mut resumed,key);
            let (changes,expected)=diff(&paused["settings"],&resumed,false);
            let state=bando_data_access::apply_settings_changes(
                paused,false,&changes,&expected).unwrap();
            assert_eq!(state["settings"][key],"C:/inbox");
            assert_eq!(state["settings"][paused_key],"");
        }
    }

    #[test]
    fn settings_account_row_budget_tracks_shared_geometry(){
        assert_eq!(account_visible_rows(0,700.0,false),1);
        assert_eq!(account_visible_rows(100,1.0,false),1);
        assert_eq!(account_visible_rows(100,10000.0,true),6);
        assert_eq!(account_visible_rows(2,10000.0,false),2);
        assert!(account_visible_rows(100,420.0,true)>=account_visible_rows(100,420.0,false));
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
                            ("데이터 관리",false,true),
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
