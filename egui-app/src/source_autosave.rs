//! Serialized, nonblocking autosave of the active egui reception source.
//! This is a preview-only working source, not a confirmed business order.
//! The worker coalesces rapid edits and commits the last source on shutdown.

use crate::gateway::{BandoGateway,ReadOperation};
use serde_json::{json,Value};
use crate::preview_store::{
    DraftRecovery, OcrFeedback, PreviewStore, WorkingReception, WorkingSource
};
use eframe::egui;
use std::{
    sync::{mpsc::{self, Receiver, Sender, RecvTimeoutError}, Arc},
    thread::{self, JoinHandle},
    time::Duration,
};

/// Only one draft's source fields cross the egui -> autosave channel for
/// keystrokes. The worker retains the last complete WorkingSource and applies
/// these deltas in FIFO order before the existing 180ms disk debounce.
#[derive(Clone, Debug)]
pub struct SourceTextEdit {
    pub order_id:String,
    pub raw:String,
    pub order_type:String,
    pub source_input_method:Option<String>,
    pub last_input_method:Option<String>,
}

/// Keep the source-dependent invalidation identical for full snapshots and
/// incremental edits; manual dealer selections and edit audit survive.
pub fn update_draft_source(
    row:&mut WorkingReception,raw:&str,order_type:&str
)->bool{
    let changed=row.raw!=raw || row.order_type!=order_type;
    if changed{
        row.analysis_raw=None;
        row.analysis_evidence=None;
        row.analysis_view=None;
        row.client_match=None;
        row.pricing_preview=None;
        row.manual_model=None;
        row.working_synced=false;
        if row.client_selection.as_deref()==Some("AUTO"){
            row.client_id=None;
            row.client_selection=None;
        }
    }
    row.raw=raw.to_owned();
    row.order_type=order_type.to_owned();
    changed
}

impl SourceTextEdit{
    fn apply(self,source:&mut WorkingSource)->Result<(),String>{
        if source.active_id.as_deref()!=Some(self.order_id.as_str()){
            return Err(
                "직접 입력 저장 대상이 현재 발주서와 일치하지 않습니다.".into()
            );
        }
        let Some(row)=source.drafts.iter_mut().find(|row|
            row.id==self.order_id
        )else{
            return Err("직접 입력 저장 대상 발주서가 없습니다.".into());
        };
        update_draft_source(row,&self.raw,&self.order_type);
        row.source_input_method=self.source_input_method;
        row.last_input_method=self.last_input_method;
        source.raw=self.raw;
        source.order_type=self.order_type;
        Ok(())
    }
}

enum Command {
    Save { source: WorkingSource, feedback: Vec<OcrFeedback>, image:Option<crate::folder_image_inbox::Candidate> },
    Edit(SourceTextEdit),
    Delete { source: WorkingSource, id:String },
    Recover { filename:String, reply:Sender<Result<DraftRecovery,String>> },
    Shutdown,
}
impl Command{
    fn needs_ocr_client_bind(&self)->bool{
        // Source-only keystrokes never change a verified dealer assignment.
        matches!(self,Self::Save{..})
    }
}

fn merge_command(
    snapshot:&mut WorkingSource,feedback:&mut Vec<OcrFeedback>,
    command:Command
)->Result<bool,String>{
    match command{
        Command::Save{source,feedback:additional,..}=>{
            *snapshot=source;
            feedback.extend(additional);
            Ok(true)
        }
        Command::Edit(edit)=>{edit.apply(snapshot)?;Ok(true)}
        Command::Delete{..}|Command::Recover{..}=>Err("삭제·복구 요청은 전용 저장 경로를 사용해야 합니다.".into()),
        Command::Shutdown=>Ok(false),
    }
}

// Retire only the requested draft. The remaining active selection and all
// unrelated edits survive both a failed write and a later stale snapshot.
fn remove_draft(source:&mut WorkingSource,id:&str){
    source.drafts.retain(|row|row.id!=id);
    if source.active_id.as_deref()==Some(id){
        source.active_id=source.drafts.last().map(|row|row.id.clone());
        if let Some(row)=source.drafts.last(){
            source.raw=row.raw.clone();
            source.order_type=row.order_type.clone();
        }else{
            source.raw.clear();
        }
    }
}

