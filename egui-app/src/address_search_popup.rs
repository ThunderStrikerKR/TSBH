//! Shared, explicitly invoked address chooser. Owns only temporary UI state.
//! The caller retains the edit draft and must validate the selection before
//! applying it. The shared chooser never saves a business record.
use crate::{button,highlight,input,overlay,popup,theme,typography,ui_layout};
use crate::latest_job::LatestJob;
use crate::address_search::{self,Candidate,SearchResult,PAGE};
use crate::ui_layout::geometry::SharedAllocationExt as _;
use eframe::egui::{self,Align,Context,Id,Layout,Rect,Sense,Ui,Vec2};
use serde_json::Value;
use std::time::{Duration,Instant};

const WINDOW:&str="shared-address-search";
const DEBOUNCE:Duration=Duration::from_millis(150);
const PREFERRED_HEIGHT:f32=620.0;
const DETAIL_PREFERRED_HEIGHT:f32=300.0;
const DETAIL_INPUT_MIN_WIDTH:f32=220.0;
const SEARCH_BUTTON_WIDTH:f32=96.0;
const POSTCODE_WIDTH:f32=76.0;
const HINT:&str="도로명, 지번, 건물명, 우편번호 검색";

pub(crate) enum Choice{Cancelled,Selected(Value)}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Request{First,More,Verify}
enum Answer{Search(SearchResult),MoreConfirmed,Verified(Value)}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
enum AddressForm{Road,Lot,Related}
impl AddressForm{
    fn code(self)->&'static str{
        match self{Self::Road=>"ROAD",Self::Lot=>"LOT",Self::Related=>"RELATED"}
    }
    fn label(self)->&'static str{
        match self{Self::Road=>"도로명",Self::Lot=>"지번",Self::Related=>"일치 지번"}
    }
    fn address(self,item:&Candidate)->Option<&str>{
        let value=match self{
            Self::Road=>item.road.as_str(),
            Self::Lot=>item.jibun.as_str(),
            Self::Related if item.related!=item.jibun=>item.related.as_str(),
            Self::Related=>return None,
        };
        (!value.is_empty()).then_some(value)
    }
}
fn available_forms(item:&Candidate)->impl Iterator<Item=AddressForm>+'_{
    [AddressForm::Road,AddressForm::Lot,AddressForm::Related].into_iter()
        .filter(move |form|form.address(item).is_some())
}
type ResultTarget=(usize,AddressForm);

