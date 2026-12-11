//! Full customer chooser for one unconfirmed reception.
//! Native Rust owns match/order decisions; egui owns only the transient
//! list, text entry and selection. Neither operational DB nor order history
//! is modified by searching.

use crate::ui_layout::geometry::SharedUiClipExt as _;
use std::{collections::HashMap,sync::Arc};
use eframe::egui::{self, Context};
use serde_json::{json,Value};
use crate::{gateway::{BandoGateway,ReadOperation},
    theme, typography, 
    floating_notice::{self,Tone}};

pub enum Choice {
    Selected(String),
    Closed,
}


pub struct ClientChooser {
    pub order_id: String,
    query: String,
    clients: Vec<Value>,
    tier_settings:Value,
    results: Vec<String>,
    loaded: bool,
    loading: crate::screen_refresh::ReadRefresh<(Vec<Value>,Value)>,
    search_result: crate::screen_refresh::ReadRefresh<Vec<String>>,
    error: Option<String>,
    focus_search: bool,
    sort: Option<(usize,bool)>,
}

fn text<'a>(row:&'a Value,key:&str)->&'a str {
    row.get(key).and_then(Value::as_str).unwrap_or("")
}
fn active(row:&Value)->bool {
    row.get("deletedAt").is_none_or(|deleted|
        deleted.is_null() || deleted.as_str()==Some("")
    ) && row.get("active")!=Some(&Value::Bool(false))
}

/// The matcher still receives its indexed aliases/search tags. Enrich ONLY
/// displayed fields from the existing authoritative client master, never
/// replacing the search index or writing a customer record.
fn enrich_display_fields(index:&mut [Value],master:&Value){
    let by_id:HashMap<&str,&Value>=master.get("clients")
        .and_then(Value::as_array).into_iter().flatten()
        .filter_map(|client|{
            client.get("id").and_then(Value::as_str).map(|id|(id,client))
        }).collect();
    for client in index{
        let id=text(client,"id").to_owned();
        if let Some(full)=by_id.get(id.as_str()){
            for key in [
                "name","address","phone","mobile","tier","payment",
                "defaultApplyVat","shippingFeeExcluded","active","deletedAt"
            ]{
                if let Some(value)=full.get(key){client[key]=value.clone();}
            }
        }
    }
}
fn sort_value<'a>(client:&'a Value,column:usize,settings:&'a Value)->&'a str{
    match column{
        0=>text(client,"name"),
        1=>text(client,"address"),
        2=>{
            let phone=text(client,"phone");
            if phone.trim().is_empty(){text(client,"mobile")}else{phone}
        },
        _=>crate::composite_client::client_tier_label(settings,text(client,"tier"))
    }
}
/// Unsorted search results retain native Rust relevance order. Explicit
/// sorting is a presentation-only operation, not a matcher/pricing decision.
fn visible_clients<'a>(
    clients:&'a [Value],results:&[String],query:&str,
    searching:bool,sort:Option<(usize,bool)>,settings:&Value
)->Vec<&'a Value>{
    if searching{return Vec::new();}
    let mut visible:Vec<&Value>=if query.trim().is_empty(){
        clients.iter().filter(|client|active(client)).collect()
    }else{
        let by_id:HashMap<&str,&Value>=clients.iter()
            .filter(|client|active(client))
            .map(|client|(text(client,"id"),client)).collect();
        results.iter().filter_map(|id|by_id.get(id.as_str()).copied())
            .collect()
    };
    if let Some((column,descending))=sort{
        visible.sort_by(|left,right|{
            let a=sort_value(left,column,settings);
            let b=sort_value(right,column,settings);
            let cmp=a.to_lowercase().cmp(&b.to_lowercase())
                .then_with(||text(left,"id").cmp(text(right,"id")));
            if descending{cmp.reverse()}else{cmp}
        });
    }
    visible
}