fn remember_image(command:&Command, pending:&mut std::collections::HashMap<String,crate::folder_image_inbox::Candidate>){
    if let Command::Save{source,image:Some(image),..}=command{
        if let Some(id)=source.active_id.as_ref(){pending.insert(id.clone(),image.clone());}
    }
}

fn merge_worker_command(
    source:&mut WorkingSource,feedback:&mut Vec<OcrFeedback>,command:Command,
    deletion:&mut Option<String>,committed:&std::collections::HashSet<String>
)->Result<bool,String>{
    let full_snapshot=matches!(&command,Command::Save{..}|Command::Delete{..});
    let dirty=match command{
        Command::Delete{source:snapshot,id}=>{
            if deletion.is_some(){return Err("발주서 삭제가 이미 진행 중입니다.".into());}
            *source=snapshot;
            *deletion=Some(id);
            true
        }
        // A pre-acknowledgement keystroke cannot resurrect a committed draft.
        Command::Edit(edit) if committed.contains(&edit.order_id)=>true,
        command=>merge_command(source,feedback,command)?,
    };
    if dirty && full_snapshot{
        for id in committed{remove_draft(source,id);}
    }
    Ok(dirty)
}

#[derive(Debug)]
pub enum SaveStatus {
    Saved { revision:u64, active_id:Option<String>, raw:String, order_type:String },
    Failed(String),
    DeleteFinished { id:String, result:Result<(),String> },
    FeedbackFailed(String),
}

pub struct SourceAutosave {
    sender: Sender<Command>,
    results: Receiver<SaveStatus>,
    thread: Option<JoinHandle<()>>,
}