pub(crate) struct AddressSearchPopup{
    query:String,
    original:String,
    original_detail:Option<String>,
    original_base:Option<String>,
    form:AddressForm,
    cursor:Option<ResultTarget>,
    detail_open:bool,
    focus_detail:bool,
    query_detail:String,
    detail_pending:bool,
    verified:Option<Value>,
    job:LatestJob<Answer>,
    request:Option<Request>,
    due:Option<Instant>,
    items:Vec<(u8,Candidate)>,
    visible_count:usize,
    selected:Option<usize>,
    data_date:String,
    archive_chain:String,
    detail_address:String,
    refine:bool,
    error:Option<String>,
    focus_search:bool,
    composing:bool,
    scroll_selected:bool,
    list_epoch:u64,
}
fn field<'a>(value:&'a Value,key:&str)->&'a str{value[key].as_str().unwrap_or("")}
fn result_id(epoch:u64,target:ResultTarget)->Id{Id::new((WINDOW,"result",epoch,target))}
impl AddressSearchPopup{
    /// For split forms, detail is Some (including an empty detail).
    /// For a combined address, only bound evidence may identify old detail.
    pub(crate) fn new(initial:&str,detail:Option<&str>,official:&Value)->Self{
        let base=if detail.is_some(){Some(initial.to_owned())}else if
            field(official,"verifiedAddress")==initial&&!field(official,"matchedAddress").is_empty(){
            Some(field(official,"matchedAddress").to_owned())
        }else{None};
        let old_detail=detail.map(str::to_owned).or_else(||base.as_ref().map(|_|field(official,"detailAddress").to_owned()));
        Self{query:base.clone().unwrap_or_else(||initial.to_owned()),original:initial.to_owned(),original_detail:old_detail,
            original_base:base,form:AddressForm::Road,cursor:None,detail_open:false,focus_detail:false,
            query_detail:String::new(),detail_pending:false,verified:None,
            job:LatestJob::default(),request:None,
            due:(!initial.trim().is_empty()).then(Instant::now),items:Vec::new(),
            visible_count:0,selected:None,data_date:String::new(),archive_chain:String::new(),
            detail_address:String::new(),refine:false,error:None,
            focus_search:true,composing:false,scroll_selected:false,list_epoch:0}
    }
    fn reset_results(&mut self){
        self.job.invalidate();
        self.request=None;self.due=None;self.items=Vec::new();self.visible_count=0;self.selected=None;
        self.data_date.clear();self.archive_chain.clear();self.query_detail.clear();self.detail_address.clear();
        self.refine=false;self.detail_pending=false;self.error=None;self.scroll_selected=false;
        self.form=AddressForm::Road;self.cursor=None;self.detail_open=false;self.focus_detail=false;self.verified=None;
        self.list_epoch=self.list_epoch.wrapping_add(1);
    }
    fn changed(&mut self){
        self.reset_results();
        if !self.query.trim().is_empty(){self.due=Some(Instant::now()+DEBOUNCE);}
    }
    fn search_now(&mut self,ctx:&Context){
        if self.selection_locked()||self.query.trim().is_empty()||self.job.pending(){return}
        self.reset_results();
        self.submit(ctx);
    }
    fn submit(&mut self,ctx:&Context){
        let query=self.query.clone();
        self.request=Some(Request::First);
        self.error=None;
        self.job.submit(ctx.clone(),move||address_search::search(&query).map(Answer::Search));
    }
    fn more(&mut self,ctx:&Context){
        if self.selection_locked()||self.job.pending()||self.due.is_some()||self.visible_count>=self.items.len(){return}
        let date=self.data_date.clone();
        let chain=self.archive_chain.clone();
        self.request=Some(Request::More);
        self.error=None;
        self.job.submit(ctx.clone(),move||address_search::confirm_search_snapshot(&date,&chain)
            .map(|_|Answer::MoreConfirmed));
    }
    fn poll(&mut self){
        let Some(answer)=self.job.poll()else{return};
        let Some(request)=self.request.take()else{return};
        match (request,answer){
            (_,Err(error))=>{
                self.reset_results();self.error=Some(error);self.focus_search=true;
            }
            (Request::Verify,Ok(Answer::Verified(result)))=>{self.verified=Some(result);}
            (Request::First,Ok(Answer::Search(result)))=>{
                self.data_date=result.data_date;
                self.archive_chain=result.archive_chain;
                self.query_detail=result.detail_address;
                self.detail_pending=result.detail_pending;
                self.items=result.rows;
                self.visible_count=PAGE.min(self.items.len());
                self.refine=result.refine;
            }
            (Request::More,Ok(Answer::MoreConfirmed))=>{
                self.visible_count=(self.visible_count+PAGE).min(self.items.len());
            }
            _=>{
                self.reset_results();self.focus_search=true;
                self.error=Some("주소 검색 결과를 확인하지 못했습니다.".into());
            }
        }
    }
    fn tick(&mut self,ctx:&Context,ime_guard:bool){
        if let Some(due)=self.due{
            if ime_guard{return}
            let now=Instant::now();
            if now>=due{
                self.due=None;self.submit(ctx);
            }else{ctx.request_repaint_after(due.saturating_duration_since(now));}
        }
    }
    fn status(&self)->String{
        if let Some(error)=&self.error{return error.clone()}
        if self.job.pending(){
            return if self.request==Some(Request::Verify){"선택 주소 확인 중…".into()}
                else if self.request==Some(Request::More){format!("{}건 표시 / 추가 표시 확인 중…",self.visible_count)}
                else{"주소 검색 중…".into()}
        }
        if self.due.is_some(){return "주소 검색 중…".into()}
        if self.data_date.is_empty(){return "도로명, 지번, 건물명 또는 우편번호를 입력하세요.".into()}
        if self.detail_pending{
            return if self.items.is_empty(){"기본주소와 상세주소를 확인하고 다시 검색하세요.".into()}
                else if self.detail_address.trim().is_empty(){
                    format!("{}건 표시 / 상세주소 직접 입력 또는 검색어 수정",self.visible_count)
                }else{format!("{}건 표시 / 입력한 상세주소 확인",self.visible_count)}
        }
        if self.refine{
            return if self.items.is_empty(){"지역명이나 건물번호를 추가해 주세요.".into()}
                else{format!("{}건 표시 / 검색 범위를 좁히면 더 정확하게 찾을 수 있습니다.",self.visible_count)}
        }
        if self.items.is_empty(){return "검색 결과가 없습니다.".into()}
        format!("{}건 표시",self.visible_count)
    }
    // A known original suffix is only an initial value for the same
    // official address. Never infer a detail from an unrelated address.
    fn initial_detail(&self,item:&Candidate)->String{
        if self.detail_pending{return String::new()}
        if !self.query_detail.is_empty(){return self.query_detail.clone();}
        let bases=[item.road.as_str(),item.jibun.as_str(),item.related.as_str()];
        if let Some(base)=self.original_base.as_ref(){
            if !base.is_empty()&&bases.contains(&base.as_str()){
                return self.original_detail.clone().unwrap_or_default();
            }
            return String::new();
        }
        if self.query.trim()!=self.original.trim(){return String::new()}
        bases.into_iter().filter(|base|!base.is_empty())
            .filter_map(|base|self.original.strip_prefix(base)
                .filter(|tail|tail.is_empty()||tail.starts_with(char::is_whitespace))
                .map(|tail|(base.len(),tail)))
            .max_by_key(|(len,_)|*len)
            .map(|(_,tail)|tail.trim().to_owned()).unwrap_or_default()
    }
    fn selection_locked(&self)->bool{
        self.request==Some(Request::Verify)||self.verified.is_some()
    }
    fn results_ready(&self)->bool{
        self.due.is_none()&&!self.job.pending()&&self.error.is_none()
            &&!self.data_date.is_empty()&&!self.selection_locked()
    }
    fn selectable(&self)->bool{
        self.detail_open&&self.results_ready()
            &&self.selected.filter(|&i|i<self.visible_count).and_then(|i|self.items.get(i))
                .is_some_and(|(_,item)|self.form.address(item).is_some())
            &&(!self.detail_pending||!self.detail_address.trim().is_empty())
    }
    fn choose(&mut self,ctx:&Context){
        if !self.selectable(){return}
        let Some((score,item))=self.selected.and_then(|i|self.items.get(i))else{return};
        let candidate=item.json(*score);
        let detail=self.detail_address.clone();
        let date=self.data_date.clone();let chain=self.archive_chain.clone();let form=self.form.code();
        self.request=Some(Request::Verify);
        self.job.submit(ctx.clone(),move||address_search::verify_selection(&candidate,&date,&chain,form,&detail).map(Answer::Verified));
    }
    fn choices(&self)->impl Iterator<Item=ResultTarget>+'_{
        self.items.iter().take(self.visible_count).enumerate()
            .flat_map(|(index,(_,item))|available_forms(item).map(move |form|(index,form)))
    }
    fn select(&mut self,target:ResultTarget){
        let (index,form)=target;
        if !self.results_ready()||index>=self.visible_count{return}
        let Some((_,item))=self.items.get(index)else{return};
        if form.address(item).is_none(){return}
        if self.selected!=Some(index){
            self.detail_address=if self.selected.is_none(){self.initial_detail(item)}else{String::new()};
        }
        self.form=form;
        self.selected=Some(index);
        self.cursor=Some(target);
        self.detail_open=true;self.focus_detail=true;self.focus_search=false;
        self.scroll_selected=false;
    }
    fn back_to_search(&mut self){
        if self.selection_locked(){return}
        // Keep query, candidates, epoch, selected draft and native scroll ID.
        self.detail_open=false;self.focus_detail=false;self.focus_search=true;
        self.scroll_selected=false;
    }
    fn detail_controls(&mut self,ui:&mut Ui,detail_id:Id,ime_guard:bool)->bool{
        let Some((_,item))=self.selected.and_then(|i|self.items.get(i))else{return false};
        let Some(base)=self.form.address(item)else{return false};
        let width=ui.available_width().max(1.0);
        let editable=!self.selection_locked();
        let ink=theme::text_ink(theme::TextRole::Value,theme::TextState::Normal);
        let metadata=theme::text_ink(theme::TextRole::Metadata,theme::TextState::Normal);
        let postcode=if item.postcode.is_empty(){"미등록"}else{item.postcode.as_str()};
        let status=if self.selection_locked(){format!("{postcode} / 선택 주소 확인 중…")}else{postcode.to_owned()};
        let building=item.building.as_str();
        let mut back=false;
        ui_layout::fixed_row(ui,Vec2::new(width,theme::ACTION_STANDARD_HEIGHT),
            Layout::left_to_right(Align::Center),|row|{
                row.spacing_mut().item_spacing.x=0.0;
                let button_width=SEARCH_BUTTON_WIDTH.min((width/3.0).max(1.0));
                let text_width=(width-button_width-theme::SPACE_8).max(1.0);
                ui_layout::fixed_status_slot(row,text_width,theme::ACTION_STANDARD_HEIGHT,
                    Some(&status),Some(&status),metadata);
                row.add_space(theme::SPACE_8);
                back=button::action_with_min_width(row,"다시 검색",theme::ButtonRole::Standard,
                    editable&&!ime_guard,button_width).clicked();
            });
        ui.add_space(theme::SPACE_8);
        let base_galley=ui.painter().layout(base.to_owned(),typography::body_font(),ink,f32::INFINITY);
        let base_width=base_galley.size().x.ceil();
        let response=if base_width+theme::SPACE_8+DETAIL_INPUT_MIN_WIDTH<=width{
            ui_layout::fixed_row(ui,Vec2::new(width,theme::INPUT_HEIGHT),
                Layout::left_to_right(Align::Center),|row|{
                    row.spacing_mut().item_spacing.x=theme::SPACE_8;
                    let (rect,_)=row.shared_allocate_exact_size(Vec2::new(base_width,theme::INPUT_HEIGHT),Sense::hover());
                    let margin=typography::form_input_text_margin();
                    let y=rect.center().y-base_galley.size().y*0.5+
                        f32::from(margin.top-margin.bottom)*0.5;
                    row.painter().galley(egui::pos2(rect.left(),y),base_galley,ink);
                    let input_width=row.available_width().max(1.0);
                    row.add_enabled_ui(editable,|row|
                        input::suggestion_text_field_with_hint(row,&mut self.detail_address,input_width,
                            detail_id,ime_guard,"상세주소를 입력하세요.")).inner
                }).1
        }else{
            // A long base is never elided, truncated, or allowed to squeeze
            // the editor. The compact detail viewport can scroll if needed.
            paint_address_text(ui,base,typography::body_font(),ink);
            ui.add_space(theme::SPACE_8);
            ui.add_enabled_ui(editable,|row|{
                let input_width=row.available_width().max(1.0);
                input::suggestion_text_field_with_hint(row,&mut self.detail_address,input_width,
                    detail_id,ime_guard,"상세주소를 입력하세요.")
            }).inner
        };
        if editable&&self.focus_detail{
            response.request_focus();
            response.scroll_to_me(None);
            self.focus_detail=false;
        }
        if !building.is_empty(){
            ui.add_space(theme::SPACE_8);
            paint_address_text(ui,building,typography::metadata_font(),metadata);
        }
        back
    }
    fn cancel(&mut self)->Choice{self.reset_results();Choice::Cancelled}
    fn navigate(&mut self,from:Option<ResultTarget>,down:bool){
        if !self.results_ready(){return}
        let choices=self.choices().collect::<Vec<_>>();
        if choices.is_empty(){return}
        let index=from.and_then(|target|choices.iter().position(|&choice|choice==target));
        let last=choices.len()-1;
        let next=match (index,down){
            (None,true)=>0,(None,false)=>last,
            (Some(i),true)=>(i+1).min(last),(Some(i),false)=>i.saturating_sub(1),
        };
        self.cursor=Some(choices[next]);
        self.scroll_selected=true;
    }

    /// Draw after the parent editor. In nested use, the caller must retain
    /// and lock the parent, including its Escape/save/close handlers.
    /// This is the same foreground policy as existing nested decisions;
    /// no extra full-screen Foreground Area is introduced.
    pub(crate) fn show(&mut self,ctx:&Context,work_area:Rect,nested:bool)->Option<Choice>{
        if !nested{popup::modal_backdrop(ctx,"shared-address-search-backdrop",false);}
        // Poll verification while the search UI is not rendered. Errors
        // reopen the search state through the existing invalidation path.
        if self.detail_open{self.poll();}
        let detail_stage=self.detail_open;
        let width=popup::modal_wide_content_width(work_area.width());
        let preferred=if detail_stage{DETAIL_PREFERRED_HEIGHT}else{PREFERRED_HEIGHT};
        let body_height=popup::modal_editor_body_max_height(work_area.height().min(preferred));
        let height=body_height+theme::MODAL_HEADER_HEIGHT+
            theme::MODAL_MASTER_WORKSPACE_GAP+popup::modal_workspace_footer_reserve();
        let editor_id=Id::new((WINDOW,"query"));
        let detail_id=Id::new((WINDOW,"detail"));
        let mut cancel=false;
        let mut apply=false;
        let mut ime_guard=false;
        let mut back=false;
        let mut window=if nested{popup::nested_modal_window(ctx,"주소 검색",WINDOW,work_area)}
            else{popup::modal_window(ctx,"주소 검색",WINDOW,work_area)};
        window=window.fixed_size(Vec2::new(width,height));
        window.show(ctx,|ui|{
            popup::modal_flow_workspace(ui,|master|{
                cancel|=master.header("주소 검색","닫기",true);
                master.body_region(|body|{
                    let body_width=body.available_width();
                    ui_layout::fixed_row(body,Vec2::new(body_width,body_height),
                        Layout::top_down(Align::Min),|body|{
                        let focused=!detail_stage&&(self.focus_search||ctx.memory(|m|m.has_focus(editor_id)));
                        let detail_focused=detail_stage&&ctx.memory(|m|m.has_focus(detail_id));
                        let (composing,guard)=input::suggestion_ime_state(ctx,focused||detail_focused,self.composing);
                        self.composing=composing;ime_guard=guard;
                        if detail_stage{
                            // The Enter used to select a result is consumed
                            // in the search phase. Held-key repeats and IME
                            // commits must not apply an address on entry.
                            if detail_focused&&!self.focus_detail&&!guard&&!self.selection_locked()
                                &&!egui::Popup::is_any_open(ctx)&&!ctx.input(|i|
                                    i.events.iter().any(|e|matches!(e,egui::Event::Text(_)|egui::Event::Paste(_)|egui::Event::Cut|egui::Event::Ime(_)))){
                                ctx.input_mut(|i|i.events.retain(|event|{
                                    if let egui::Event::Key{key:egui::Key::Enter,pressed:true,repeat,modifiers,..}=event{
                                        if *modifiers==egui::Modifiers::NONE{
                                            apply|=!*repeat;
                                            return false
                                        }
                                    }
                                    true
                                }));
                            }
                            ui_layout::fixed_result_viewport(body,"address-detail",body_height,|form|{
                                back=self.detail_controls(form,detail_id,guard);
                            });
                            return
                        }
                        let mut immediate=false;
                        let mut step=None;
                        let mut result_enter=false;
                        let key_epoch=self.list_epoch;
                        // Scan result focus only on a relevant keyboard event.
                        // Text/IME, left/right, Tab and undo stay native.
                        let handle_keys=!guard&&!self.selection_locked()
                            &&!egui::Popup::is_any_open(ctx)&&ctx.input(|i|{
                                !i.events.iter().any(|e|matches!(e,egui::Event::Text(_)|
                                    egui::Event::Paste(_)|egui::Event::Cut|egui::Event::Ime(_)))
                                &&i.events.iter().any(|e|matches!(e,
                                    egui::Event::Key{key:egui::Key::ArrowDown|egui::Key::ArrowUp|egui::Key::Enter,
                                        pressed:true,modifiers,..} if *modifiers==egui::Modifiers::NONE))
                            });
                        let focused_result=if handle_keys{
                            ctx.memory(|m|self.choices().find(|&target|
                                m.has_focus(result_id(key_epoch,target))))
                        }else{None};
                        let result_focused=focused_result.is_some();
                        if handle_keys&&(focused||result_focused){
                            ctx.input_mut(|i|{
                                i.events.retain(|event|{
                                    let egui::Event::Key{key,pressed:true,modifiers,..}=event else{return true};
                                    if *modifiers!=egui::Modifiers::NONE{return true}
                                    match key{
                                        egui::Key::ArrowDown|egui::Key::ArrowUp if self.visible_count>0=>{
                                            step=Some(*key==egui::Key::ArrowDown);false
                                        }
                                        egui::Key::Enter if focused=>{immediate=true;false}
                                        egui::Key::Enter if result_focused=>{result_enter=true;false}
                                        _=>true,
                                    }
                                });
                            });
                        }
                        let search_width=SEARCH_BUTTON_WIDTH.min((body.available_width()/3.0).max(1.0));
                        let (_,())=ui_layout::fixed_row(body,Vec2::new(body_width,theme::INPUT_HEIGHT),
                            Layout::left_to_right(Align::Center),|row|{
                            row.spacing_mut().item_spacing.x=theme::SPACE_8;
                            let input_width=(row.available_width()-search_width-theme::SPACE_8).max(1.0);
                            let response=row.add_enabled_ui(!self.selection_locked(),|row|
                                input::suggestion_text_field_with_hint(row,&mut self.query,input_width,
                                    editor_id,guard,HINT)).inner;
                            if self.focus_search{response.request_focus();self.focus_search=false;}
                            if response.changed(){
                                self.changed();step=None;result_enter=false;
                            }
                            if button::action_with_min_width(row,"검색",theme::ButtonRole::Standard,
                                !self.selection_locked()&&!self.query.trim().is_empty()&&!guard&&!self.job.pending(),search_width).clicked(){immediate=true;}
                        });
                        if immediate&&!guard{self.search_now(ctx);}
                        self.tick(ctx,guard);
                        // Poll after editing/invalidation so an old result
                        // cannot be rendered or selected on a new query.
                        self.poll();
                        // A reset or completed verification invalidates any
                        // navigation captured before the poll.
                        if key_epoch==self.list_epoch&&!self.selection_locked(){
                            if let Some(down)=step{
                                self.navigate(focused_result.or(self.cursor),down);
                            }
                            if result_enter{
                                if let Some(target)=focused_result{self.select(target);}
                            }
                        }else{result_enter=false;}
                        body.add_space(theme::SPACE_8);
                        let status=self.status();
                        let status_width=body.available_width();
                        ui_layout::fixed_row(body,Vec2::new(status_width,theme::ACTION_STANDARD_HEIGHT),
                            Layout::left_to_right(Align::Center),|row|{
                            row.spacing_mut().item_spacing.x=0.0;
                            let more_width=SEARCH_BUTTON_WIDTH.min((status_width/3.0).max(1.0));
                            let text_width=(row.available_width()-more_width-theme::SPACE_8).max(1.0);
                            let ink=if self.error.is_some(){theme::message_ink(theme::MessageInkRole::Danger)}
                                else{theme::text_ink(theme::TextRole::Metadata,theme::TextState::Normal)};
                            ui_layout::fixed_status_slot(row,text_width,theme::ACTION_STANDARD_HEIGHT,
                                Some(&status),Some(&status),ink);
                            row.add_space(theme::SPACE_8);
                            if self.visible_count<self.items.len()&&button::action_with_min_width(row,"더 보기",
                                theme::ButtonRole::Standard,!self.selection_locked()&&!self.job.pending()&&self.due.is_none(),
                                more_width).clicked(){self.more(ctx);}
                        });
                        body.add_space(theme::SPACE_8);
                        let list_height=(body_height-theme::INPUT_HEIGHT-theme::ACTION_STANDARD_HEIGHT-
                            2.0*theme::SPACE_8).max(1.0);
                        let epoch=self.list_epoch;
                        let enabled=self.results_ready()&&!guard;
                        let mut clicked=None;
                        body.push_id(epoch,|body|{
                            ui_layout::fixed_result_viewport(body,"address-results",list_height,|list|{
                                for (index,(score,item)) in self.items.iter().take(self.visible_count).enumerate(){
                                    for (line,form) in available_forms(item).enumerate(){
                                        let target=(index,form);
                                        let id=result_id(epoch,target);
                                        let selected=self.selected==Some(index)&&self.form==form;
                                        let response=result_row(list,id,item,form,line==0,selected,enabled);
                                        if response.clicked()&&enabled{clicked=Some(target);}
                                        if self.cursor==Some(target)&&self.scroll_selected&&enabled{
                                            response.request_focus();
                                            response.scroll_to_me(Some(Align::Center));
                                            self.scroll_selected=false;
                                        }
                                    }
                                    let metadata=theme::text_ink(theme::TextRole::Metadata,theme::TextState::Normal);
                                    if !item.building.is_empty(){
                                        paint_address_text(list,&format!("건물명  {}",item.building),typography::metadata_font(),metadata);
                                    }
                                    if *score>=6{paint_address_text(list,"유사한 주소",typography::metadata_font(),metadata);}
                                }
                            });
                        });
                        if let Some(target)=clicked{self.select(target);}
                        if self.detail_open{ctx.request_repaint();}
                    });
                });
                let enabled=self.selectable()&&!ime_guard;
                master.footer(|ui|{
                    cancel|=button::action(ui,"취소",theme::ButtonRole::Standard,true).clicked();
                },|ui|{
                    if detail_stage{apply|=button::action(ui,"적용",theme::ButtonRole::Primary,enabled).clicked();}
                });
            });
        });
        popup::modal_foreground_for_window(ctx,WINDOW);
        if !ime_guard&&overlay::take_modal_escape(ctx){cancel=true;}
        if cancel{return Some(self.cancel())}
        if let Some(result)=self.verified.take(){self.reset_results();return Some(Choice::Selected(result))}
        if back{self.back_to_search();ctx.request_repaint();}
        else if detail_stage&&apply&&!ime_guard{self.choose(ctx);}
        None
    }
}