impl ClientChooser {
    pub fn new(order_id: String, gateway: Arc<dyn BandoGateway>, ctx: Context) -> Self {
        // New popup sessions must not inherit stale error deduplication from
        // the previously closed chooser.
        floating_notice::sync(
            &ctx,"reception.client_chooser.error",
            "reception.client_chooser",Tone::Error,None
        );
        let mut loading=crate::screen_refresh::ReadRefresh::default();
        loading.submit_required(ctx,move || {
            gateway.load_catalog().and_then(|state| {
                let clients = state.get("clients").and_then(Value::as_array)
                    .ok_or("거래처 목록을 가져오지 못했습니다.")?;
                // Retain ONLY the customer index. Product and other catalog
                // sections are discarded as soon as the loading job ends.
                let mut clients:Vec<Value>=clients.iter().filter(|c|active(c))
                    .cloned().collect();
                // The name-only matcher index intentionally omits pricing
                // tiers. Load read-only display metadata on the worker, not
                // every UI frame; retain matcher fields when unavailable.
                let mut tier_settings=state["settings"]["priceTiers"].clone();
                if let Ok(master)=gateway.load_client_master(){
                    enrich_display_fields(&mut clients,&master);
                    clients.retain(active);
                    tier_settings=master["settings"]["priceTiers"].clone();
                }
                Ok((clients,serde_json::json!({"priceTiers":tier_settings})))
            })
        });
        Self {
            order_id, query:String::new(),
            clients:Vec::new(),tier_settings:Value::Null,results:Vec::new(),loaded:false,
            loading,search_result:Default::default(),error:None,
            focus_search:true,sort:None,
        }
    }

    pub fn contains(&self, id:&str)->bool {
        self.loaded && !self.loading.required() && !self.search_result.required() && self.clients.iter().any(|c| text(c,"id")==id && active(c))
    }
    // A verified row click emits Selected once; the owning reception closes
    // this modal immediately. Native calculation never owns dialog lifetime.

    fn search(&mut self, gateway:Arc<dyn BandoGateway>, ctx:Context) {
        self.search_result.cancel();
        self.error=None;
        self.results.clear();
        if self.query.trim().is_empty(){
            self.search_result.reset();
            return;
        }
        let query=self.query.clone();
        let clients=self.clients.clone();
        self.search_result.submit_required(ctx,move||{
            gateway.execute(ReadOperation::ClientCandidates,json!({
                "state":{"clients":clients},"query":query,"raw":""
            })).and_then(|value|{
                let ids=value.get("ids").and_then(Value::as_array)
                    .ok_or("거래처 검색 결과가 잘못되었습니다.")?;
                ids.iter().map(|entry|entry.as_str().map(str::to_owned)
                    .ok_or_else(||"거래처 검색 ID가 잘못되었습니다.".to_owned())).collect()
            })
        });
    }

    fn poll(&mut self,gateway:Arc<dyn BandoGateway>,ctx:&Context){
        match self.loading.poll(){
            Some(Ok((clients,settings)))=>{
                self.clients=clients;
                self.tier_settings=settings;
                self.loaded=true;
                self.loading.verified();
                if !self.query.trim().is_empty(){self.search(gateway,ctx.clone());}
            }
            Some(Err(error))=>{self.loaded=true;self.error=Some(error);}
            None=>{}
        }
        match self.search_result.poll(){
            Some(Ok(ids))=>{self.results=ids;self.search_result.verified();}
            Some(Err(error))=>self.error=Some(error),
            None=>{}
        }
    }