impl SourceAutosave {
    pub fn new(
        gateway: Arc<dyn BandoGateway>,
        initial_source: WorkingSource,
        ctx: egui::Context,
    ) -> Self {
        let (sender, rx) = mpsc::channel::<Command>();
        let (updates, results) = mpsc::channel::<SaveStatus>();
        let worker = thread::spawn(move || {
            let mut revision = initial_source.revision;
            let mut source=initial_source;
            let mut committed_deletes=std::collections::HashSet::new();
            let mut pending_images=std::collections::HashMap::new();
            let mut next_command=None;
            let mut last_write_ok=true;
            loop {
                let command=match next_command.take(){Some(command)=>command,
                    None=>match rx.recv(){Ok(command)=>command,Err(_)=>break}};
                // A recovery request is a FIFO barrier: flush preceding edits
                // before reading or writing the recovery candidate.
                let command=match command{
                    Command::Recover{filename,reply}=>{
                        let result=if last_write_ok{
                            PreviewStore::recover_drafts(&filename,revision,&committed_deletes)
                        }else{
                            Err("직전 발주서 저장 실패를 해결한 뒤 복구하세요.".into())
                        };
                        if let Ok(restored)=&result{
                            revision=restored.source.revision;
                            source=restored.source.clone();
                        }
                        let _=reply.send(result);
                        ctx.request_repaint();
                        continue;
                    }
                    other=>other,
                };
                let mut feedback=Vec::new();
                let mut dirty=false;
                let mut merge_failed=false;
                let mut shutdown=false;
                let mut deletion=None;
                let mut bind_ocr_clients=command.needs_ocr_client_bind();
                remember_image(&command,&mut pending_images);
                match merge_worker_command(&mut source,&mut feedback,command,&mut deletion,&committed_deletes){
                    Ok(true)=>dirty=true,
                    Ok(false)=>shutdown=true,
                    Err(error)=>{merge_failed=true;let _=updates.send(SaveStatus::Failed(error));}
                }
                // Debounce disk IO without re-cloning the full drafts vector.
                // Full saves and source deltas retain FIFO order, including
                // OCR feedback and Shutdown's final flush.
                while !shutdown{
                    match rx.recv_timeout(Duration::from_millis(180)){
                        Ok(command)=>{
                            if matches!(&command,Command::Recover{..}){
                                next_command=Some(command);
                                break;
                            }
                            bind_ocr_clients|=command.needs_ocr_client_bind();
                            remember_image(&command,&mut pending_images);
                            match merge_worker_command(&mut source,&mut feedback,command,&mut deletion,&committed_deletes){
                                Ok(true)=>dirty=true,
                                Ok(false)=>shutdown=true,
                                Err(error)=>{
                                    merge_failed=true;
                                    let _=updates.send(SaveStatus::Failed(error));
                                }
                            }
                        },
                        Err(RecvTimeoutError::Timeout)=>break,
                        Err(RecvTimeoutError::Disconnected)=>{
                            shutdown=true;
                            break;
                        }
                    }
                }
                if !dirty{
                    if merge_failed{last_write_ok=false;}
                    if shutdown{break;}
                    continue;
                }
                source.revision = revision;
                // The live worker snapshot remains intact until SQLite
                // acknowledges the candidate. Failure never queues a retry
                // of the destructive change through ordinary autosave.
                let candidate=deletion.as_ref().map(|id|{
                    let mut next=source.clone();
                    remove_draft(&mut next,id);
                    next
                });
                let next_source=candidate.as_ref().unwrap_or(&source);
                // Only intents belonging to the exact final snapshot are
                // prepared. A failed preparation blocks that source save.
                let images:Vec<_>=pending_images.iter().filter(|(id,image)|
                    next_source.drafts.iter().any(|row|row.id.as_str()==id.as_str()&&
                        row.folder_image_key.as_deref()==Some(image.key.as_str())))
                    .map(|(id,image)|(id.clone(),image.clone())).collect();
                let accepted_images:Vec<_>=images.iter().filter(|(id,_)|
                    next_source.drafts.iter().any(|row|row.id.as_str()==id.as_str()&&!row.raw.trim().is_empty()))
                    .cloned().collect();
                let prepared=images.iter().try_for_each(|(id,image)|
                    crate::folder_image_inbox::prepare_received(image,id));
                let status = match prepared.and_then(|_|match deletion.as_deref(){
                    Some(id)=>gateway.save_deleted_working_source(next_source,id),
                    None=>gateway.save_working_source(next_source),
                }) {
                    Ok(next) if next > revision => {
                        revision = next;
                        pending_images.retain(|id,_|images.iter().any(|(known,_)|known==id)
                            &&!accepted_images.iter().any(|(accepted,_)|accepted==id));
                        if !accepted_images.is_empty(){
                            let context=ctx.clone();
                            std::thread::spawn(move||{
                                for (id,image) in accepted_images{
                                    if let Err(error)=crate::folder_image_inbox::stage_received(&image,&id){
                                        crate::floating_notice::publish(&context,"reception.folder",crate::floating_notice::Tone::Error,error);
                                    }
                                }
                                context.request_repaint();
                            });
                        }
                        if let Some(candidate)=candidate{
                            source=candidate;
                            if let Some(id)=deletion.as_ref(){committed_deletes.insert(id.clone());}
                        }
                        // Never collect corrections for an unpersisted
                        // reception. This local-only write is separate from
                        // production orders and has no network fallback.
                        match PreviewStore::append_ocr_feedback(&feedback) {
                            Err(error)=>{
                                let _=updates.send(SaveStatus::FeedbackFailed(error));
                            }
                            Ok(()) if !feedback.is_empty()=>{
                                // Analysis must not delay the serialized
                                // working-source save queue. Compare BOTH
                                // texts with the existing Rust order engine
                                // in an independent background worker.
                                let engine=Arc::clone(&gateway);
                                let pairs=feedback;
                                std::thread::spawn(move||{
                                    let catalog=engine.load_catalog();
                                    for pair in pairs {
                                        let result=(||->Result<(Value,Value,Option<String>),String>{
                                            let state=catalog.as_ref().map_err(Clone::clone)?;
                                            let revision=state.get("revision").and_then(|v|
                                                v.as_str().map(str::to_owned)
                                                .or_else(||v.as_u64().map(|n|n.to_string()))
                                            );
                                            let parsed_initial=engine.execute(
                                                ReadOperation::AnalyzeOrder,
                                                json!({
                                                    "raw":pair.original_text,
                                                    "state":state,
                                                    "client":Value::Null
                                                })
                                            )?;
                                            let parsed_corrected=engine.execute(
                                                ReadOperation::AnalyzeOrder,
                                                json!({
                                                    "raw":pair.corrected_text,
                                                    "state":state,
                                                    "client":Value::Null
                                                })
                                            )?;
                                            Ok((parsed_initial,parsed_corrected,revision))
                                        })();
                                        match result {
                                            Ok((initial,corrected,revision))=>{
                                                if let Err(error)=PreviewStore::store_ocr_analysis(
                                                    &pair.id,&initial,&corrected,revision
                                                ){
                                                    let _=PreviewStore::fail_ocr_analysis(
                                                        &pair.id,&error
                                                    );
                                                }
                                            }
                                            Err(error)=>{
                                                let _=PreviewStore::fail_ocr_analysis(
                                                    &pair.id,&error
                                                );
                                            }
                                        }
                                    }
                                });
                            }
                            Ok(())=>{}
                        }
                        // This runs AFTER the append, so even an OCR event
                        // whose dealer was selected before capture is tagged.
                        // Future manual client selection updates earlier
                        // samples by the same unconfirmed receipt ID.
                        if bind_ocr_clients{
                            if let Err(error)=PreviewStore::bind_verified_ocr_clients(&source){
                                let _=updates.send(SaveStatus::FeedbackFailed(error));
                            }
                        }
                        SaveStatus::Saved {
                            revision:next,
                            active_id:source.active_id.clone(),
                            raw:source.raw.clone(),
                            order_type:source.order_type.clone(),
                        }
                    }
                    Ok(_) => SaveStatus::Failed(
                        "원문 저장 revision이 증가하지 않았습니다.".to_owned()
                    ),
                    Err(error) => SaveStatus::Failed(error),
                };
                last_write_ok=!merge_failed&&matches!(&status,SaveStatus::Saved{..});
                let delete_status=deletion.map(|id|SaveStatus::DeleteFinished{
                    id,result:match &status{
                        SaveStatus::Saved{..}=>Ok(()),
                        SaveStatus::Failed(error)=>Err(error.clone()),
                        _=>Err("발주서 삭제 저장 결과를 확인하지 못했습니다.".into()),
                    }
                });
                let _ = updates.send(status);
                if let Some(status)=delete_status{let _=updates.send(status);}
                ctx.request_repaint();
                if shutdown { break; }
            }
        });
        Self { sender, results, thread: Some(worker) }
    }