fn paint_address_text(ui:&mut Ui,value:&str,font:egui::FontId,ink:egui::Color32){
    let width=ui.available_width().max(1.0);
    let galley=ui.painter().layout(value.to_owned(),font,ink,width);
    let (rect,_)=ui.shared_allocate_exact_size(Vec2::new(width,galley.size().y),Sense::hover());
    ui.painter().galley(rect.min,galley,ink);
}

/// Each address form owns its actual text, hit target and keyboard ID.
/// Building names and other candidate metadata never select an address.
fn result_row(ui:&mut Ui,id:Id,item:&Candidate,form:AddressForm,
    first:bool,selected:bool,enabled:bool)->egui::Response{
    let width=ui.available_width().max(1.0);
    let pad=theme::SPACE_8;
    let postcode=if item.postcode.is_empty(){"미등록"}else{item.postcode.as_str()};
    let postcode_width=if first{POSTCODE_WIDTH.min((width/3.0).max(1.0))}else{0.0};
    let address_width=(width-2.0*pad-if first{pad+postcode_width}else{0.0}).max(1.0);
    let selection=highlight::palette(highlight::Role::Selected);
    let main_ink=if selected{selection.ink.unwrap_or_else(||
        theme::text_ink(theme::TextRole::Value,theme::TextState::Normal))}
        else{theme::text_ink(theme::TextRole::Value,theme::TextState::Normal)};
    let sub_ink=if selected{main_ink}else{
        theme::text_ink(theme::TextRole::Metadata,theme::TextState::Normal)};
    let address=ui.painter().layout(format!("{}  {}",form.label(),form.address(item).unwrap_or("")),
        typography::body_font(),main_ink,address_width);
    let postal=first.then(||ui.painter().layout(postcode.to_owned(),typography::metadata_font(),sub_ink,postcode_width));
    let content_height=address.size().y.max(postal.as_ref().map_or(0.0,|g|g.size().y));
    let height=(2.0*pad+content_height).max(theme::INPUT_HEIGHT);
    let (rect,_)=ui.shared_allocate_exact_size(Vec2::new(width,height),Sense::hover());
    let response=ui.interact(rect,id,if enabled{Sense::click()}else{Sense::hover()});
    crate::table::paint_management_table_row_rule(ui.painter(),rect);
    if selected{
        highlight::paint(ui,rect,highlight::Geometry::TableRow,highlight::Role::Selected);
    }else if enabled&&response.has_focus(){
        highlight::paint_outline(ui.painter(),rect,highlight::Geometry::TableRow,highlight::Role::Focus);
    }else if enabled&&response.hovered(){
        highlight::paint(ui,rect,highlight::Geometry::TableRow,highlight::Role::RowHover);
    }
    let painter=ui.painter();
    let y=rect.center().y-content_height*0.5;
    painter.galley(egui::pos2(rect.left()+pad,y),address,main_ink);
    if let Some(postal)=postal{
        painter.galley(egui::pos2(rect.right()-pad-postal.size().x,y),postal,sub_ink);
    }
    response
}