    pub fn show(&mut self, ctx:&Context, gateway:Arc<dyn BandoGateway>,
                current_id:Option<&str>, work_area:egui::Rect) -> Option<Choice> {
        self.poll(Arc::clone(&gateway),ctx);
        let mut is_open=true;
        let mut chosen:Option<String>=None;
        // The 1200pt modal fits the 900pt shared client grid plus the popup
        // padding and scrollbar. Only a physically narrower Kakao-safe work
        // area may require horizontal overflow; never extend the modal beyond
        // the usable window.
        let gutter=2.0*theme::MODAL_VIEWPORT_GUTTER;
        let dialog_size=egui::vec2(
            theme::CLIENT_CHOOSER_DIALOG_WIDTH
                .min((work_area.width()-gutter).max(1.0)),
            theme::CLIENT_CHOOSER_DIALOG_HEIGHT
                .min((work_area.height()-gutter).max(1.0))
        );
        crate::popup::modal_window(ctx,"거래처 찾기","egui-reception-client-chooser",work_area)
            .fixed_size(dialog_size)
            .show(ctx,|ui|{
                crate::popup::modal_flow_workspace(ui,|master|{
                    if master.header("거래처 찾기","닫기",true){is_open=false;}
                    // Reserve the existing dialog body without a second scrollbar.
                    let body_size=egui::vec2(dialog_size.x,
                        (dialog_size.y-theme::MODAL_HEADER_HEIGHT-theme::MODAL_MASTER_WORKSPACE_GAP
                            -2.0*(theme::MODAL_SECTION_PADDING+theme::FRAME_STROKE_WIDTH)).max(1.0));
                    master.framed_region(|workspace|crate::ui_layout::fixed_row(
                        workspace,body_size,egui::Layout::top_down(egui::Align::Min),|workspace|{
                    crate::popup::modal_master_body_section(
                        workspace,"거래처 검색",|search_panel|{
                            let response=search_panel.add_enabled_ui(true,|field|{
                                let width=field.available_width();
                                crate::input::management_search_field(
                                    field,&mut self.query,width,
                                    "거래처명 / 검색 태그 / 주소 / 전화번호 검색"
                                )
                            }).inner;
                            if self.focus_search{
                                response.request_focus();
                                self.focus_search=false;
                            }
                            if response.changed()&&self.loaded{
                                self.search(Arc::clone(&gateway),ctx.clone());
                            }
                        }
                    );
                    workspace.add_space(theme::SPACE_12);
                    crate::popup::modal_master_body_section(
                        workspace,"검색 결과",|results_panel|{
                            crate::table::management_table_container_style(results_panel);
                            // Errors belong to the shared floating toast,
                            // not an inline row that shifts the pinned table
                            // header or steals space from the scroll viewport.
                            floating_notice::section(
                                ctx,"reception.client_chooser",
                                results_panel.available_rect_before_wrap()
                            );
                            floating_notice::sync(
                                ctx,"reception.client_chooser.error",
                                "reception.client_chooser",
                                Tone::Error,self.error.as_deref()
                            );
                             let clients=visible_clients(
                                &self.clients,&self.results,&self.query,
                                self.search_result.pending(),self.sort,&self.tier_settings
                            );
                            let loading=!self.loaded||self.search_result.pending();
                            let count_label=if loading{
                                "검색 중".to_owned()
                            }else{
                                format!("{}개 거래처",clients.len())
                            };
                            results_panel.label(typography::caption(&count_label));
                            crate::table::show(results_panel,crate::table::Header::AvailableWidth(theme::MANAGEMENT_CLIENT_TABLE_MIN_WIDTH),|results_panel,layout|{
                            let table_width=layout.table_width;
                            let header_rect=layout.header_rect;
                            let header_content=layout.header_content_rect;
                            let height=(results_panel.available_height()-theme::SPACE_8)
                                .max(1.0)
                                .min(theme::CLIENT_CHOOSER_RESULTS_MAX_HEIGHT);
                            let scroll_track=crate::table::management_table_scroll_track_rect(
                                results_panel,height
                            );
                            let mut first_row_left=None;
                            let output=crate::table::fixed_rows(
                results_panel,crate::table::Viewport{width:table_width,height:height,rail:Some(scroll_track)},
                "egui-all-clients-scroll",theme::MANAGEMENT_CLIENT_ROW_HEIGHT,clients.len(),
                |table,visible_rows|{
                                    crate::table::management_table_row_body(table,table_width);
                                    let first=visible_rows.start;
                                    let origin=table.max_rect().min;
                                    let clip=table.clip_rect();
                                    for index in visible_rows {
                                        let rect=crate::table::fixed_row_rect(origin,index,first,table_width,theme::MANAGEMENT_CLIENT_ROW_HEIGHT);
                                        first_row_left.get_or_insert(rect.left());
                                        crate::table::row_scope(table,("client-chooser-row",index),rect,|row_ui|{
                                                row_ui.restrict_shared_clip(clip);
                                                if let Some(client)=clients.get(index){
                                                    let client_id=text(client,"id");
                                                    let data=crate::composite_client::ClientDisplaySummary::from_client(client);
                                                    let phone=data.primary_phone();
                                                    let shown_phone=if phone.trim().is_empty(){
                                                        "연락처 미등록"
                                                    }else{phone};
                                                    let selected=current_id==Some(client_id);
                                                    let response=crate::composite_client::management_row(
                                                        row_ui,client_id,[
                                                            (&data.name,""),
                                                            (&data.address,""),
                                                            (shown_phone,data.secondary_mobile()),
                                                            (crate::composite_client::client_tier_label(&self.tier_settings,&data.tier),
                                                                &data.conditions),
                                                        ],&data.tier,(index,selected)
                                                    );
                                                    if !selected&&response.clicked(){
                                                        floating_notice::action_rect(row_ui.ctx(),"reception.client_change",response.rect.intersect(clip));
                                                        chosen=Some(client_id.to_owned());
                                                    }
                                                }
                                            }
                                        );
                                    }
                                }
                            );
                            if clients.is_empty(){
                                let status=if !self.loaded{"거래처 명단을 불러오는 중…"}
                                    else if self.search_result.pending(){"검색 중…"}
                                    else if self.clients.is_empty(){"등록된 거래처가 없습니다."}
                                    else{"검색 결과가 없습니다."};
                                crate::status_notice::management_body_state_overlay(results_panel,output.inner_rect,Some(status));
                            }
                            let header_left=first_row_left.unwrap_or(
                                header_rect.left()-output.state.offset.x
                            );
                            if let Some(column)=crate::table::management_client_header(
                                results_panel,header_rect,header_content,
                                header_left,table_width,self.sort
                            ){
                                self.sort=match self.sort {
                                    Some((old,false)) if old==column=>Some((column,true)),
                                    Some((old,true)) if old==column=>None,
                                    _=>Some((column,false)),
                                };
                                ctx.request_repaint();
                            }
                            
            (output.inner_rect,())
        });

                        }
                    );
                    }));
                });
            });
        if let Some(id)=chosen {
            if self.contains(&id){
                floating_notice::sync(
                    ctx,"reception.client_chooser.error",
                    "reception.client_chooser",Tone::Error,None
                );
                return Some(Choice::Selected(id));
            }
        }
        if !is_open{
            floating_notice::sync(
                ctx,"reception.client_chooser.error",
                "reception.client_chooser",Tone::Error,None
            );
            return Some(Choice::Closed);
        }
        None
    }
}