    /// Lightweight direct-source edit, never a full draft collection clone.
    pub fn queue_source_edit(&self,edit:SourceTextEdit)->Result<(),String>{
        self.sender.send(Command::Edit(edit))
            .map_err(|_| "egui 원문 자동저장 작업이 중단되었습니다.".to_owned())
    }

    pub fn queue_with_feedback(
        &self,source: WorkingSource,feedback:Vec<OcrFeedback>
    ) -> Result<(),String> {
        self.sender.send(Command::Save { source, feedback, image:None })
            .map_err(|_| "egui 원문 자동저장 작업이 중단되었습니다.".to_owned())
    }

    pub(crate) fn queue_image_with_feedback(&self,source:WorkingSource,feedback:Vec<OcrFeedback>,
        image:crate::folder_image_inbox::Candidate)->Result<(),String>{
        self.sender.send(Command::Save{source,feedback,image:Some(image)})
            .map_err(|_|"egui 원문 자동저장 작업이 중단되었습니다.".to_owned())
    }

    pub fn queue_delete(&self,source:WorkingSource,id:String)->Result<(),String>{
        self.sender.send(Command::Delete{source,id})
            .map_err(|_|"egui 원문 자동저장 작업이 중단되었습니다.".to_owned())
    }

    pub(crate) fn queue_recovery(&self,filename:String,
        reply:Sender<Result<DraftRecovery,String>>)->Result<(),String>{
        self.sender.send(Command::Recover{filename,reply})
            .map_err(|_|"발주서 자동저장 작업이 중단되었습니다.".into())
    }