#[cfg(test)]
mod client_chooser_display_tests{
    use super::*;
    use serde_json::json;

    #[test]
    fn master_enrichment_keeps_native_aliases_and_tags(){
        let mut index=vec![json!({"id":"c1","name":"기존",
            "shortNames":"약칭","identifiers":"검색태그","active":true})];
        let master=json!({"clients":[{"id":"c1","name":"정식 거래처",
            "tier":"semi","payment":"POSTPAID","address":"서울",
            "defaultApplyVat":true,"active":true}]});
        enrich_display_fields(&mut index,&master);
        assert_eq!(index[0]["name"],"정식 거래처");
        assert_eq!(index[0]["shortNames"],"약칭");
        assert_eq!(index[0]["identifiers"],"검색태그");
        let data=crate::composite_client::ClientDisplaySummary::from_client(&index[0]);
        assert_eq!(data.tier,"semi");
        assert_eq!(data.conditions,"후불 / 부가세 포함");
    }

    #[test]
    fn default_dialog_fits_shared_client_table_without_horizontal_scroll(){
        // The modal master has 12pt padding per side, a 1pt border per side,
        // and a scrollbar gutter. The remaining table viewport exceeds 900pt.
        let required=theme::MANAGEMENT_CLIENT_TABLE_MIN_WIDTH
            +2.0*theme::MODAL_SECTION_PADDING
            +2.0*theme::FRAME_STROKE_WIDTH
            +2.0*theme::MODAL_VIEWPORT_GUTTER;
        assert!(theme::CLIENT_CHOOSER_DIALOG_WIDTH>=required);
    }
    #[test]
    fn native_result_order_and_explicit_sort_are_separate(){
        let rows=vec![
            json!({"id":"a","name":"가게","active":true}),
            json!({"id":"b","name":"바다","active":true}),
            json!({"id":"c","name":"삭제","active":false})
        ];
        let ids=vec!["b".to_owned(),"a".to_owned(),"c".to_owned()];
        let native=visible_clients(&rows,&ids,"가",false,None,&Value::Null);
        assert_eq!(native.iter().map(|row|text(row,"id"))
            .collect::<Vec<_>>(),vec!["b","a"]);
        let sorted=visible_clients(&rows,&ids,"가",false,Some((0,false)),&Value::Null);
        assert_eq!(sorted.iter().map(|row|text(row,"id"))
            .collect::<Vec<_>>(),vec!["a","b"]);
    }
}