    pub fn is_finished(&self)->bool{
        self.thread.as_ref().is_none_or(|worker|worker.is_finished())
    }

    pub fn try_status(&self) -> Option<SaveStatus> {
        self.results.try_recv().ok()
    }
}

impl Drop for SourceAutosave {
    fn drop(&mut self) {
        // Order-preserving: every queued Save/Edit precedes Shutdown. The worker
        // persists the newest source before it terminates, even on app close.
        let _ = self.sender.send(Command::Shutdown);
        if let Some(worker) = self.thread.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod source_delta_tests{
    use super::*;
    use serde_json::json;

    fn draft(id:&str)->WorkingReception{
        WorkingReception{
            id:id.into(),raw:"old".into(),order_type:"AGENCY".into(),
            source_input_method:None,last_input_method:None,
            analysis_raw:Some("old".into()),
            analysis_evidence:Some(json!({"recipients":[{"id":"r1"}]})),
            analysis_view:Some(json!({"cached":true})),
            client_match:Some(json!({"clientId":"auto"})),
            chat_handle:None,chat_title:None,
            client_id:Some("auto".into()),client_selection:Some("AUTO".into()),
            pricing_preview:Some(json!({"total":42})),
            working_version:None,working_synced:true,
            manual_model:Some(json!({"model":"old"})),
            folder_image_key:None,edit_history:vec![json!({"id":"immutable-audit"})],
        }
    }
    fn snapshot()->WorkingSource{
        WorkingSource{
            raw:"old".into(),order_type:"AGENCY".into(),revision:12,
            active_id:Some("first".into()),
            drafts:vec![draft("first"),draft("second")]
        }
    }
    fn edit(text:&str)->SourceTextEdit{
        SourceTextEdit{
            order_id:"first".into(),raw:text.into(),order_type:"AGENCY".into(),
            source_input_method:Some("DIRECT".into()),
            last_input_method:Some("DIRECT".into())
        }
    }

    #[test]
    fn repeated_keystrokes_only_mutate_active_draft_and_keep_immutable_audit(){
        let mut state=snapshot();
        let untouched=state.drafts[1].clone();
        let mut feedback=Vec::new();
        assert!(!Command::Edit(edit("o")).needs_ocr_client_bind());
        for raw in ["o","or","ord","order"]{
            assert!(merge_command(
                &mut state,&mut feedback,Command::Edit(edit(raw))
            ).unwrap());
        }
        assert_eq!(state.raw,"order");
        assert_eq!(state.revision,12);
        assert_eq!(state.drafts[0].raw,"order");
        assert_eq!(state.drafts[0].source_input_method.as_deref(),Some("DIRECT"));
        assert!(state.drafts[0].analysis_evidence.is_none());
        assert!(state.drafts[0].pricing_preview.is_none());
        assert!(state.drafts[0].manual_model.is_none());
        assert!(state.drafts[0].client_id.is_none());
        assert!(state.drafts[0].client_selection.is_none());
        assert_eq!(state.drafts[0].edit_history[0]["id"],"immutable-audit");
        assert_eq!(state.drafts[1].raw,untouched.raw);
        assert_eq!(state.drafts[1].analysis_evidence,untouched.analysis_evidence);
        assert_eq!(state.drafts[1].pricing_preview,untouched.pricing_preview);
    }

    #[test]
    fn full_snapshot_and_delta_keep_fifo_order_and_ocr_feedback(){
        let mut state=snapshot();
        let mut feedback=Vec::new();
        let correction=OcrFeedback{
            id:"fb".into(),order_id:"first".into(),client_id:None,
            original_text:"O".into(),corrected_text:"o".into(),
            learning_used:false,model_suggestion:None
        };
        let mut full=snapshot();
        full.drafts.push(draft("third"));
        full.drafts[0].client_selection=Some("MANUAL".into());
        full.drafts[0].client_id=Some("staff".into());
        assert!(Command::Save{
            source:full.clone(),feedback:Vec::new(),image:None
        }.needs_ocr_client_bind());
        assert!(merge_command(
            &mut state,&mut feedback,Command::Save{
                source:full,feedback:vec![correction],image:None
            }
        ).unwrap());
        assert!(merge_command(
            &mut state,&mut feedback,Command::Edit(edit("after save"))
        ).unwrap());
        assert_eq!(feedback.len(),1);
        assert_eq!(feedback[0].id,"fb");
        assert_eq!(state.drafts.len(),3);
        assert_eq!(state.drafts[0].raw,"after save");
        assert_eq!(state.drafts[0].client_id.as_deref(),Some("staff"));
        assert_eq!(state.drafts[0].client_selection.as_deref(),Some("MANUAL"));
        assert!(merge_command(
            &mut state,&mut feedback,Command::Save{
                source:snapshot(),feedback:Vec::new(),image:None
            }
        ).unwrap());
        assert_eq!(state.raw,"old","later full snapshot supersedes edits");
        assert_eq!(feedback.len(),1,"OCR feedback survives coalescing");
    }

    #[test]
    fn stale_or_missing_draft_patch_refuses_without_mutating_state(){
        let mut state=snapshot();
        let mut feedback=Vec::new();
        let original=state.drafts[0].raw.clone();
        let mut wrong=edit("new");
        wrong.order_id="missing".into();
        assert!(merge_command(&mut state,&mut feedback,Command::Edit(wrong))
            .is_err());
        assert_eq!(state.raw,"old");
        assert_eq!(state.drafts[0].raw,original);
        state.active_id=Some("missing".into());
        assert!(merge_command(
            &mut state,&mut feedback,Command::Edit(SourceTextEdit{
                order_id:"missing".into(),..edit("new")
            })
        ).is_err());
        assert_eq!(state.raw,"old");
    }

    /// A real worker-thread test, not just a model-level merge assertion.
    /// Only the last source is written despite several queued keystrokes.
    struct MockAutosaveGateway{
        saved:std::sync::Mutex<Vec<WorkingSource>>,
        fail_next:std::sync::atomic::AtomicBool,
    }
    impl BandoGateway for MockAutosaveGateway{
        fn load_catalog(&self)->Result<Value,String>{
            Err("not needed for source-only autosave".into())
        }
        fn load_working_source(&self)->Result<WorkingSource,String>{
            Err("not needed for source-only autosave".into())
        }
        fn save_working_source(&self,source:&WorkingSource)->Result<u64,String>{
            if self.fail_next.swap(false,std::sync::atomic::Ordering::SeqCst){
                return Err("synthetic deletion write failure".into());
            }
            let mut saved=self.saved.lock().unwrap();
            let expected=saved.last().map(|previous|previous.revision+1)
                .unwrap_or(12);
            if source.revision!=expected{
                return Err("source autosave revision conflict".into());
            }
            saved.push(source.clone());
            Ok(expected+1)
        }
        fn execute(
            &self,_op:ReadOperation,_request:Value
        )->Result<Value,String>{
            Err("not needed for source-only autosave".into())
        }
    }

    #[test]
    fn real_worker_coalesces_source_edits_and_flushes_on_drop(){
        let gateway=Arc::new(MockAutosaveGateway{
            saved:std::sync::Mutex::new(Vec::new()),
            fail_next:std::sync::atomic::AtomicBool::new(false),
        });
        let adapter:Arc<dyn BandoGateway>=gateway.clone();
        let worker=SourceAutosave::new(
            adapter,snapshot(),egui::Context::default()
        );
        for text in ["a","ab","abc","완료"]{
            worker.queue_source_edit(edit(text)).unwrap();
        }
        drop(worker);
        let saved=gateway.saved.lock().unwrap();
        assert_eq!(saved.len(),1,"rapid typing must produce one disk commit");
        assert_eq!(saved[0].raw,"완료");
        assert_eq!(saved[0].drafts[0].raw,"완료");
        assert_eq!(saved[0].revision,12);
        assert_eq!(saved[0].drafts[1].raw,"old");
    }

    fn wait_status(worker:&SourceAutosave,delete:bool)->SaveStatus{
        for _ in 0..500{
            while let Some(status)=worker.try_status(){
                if (delete && matches!(&status,SaveStatus::DeleteFinished{..})) ||
                   (!delete && matches!(&status,SaveStatus::Saved{..})){
                    return status;
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("source worker acknowledgement timed out");
    }

    #[test]
    fn failed_delete_is_not_replayed_and_successful_retry_cannot_be_undone_by_stale_save(){
        let gateway=Arc::new(MockAutosaveGateway{
            saved:std::sync::Mutex::new(Vec::new()),
            fail_next:std::sync::atomic::AtomicBool::new(true),
        });
        let adapter:Arc<dyn BandoGateway>=gateway.clone();
        let worker=SourceAutosave::new(adapter,snapshot(),egui::Context::default());
        worker.queue_delete(snapshot(),"first".into()).unwrap();
        assert!(matches!(wait_status(&worker,true),SaveStatus::DeleteFinished{id,result:Err(_)} if id=="first"));
        worker.queue_source_edit(edit("after failure")).unwrap();
        let _=wait_status(&worker,false);
        {
            let saved=gateway.saved.lock().unwrap();
            assert_eq!(saved.len(),1);
            assert_eq!(saved[0].drafts.len(),2);
            assert_eq!(saved[0].drafts[0].raw,"after failure");
        }
        let mut current=snapshot();
        current.raw="after failure".into();
        current.drafts[0].raw=current.raw.clone();
        worker.queue_delete(current.clone(),"first".into()).unwrap();
        assert!(matches!(wait_status(&worker,true),SaveStatus::DeleteFinished{id,result:Ok(())} if id=="first"));
        // This snapshot represents a normal save queued before UI observed
        // the deletion acknowledgement. It may carry unrelated newer edits.
        current.drafts[1].raw="other draft updated".into();
        worker.queue_with_feedback(current,Vec::new()).unwrap();
        let _=wait_status(&worker,false);
        drop(worker);
        let saved=gateway.saved.lock().unwrap();
        assert_eq!(saved.len(),3);
        assert_eq!(saved[1].drafts.len(),1);
        assert_eq!(saved[2].drafts.len(),1);
        assert_eq!(saved[2].drafts[0].id,"second");
        assert_eq!(saved[2].raw,"other draft updated");
        assert_eq!(saved[2].active_id.as_deref(),Some("second"));
    }

    #[test]
    fn committed_delete_filters_stale_snapshots_and_keeps_unrelated_edits(){
        let mut source=snapshot();
        let mut feedback=Vec::new();
        let mut deletion=None;
        let mut committed=std::collections::HashSet::new();
        merge_worker_command(&mut source,&mut feedback,Command::Delete{
            source:snapshot(),id:"first".into()
        },&mut deletion,&committed).unwrap();
        assert_eq!(source.drafts.len(),2,"intent alone cannot remove the draft");
        let mut candidate=source.clone();
        remove_draft(&mut candidate,deletion.as_deref().unwrap());
        assert_eq!(candidate.active_id.as_deref(),Some("second"));
        // A failed attempt discards candidate; the normal snapshot is intact.
        deletion=None;
        merge_worker_command(&mut source,&mut feedback,Command::Edit(edit("after failure")),
            &mut deletion,&committed).unwrap();
        assert_eq!(source.drafts[0].raw,"after failure");
        assert_eq!(source.drafts.len(),2);
        // A successful retry tombstones only the committed identity.
        committed.insert("first".into());
        let mut stale=snapshot();
        stale.drafts[1].raw="unrelated edit".into();
        merge_worker_command(&mut source,&mut feedback,Command::Save{
            source:stale,feedback:Vec::new(),image:None
        },&mut deletion,&committed).unwrap();
        assert_eq!(source.drafts.len(),1);
        assert_eq!(source.active_id.as_deref(),Some("second"));
        assert_eq!(source.raw,"unrelated edit");
    }

    #[test]
    fn shutdown_signal_preserves_last_pending_delta_for_worker_flush(){
        let mut state=snapshot();
        let mut feedback=Vec::new();
        assert!(merge_command(
            &mut state,&mut feedback,Command::Edit(edit("final keystroke"))
        ).unwrap());
        assert!(!merge_command(
            &mut state,&mut feedback,Command::Shutdown
        ).unwrap());
        assert_eq!(state.raw,"final keystroke");
    }
}
