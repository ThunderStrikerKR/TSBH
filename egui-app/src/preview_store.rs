//! Strictly isolated local SQLite storage for egui development.
//! This database is NOT a migration of BANDO HUB's Tauri business database.
//! Never open, import or modify the operational app_state/core_* tables.

use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Value};
use std::{collections::HashSet, fs, path::PathBuf, time::Duration};

const SIGNATURE: &str = "bando-hub-egui-preview-v1";
const SOURCE_LIMIT_BYTES: usize = 2 * 1024 * 1024;

/// Full OCR recognition and employee-approved correction, retained locally
/// for an auditable future pattern-review process. Not an auto-learning rule.
#[derive(Clone, Debug)]
pub struct OcrFeedback {
    pub id: String,
    pub order_id: String,
    /// Verified staff-selected dealer; can be bound later after OCR intake.
    pub client_id: Option<String>,
    pub original_text: String,
    pub corrected_text: String,
    /// Whether the employee enabled local learned suggestions on this review.
    pub learning_used: bool,
    /// Proposed result before employee edits (None if no patterns applied).
    pub model_suggestion: Option<String>,
}

/// One manually verified OCR table-layout example. Source text remains
/// private in the local isolated SQLite database; caller uses it on a
/// background thread and never transmits it to a model service.
#[derive(Clone, Debug)]
pub struct OcrLayoutExample {
    pub order_id:String,
    pub client_id:Option<String>,
    pub original_text:String,
    pub corrected_text:String,
}

/// Compute reproducible, candidate line changes. The two full documents are
/// authoritative: this digest is never treated as an automatic correction.
/// LCS is bounded so pasted 20k-character documents cannot force an
/// unbounded allocation. Large documents retain full text + a fallback digest.
fn correction_changes(before: &str, after: &str) -> Value {
    let old: Vec<&str> = before.split('\n').collect();
    let new: Vec<&str> = after.split('\n').collect();
    let n = old.len();
    let m = new.len();
    if n.saturating_mul(m) > 40_000 {
        return json!({
            "algorithm":"line-lcs-v1", "truncated":true,
            "originalLines":n, "correctedLines":m,
            "same":before==after,
        });
    }
    let mut dp = vec![vec![0usize; m+1]; n+1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if old[i]==new[j] {
                dp[i+1][j+1]+1
            } else {dp[i+1][j].max(dp[i][j+1])};
        }
    }
    let (mut i,mut j)=(0usize,0usize);
    let mut changes=Vec::new();
    while i<n || j<m {
        if i<n && j<m && old[i]==new[j] {
            i+=1; j+=1;
        } else if i<n && (j==m || dp[i+1][j]>=dp[i][j+1]) {
            changes.push(json!({"kind":"delete","originalLine":i+1,
                "before":old[i]}));
            i+=1;
        } else if j<m {
            changes.push(json!({"kind":"insert","correctedLine":j+1,
                "after":new[j]}));
            j+=1;
        }
    }
    json!({"algorithm":"line-lcs-v1","truncated":false,
        "same":before==after,"changes":changes})
}

/// Learnable layout supervision for narrow-table OCR captures.
///
/// Old line-based LCS describes changed lines, but misses the crucial
/// difference between a character error and a hard table-cell wrap.
/// These examples are aligned by non-whitespace characters, so *only* actual
/// line break/space edits become labeled boundaries. A document that also
/// has transcription errors remains intact and is marked unaligned for a
/// later, more capable alignment engine.
fn layout_correction_trace(before:&str,after:&str)->Value{
    fn split(text:&str)->(Vec<char>,Vec<String>){
        let mut characters=Vec::new();
        let mut gaps=vec![String::new()];
        for ch in text.chars(){
            if ch.is_whitespace(){
                gaps.last_mut().expect("initial gap").push(ch);
            }else{
                characters.push(ch);
                gaps.push(String::new());
            }
        }
        (characters,gaps)
    }
    fn shape(text:&str)->Vec<Value>{
        text.lines().take(200).map(|line|{
            let meaningful=line.chars().filter(|c|!c.is_whitespace())
                .take(100).collect::<Vec<_>>();
            json!({
                "widthBucket":match meaningful.len(){
                    0=>0,1=>1,2=>2,3..=5=>3,6..=10=>4,11..=20=>5,_=>6,
                },
                "containsDigits":meaningful.iter().any(|c|c.is_ascii_digit()),
                "containsHangul":meaningful.iter().any(|c|
                    ('가'..='힣').contains(c)),
                "containsHyphen":meaningful.contains(&'-'),
                "containsParentheses":meaningful.contains(&'(')
                    ||meaningful.contains(&')'),
            })
        }).collect()
    }
    let (left_chars,left_gaps)=split(before);
    let (right_chars,right_gaps)=split(after);
    let mut result=json!({
        "schema":"ocr-layout-boundaries-v1",
        "originalLineCount":before.lines().count(),
        "correctedLineCount":after.lines().count(),
        "originalLineShapes":shape(before),
        "contentAligned":left_chars==right_chars,
        "boundaryChanges":[],
        "truncated":false,
    });
    if left_chars!=right_chars {
        return result;
    }
    let mut changes=Vec::new();
    let mut truncated=false;
    for (i,(old,new)) in left_gaps.iter().zip(right_gaps.iter()).enumerate(){
        if old==new {continue;}
        // We deliberately keep no duplicated text here. Original/corrected
        // full documents already support any future re-alignment.
        if changes.len()==2000 {truncated=true;break;}
        changes.push(json!({
            "afterNonWhitespaceChars":i,
            "before":old,
            "after":new,
            "wasLineBreak":old.contains('\n')||old.contains('\r'),
            "isLineBreak":new.contains('\n')||new.contains('\r'),
        }));
    }
    result["boundaryChanges"]=Value::Array(changes);
    result["truncated"]=json!(truncated);
    result
}

/// Key-level delta of the SAME Rust parser on original and corrected
/// OCR text. Full JSON snapshots are retained separately for future audit.
fn compare_ocr_analyses(initial:&Value,corrected:&Value)->Value{
    let mut changed=Vec::<String>::new();
    fn visit(a:&Value,b:&Value,path:&str,depth:usize,changes:&mut Vec<String>){
        if changes.len()>=150 || a==b {return;}
        if depth>=8 {changes.push(path.to_owned());return;}
        if let (Some(x),Some(y))=(a.as_object(),b.as_object()){
            let keys=x.keys().map(String::as_str)
                .chain(y.keys().map(String::as_str))
                .collect::<HashSet<_>>();
            for key in keys {
                if changes.len()>=150 {break;}
                visit(x.get(key).unwrap_or(&Value::Null),
                    y.get(key).unwrap_or(&Value::Null),
                    &format!("{path}/{key}"),depth+1,changes);
            }
        }else if let (Some(x),Some(y))=(a.as_array(),b.as_array()){
            if x.len()!=y.len(){changes.push(format!("{path}/length"));}
            for (i,(a,b)) in x.iter().zip(y.iter()).enumerate(){
                if changes.len()>=150{break;}
                visit(a,b,&format!("{path}/{i}"),depth+1,changes);
            }
        }else {
            changes.push(path.to_owned());
        }
    }
    visit(initial,corrected,"",0,&mut changed);
    changed.sort();
    json!({
        "schema":"ocr-rust-analysis-diff-v1",
        "analysisChanged":initial!=corrected,
        "changedPaths":changed,
        "initialRecipientCount":initial.get("recipients")
            .and_then(Value::as_array).map(Vec::len),
        "correctedRecipientCount":corrected.get("recipients")
            .and_then(Value::as_array).map(Vec::len),
    })
}

#[derive(Clone, Debug)]
pub struct WorkingReception {
    pub id: String,
    pub raw: String,
    pub order_type: String,
    /// Route of the FIRST source content; None means legacy/unknown.
    /// Adding OCR later never overwrites the original route.
    pub source_input_method: Option<String>,
    /// Most recent imported input route, even when sources were appended.
    pub last_input_method: Option<String>,
    /// Rust evidence is valid only for this exact source string.
    pub analysis_raw: Option<String>,
    pub analysis_evidence: Option<Value>,
    /// Display-only native analysis projection; rebuild linked spans from the
    /// exact saved source on restore. No full Order or live catalog is stored.
    pub analysis_view: Option<Value>,
    /// Advisory Rust dealer decision, never a confirmed client assignment.
    pub client_match: Option<Value>,
    /// Verified on each use against the current native chat list.
    pub chat_handle: Option<String>,
    pub chat_title: Option<String>,
    /// Isolated preview selection; never a confirmed order-client edit.
    pub client_id: Option<String>,
    pub client_selection: Option<String>, // AUTO or MANUAL
    /// Small, source-bound pricing/freight result of the real Rust rules.
    /// Never store the native Order or the full live client/state here.
    pub pricing_preview: Option<Value>,
    /// Cross-process CAS token from the native Tauri working-reception row.
    /// This is not an order-confirmation status.
    pub working_version: Option<u64>,
    /// True only when current raw, kind and client match the last native save.
    pub working_synced: bool,
    /// The employee-approved native manual model for THIS exact raw/kind/
    /// dealer. The full Tauri Order and master client details are excluded.
    pub manual_model: Option<Value>,
    /// Persisted snapshots of every employee-applied recipient/item edit.
    /// Kept even if the original source is later replaced or the manual
    /// model is invalidated; the append-only audit table is authoritative.
    pub edit_history: Vec<Value>,
    /// Approved image identity, committed in the same isolated source CAS.
    pub folder_image_key: Option<String>,
}

#[derive(Clone, Debug)]
pub struct WorkingSource {
    pub raw: String,
    pub order_type: String,
    pub revision: u64,
    pub active_id: Option<String>,
    pub drafts: Vec<WorkingReception>,
}

pub struct PreviewStore {
    path: PathBuf,
}

// Never interpret a missing or malformed user-data root relative to the
// launcher's current working directory. Preserve valid existing locations.
fn preview_data_root(local:Option<std::ffi::OsString>,home:Option<std::ffi::OsString>)->Result<PathBuf,String>{
    if let Some(local)=local{
        let path=PathBuf::from(local);
        if !path.is_absolute(){return Err("LOCALAPPDATA 저장 경로가 올바르지 않습니다. 기존 접수 데이터 위치를 확인하세요.".into());}
        return Ok(path);
    }
    if let Some(home)=home{
        let path=PathBuf::from(home);
        if !path.is_absolute(){return Err("HOME 저장 경로가 올바르지 않습니다. 기존 접수 데이터 위치를 확인하세요.".into());}
        return Ok(path.join(".config"));
    }
    Err("egui 전용 DB 저장 폴더를 찾지 못했습니다.".into())
}

// Reject orphan SQLite sidecars instead of silently creating a new primary.
fn prepare_preview_primary(path:&std::path::Path)->Result<bool,String>{
    let existed=match fs::symlink_metadata(path){
        Ok(_)=>true,
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>false,
        Err(_)=>return Err("egui 전용 DB 경로 확인 실패".into()),
    };
    if !existed{
        for suffix in ["-wal","-shm","-journal"]{
            let mut name=path.as_os_str().to_os_string();name.push(suffix);
            match fs::symlink_metadata(PathBuf::from(name)){
                Ok(_)=>return Err("접수·학습 DB가 누락되었습니다. 기존 보조 파일을 보존하고 복구하세요.".into()),
                Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
                Err(_)=>return Err("기존 접수·학습 DB 보조 파일 확인 실패".into()),
            }
        }
        let base=path.parent().ok_or("접수·학습 DB 저장 폴더 오류")?;
        if !bando_data_access::backup_service::list_backups(base)?.is_empty(){
            return Err("접수·학습 DB가 누락되었습니다. 기존 백업을 보존하고 복구하세요.".into())
        }
        fs::OpenOptions::new().write(true).create_new(true).open(path)
            .map_err(|_|"egui 전용 DB 생성 실패")?;
    }
    if let Err(error)=crate::private_storage::protect_sqlite_files(path){
        // Only the new, still empty primary belongs to this attempt.
        if !existed{let _=fs::remove_file(path);}
        return Err(error)
    }
    Ok(existed)
}

fn verify_preview_identity(path:&std::path::Path)->Result<(),String>{
    let conn=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_|"기존 egui 전용 DB 조회 실패")?;
    let signature:Option<String>=conn.query_row(
        "SELECT value FROM preview_meta WHERE key='signature'",[],|r|r.get(0)
    ).optional().map_err(|_|"기존 egui 전용 DB 식별자 확인 실패")?;
    if signature.as_deref()!=Some(SIGNATURE){return Err("egui 전용 DB 식별자가 다릅니다.".into())}
    Ok(())
}

#[cfg(windows)]
fn preview_process_access(base:&std::path::Path,exclusive:bool)->Result<fs::File,String>{
    let path=base.join("preview-access.lock");
    match fs::symlink_metadata(&path){
        Ok(_)=>crate::private_storage::protect_file(&path)?,
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
        Err(_)=>return Err("접수·학습 DB 접근 상태 확인 실패".into()),
    }
    let file=fs::OpenOptions::new().read(true).write(true).create(true)
        .truncate(false).open(&path).map_err(|_|"접수·학습 DB 접근 파일 열기 실패")?;
    crate::private_storage::protect_file(&path)?;
    let locked=if exclusive{file.try_lock()}else{file.try_lock_shared()};
    locked.map_err(|_|"다른 반도허브 실행 또는 DB 복구 작업을 종료한 뒤 다시 시도하세요.")?;
    Ok(file)
}

// Fixed immutable fields precede later enrichment fields.
#[cfg(any(windows,test))]
const OCR_RECORD_COLUMNS:&[&str]=&["id","order_id","original_text","corrected_text","changes_json","recorded_at","learning_used","model_suggestion","layout_trace_json","client_id","initial_analysis_json","corrected_analysis_json","analysis_comparison_json","analysis_status","analysis_error","analyzer_label","catalog_revision","analyzed_at"];
#[cfg(any(windows,test))]
const AUDIT_RECORD_COLUMNS:&[&str]=&["id","order_id","source_raw","initial_analysis_json","before_rows_json","after_rows_json","recorded_at","context_json"];

#[cfg(any(windows,test))]
fn recover_learning_records(current:&mut Connection,backup:&Connection,business:&Connection)->Result<Value,String>{
    let tx=current.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_|"접수·학습 기록 복구를 시작하지 못했습니다.")?;
    PreviewStore::validate_backup(&tx)?;
    let ocr=merge_missing_records(&tx,backup,"ocr_feedback",OCR_RECORD_COLUMNS,8,|_|Ok(true))?;
    let audit=merge_missing_records(&tx,backup,"reception_edit_audit",AUDIT_RECORD_COLUMNS,7,|_|Ok(true))?;
    let source=PreviewStore::read_source(&tx)?;
    let receipts=merge_missing_records(&tx,backup,"folder_image_receipts",
        &["image_key","order_id","accepted_at"],2,|values|{
        use rusqlite::types::Value as SqlValue;
        let (SqlValue::Text(key),SqlValue::Text(owner))=(&values[0],&values[1])
            else{return Err("이미지 접수 기록 형식 오류".into())};
        // A returned receipt is deliberately absent. An older backup
        // cannot resurrect it or overwrite a newer acceptance.
        if PreviewStore::folder_image_returned(&tx,key,owner)?{return Ok(false)}
        let saved=bando_data_access::notification_store::find_image_archive_job(business,&format!("image-return:{owner}"))?;
        if saved.is_some_and(|job|job["phase"]=="return"&&job["archivePending"]==false
            &&job["orderId"].as_str()==Some(owner.as_str())&&job["imageKey"].as_str()==Some(key.as_str())){
            return Ok(false)
        }
        if source.drafts.iter().any(|draft|draft.folder_image_key.as_deref()==Some(key.as_str())&&draft.id!=*owner){
            return Err("현재 발주서와 백업의 이미지 접수 기록이 충돌합니다.".into())
        }
        Ok(true)
    })?;
    tx.commit().map_err(|_|"접수·학습 기록 복구를 확정하지 못했습니다.")?;
    Ok(json!({"ocr":ocr,"audit":audit,"receipts":receipts}))
}

#[cfg(any(windows,test))]
fn merge_missing_records(
    current:&Connection,backup:&Connection,table:&str,columns:&[&str],stable:usize,
    check:impl Fn(&[rusqlite::types::Value])->Result<bool,String>
)->Result<usize,String>{
    use rusqlite::{params_from_iter,types::Value as SqlValue};
    let names=columns.join(",");
    let key=columns[0];
    let placeholders=vec!["?";columns.len()].join(",");
    let select=format!("SELECT {names} FROM {table}");
    let lookup=format!("{select} WHERE {key}=?1");
    let insert=format!("INSERT INTO {table} ({names}) VALUES ({placeholders})");
    let failure=||format!("{table} 기록 복구 실패");
    let mut scan=backup.prepare(&select).map_err(|_|failure())?;
    let mut rows=scan.query([]).map_err(|_|failure())?;
    let mut existing=current.prepare(&lookup).map_err(|_|failure())?;
    let mut write=current.prepare(&insert).map_err(|_|failure())?;
    let read_row=|row:&rusqlite::Row<'_>|{
        (0..columns.len()).map(|i|row.get::<_,SqlValue>(i)).collect::<rusqlite::Result<Vec<_>>>()
    };
    let mut added=0;
    while let Some(row)=rows.next().map_err(|_|failure())?{
        let values=read_row(row).map_err(|_|failure())?;
        if !matches!(&values[0],SqlValue::Text(id) if !id.trim().is_empty()) ||
            !matches!(&values[1],SqlValue::Text(id) if !id.trim().is_empty()){
            return Err(failure());
        }
        if !check(&values)?{continue}
        let previous=existing.query_row([&values[0]],read_row).optional().map_err(|_|failure())?;
        if let Some(previous)=previous{
            if previous[..stable]!=values[..stable]{
                return Err(format!("{table} 동일 기록의 내용이 충돌합니다. 변경하지 않았습니다."));
            }
            // Later analysis, client bindings and optional audit enrichment
            // in the current database must not be rolled back.
            continue;
        }
        write.execute(params_from_iter(values.iter())).map_err(|_|failure())?;
        added+=1;
    }
    Ok(added)
}

impl PreviewStore {
    fn directory() -> Result<PathBuf,String>{
        if crate::business_state::test_launch(){
            return crate::business_state::test_directory("preview");
        }
        let root=preview_data_root(std::env::var_os("LOCALAPPDATA"),std::env::var_os("HOME"))?;
        Ok(root.join("BANDO-HUB-egui-preview"))
    }

    #[cfg(windows)]
    pub(crate) fn process_access()->Result<fs::File,String>{
        let directory=if crate::business_state::test_launch(){
            crate::business_state::test_preview_admission_directory()?
        }else{
            Self::directory()?
        };
        let base=crate::private_storage::private_directory(&directory)?;
        preview_process_access(&base,false)
    }

    // Explicit offline maintenance. Restore missing historical records,
    // never the current draft list, operating DB or image files.
    #[cfg(windows)]
    pub(crate) fn recover_learning_records(filename:&std::ffi::OsStr)->Result<Value,String>{
        if cfg!(debug_assertions)&&!crate::business_state::test_launch(){
            return Err("개발 실행에서는 운영 접수·학습 DB를 복구할 수 없습니다.".into())
        }
        let directory=Self::directory()?;
        if !directory.is_dir(){return Err("기존 접수·학습 DB 저장 폴더 누락".into())}
        let base=crate::private_storage::private_directory(&directory)?;
        let _exclusive=preview_process_access(&base,true)?;
        let selected=bando_data_access::backup_service::list_backups(&base)?
            .into_iter().map(PathBuf::from).find(|p|p.file_name()==Some(filename))
            .ok_or("현재 접수·학습 백업 폴더의 파일 이름을 지정하세요.")?;
        crate::private_storage::protect_sqlite_files(&selected)?;
        let backup=Connection::open_with_flags(&selected,OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_|"접수·학습 백업 조회 실패")?;
        backup.execute_batch("PRAGMA query_only=ON; BEGIN;").map_err(|_|"백업 읽기 시작 실패")?;
        Self::validate_backup(&backup)?;
        let path=base.join("egui-preview.sqlite3");
        crate::private_storage::protect_sqlite_files(&path)?;
        verify_preview_identity(&path)?;
        let mut current=Connection::open_with_flags(&path,OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(|_|"기존 접수·학습 DB 연결 실패")?;
        current.busy_timeout(Duration::from_secs(5)).map_err(|e|e.to_string())?;
        let business=crate::business_state::open_bound_business_connection(OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        business.execute_batch("PRAGMA query_only=ON; BEGIN;")
            .map_err(|_|"운영 이미지 반환 이력 조회 실패")?;
        recover_learning_records(&mut current,&backup,&business)
    }

    pub fn initialize() -> Result<Self, String> {
        Self::initialize_at(Self::directory()?)
    }

    // Isolated fixture for the opt-in image performance audit only.
    #[cfg(all(test,windows))]
    pub(crate) fn image_benchmark_store(directory:PathBuf,count:usize)->Result<Self,String>{
        let store=Self::initialize_at(directory)?;
        let mut conn=store.open_connection()?;
        let tx=conn.transaction().map_err(|e|e.to_string())?;
        {
            let mut stmt=tx.prepare("INSERT INTO folder_image_receipts(image_key,order_id) VALUES(?1,?2)")
                .map_err(|e|e.to_string())?;
            for i in 0..count{
                stmt.execute(rusqlite::params![format!("{i:064x}"),format!("synthetic-{i}")])
                    .map_err(|e|e.to_string())?;
            }
        }
        tx.commit().map_err(|e|e.to_string())?;
        Ok(store)
    }

    fn initialize_at(directory:PathBuf)->Result<Self,String>{
        Self::initialize_open(directory).map(|(store,_)|store)
    }

    // Keep the freshly initialized handle only for this operation.
    fn initialize_open(directory:PathBuf)->Result<(Self,Connection),String>{
        #[cfg(unix)]
        if let Some(parent)=directory.parent(){fs::create_dir_all(parent).map_err(|_|"egui 전용 상위 폴더 생성 실패")?;}
        let directory=crate::private_storage::private_directory(&directory)?;
        let path = directory.join("egui-preview.sqlite3");
        let store = Self { path };
        let existed = prepare_preview_primary(&store.path)?;
        if existed{verify_preview_identity(&store.path)?;}
        let conn = store.open_connection()?;
        if existed {
            let signature: Option<String> = conn.query_row(
                "SELECT name FROM sqlite_master WHERE type='table' AND name='preview_meta'",
                [],
                |r| r.get(0),
            ).optional().map_err(|e| e.to_string())?;
            if signature.is_none() {
                return Err("기존 egui DB 파일의 구조가 다릅니다. 자동 덮어쓰기를 중단했습니다.".into());
            }
            let stored: Option<String> = conn.query_row(
                "SELECT value FROM preview_meta WHERE key='signature'",
                [],
                |r| r.get(0),
            ).optional().map_err(|e| e.to_string())?;
            if stored.as_deref() != Some(SIGNATURE) {
                return Err("egui 전용 DB 식별자가 다릅니다. 자동 마이그레이션하지 않습니다.".into());
            }
        } else {
            let initialization = (|| {
                conn.execute_batch(
                "BEGIN IMMEDIATE;
                 CREATE TABLE preview_meta (
                     key TEXT PRIMARY KEY, value TEXT NOT NULL
                 );
                 CREATE TABLE catalog_snapshot (
                     id INTEGER PRIMARY KEY CHECK(id=1),
                     payload TEXT NOT NULL CHECK(json_valid(payload))
                 );
                 CREATE TABLE working_source (
                     id INTEGER PRIMARY KEY CHECK(id=1),
                     raw TEXT NOT NULL,
                     order_type TEXT NOT NULL DEFAULT 'AGENCY'
                       CHECK(order_type IN ('AGENCY','DEALER','RETAIL')),
                     revision INTEGER NOT NULL CHECK(revision >= 0),
                     active_id TEXT NOT NULL DEFAULT '',
                     drafts_json TEXT NOT NULL DEFAULT '[]' CHECK(json_valid(drafts_json)),
                     updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
                 );"
                ).map_err(|e| e.to_string())?;
                let full: Value = serde_json::from_str(
                    include_str!("../../src-tauri/resources/state-seed.json")
                ).map_err(|e| format!("내장 상품 시드가 손상되었습니다: {e}"))?;
                let catalog = json!({
                    "products": full["products"],
                    "aliases": full["aliases"],
                    "brands": full["brands"],
                });
                if !catalog["products"].is_array() || !catalog["aliases"].is_array() {
                    return Err("내장 상품 목록이 올바르지 않습니다.".into());
                }
                conn.execute(
                    "INSERT INTO preview_meta(key,value) VALUES('signature',?1)",
                    [SIGNATURE],
                ).map_err(|e| e.to_string())?;
                conn.execute(
                    "INSERT INTO catalog_snapshot(id,payload) VALUES(1,?1)",
                    [catalog.to_string()],
                ).map_err(|e| e.to_string())?;
                conn.execute(
                    "INSERT INTO working_source(id,raw,order_type,revision)
                     VALUES(1,'','AGENCY',0)",
                    [],
                ).map_err(|e| e.to_string())?;
                conn.execute_batch("COMMIT;").map_err(|e| e.to_string())?;
                Ok::<_, String>(())
            })();
            if let Err(error) = initialization {
                let _ = conn.execute_batch("ROLLBACK;");
                drop(conn);
                // Only a file that did NOT exist before this initialization
                // can be discarded. Never remove an existing database.
                let _ = fs::remove_file(&store.path);
                return Err(error);
            }
        }
        // Private, append-only OCR verification corpus. Retain BOTH full
        // texts so false correction rules can be independently re-audited.
        // No screenshot, external upload, or runtime model training is stored.
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS ocr_feedback (
                id TEXT PRIMARY KEY,
                order_id TEXT NOT NULL,
                original_text TEXT NOT NULL,
                corrected_text TEXT NOT NULL,
                changes_json TEXT NOT NULL CHECK(json_valid(changes_json)),
                layout_trace_json TEXT CHECK(layout_trace_json IS NULL
                    OR json_valid(layout_trace_json)),
                client_id TEXT,
                recorded_at TEXT NOT NULL DEFAULT
                    (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
                learning_used INTEGER NOT NULL DEFAULT 0,
                model_suggestion TEXT,
                initial_analysis_json TEXT CHECK(initial_analysis_json IS NULL
                    OR json_valid(initial_analysis_json)),
                corrected_analysis_json TEXT CHECK(corrected_analysis_json IS NULL
                    OR json_valid(corrected_analysis_json)),
                analysis_comparison_json TEXT CHECK(analysis_comparison_json IS NULL
                    OR json_valid(analysis_comparison_json)),
                analysis_status TEXT NOT NULL DEFAULT 'pending',
                analysis_error TEXT,
                analyzer_label TEXT,
                catalog_revision TEXT,
                analyzed_at TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_ocr_feedback_order
                ON ocr_feedback(order_id,recorded_at);"
        ).map_err(|e| format!("OCR 정정 이력 테이블 준비 실패: {e}"))?;
        // Immutable change records are committed in the SAME CAS transaction
        // as the corrected working reception. Deleting a draft does not erase
        // its previously accepted employee edit history.
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS reception_edit_audit (
                id TEXT PRIMARY KEY,
                order_id TEXT NOT NULL,
                source_raw TEXT NOT NULL,
                initial_analysis_json TEXT NOT NULL CHECK(json_valid(initial_analysis_json)),
                before_rows_json TEXT NOT NULL CHECK(json_valid(before_rows_json)),
                after_rows_json TEXT NOT NULL CHECK(json_valid(after_rows_json)),
                recorded_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_reception_edit_audit_order
                ON reception_edit_audit(order_id,recorded_at,id);"
        ).map_err(|e|format!("수취인/품목 수정 감사 테이블 준비 실패: {e}"))?;
        ensure_reception_audit_context(&conn)?;
        ensure_folder_image_receipts(&conn)?;
        // Non-destructive migration of corpus rows already collected by
        // earlier 65th-session builds; NEVER drop original/corrected text.
        let mut stmt=conn.prepare("PRAGMA table_info(ocr_feedback)")
            .map_err(|e|e.to_string())?;
        let columns=stmt.query_map([],|row|row.get::<_,String>(1))
            .map_err(|e|e.to_string())?
            .collect::<Result<HashSet<_>,_>>().map_err(|e|e.to_string())?;
        drop(stmt);
        let additions=[
            ("layout_trace_json","TEXT"),
            ("client_id","TEXT"),
            ("learning_used","INTEGER NOT NULL DEFAULT 0"),
            ("model_suggestion","TEXT"),
            ("initial_analysis_json","TEXT"),
            ("corrected_analysis_json","TEXT"),
            ("analysis_comparison_json","TEXT"),
            ("analysis_status","TEXT NOT NULL DEFAULT 'pending'"),
            ("analysis_error","TEXT"),
            ("analyzer_label","TEXT"),
            ("catalog_revision","TEXT"),
            ("analyzed_at","TEXT"),
        ];
        for (name,definition) in additions {
            if !columns.contains(name) {
                conn.execute_batch(&format!(
                    "ALTER TABLE ocr_feedback ADD COLUMN {name} {definition}"
                )).map_err(|e|format!("OCR 학습 이력 확장 실패 ({name}): {e}"))?;
            }
        }
        // Form learning is always scoped to an explicitly confirmed client.
        // Index after the non-destructive client_id migration so older local
        // preview databases remain compatible.
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_ocr_feedback_client_form
                ON ocr_feedback(client_id,recorded_at,id);"
        ).map_err(|e|format!("거래처별 OCR 양식 학습 인덱스 준비 실패: {e}"))?;
        // Incrementally backfill table-layout labels for legacy corpus rows.
        // Full OCR text stays byte-for-byte unchanged, so older employee
        // corrections remain useful when the experimental model evolves.
        // A bounded batch prevents a large old corpus from stalling startup.
        let mut pending_stmt=conn.prepare(
            "SELECT id,original_text,corrected_text FROM ocr_feedback
             WHERE layout_trace_json IS NULL
             ORDER BY recorded_at,id LIMIT 100"
        ).map_err(|e|e.to_string())?;
        let pending=pending_stmt.query_map([],|row|Ok((
            row.get::<_,String>(0)?,
            row.get::<_,String>(1)?,
            row.get::<_,String>(2)?,
        ))).map_err(|e|e.to_string())?
            .collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
        drop(pending_stmt);
        for (id,initial,corrected) in pending {
            let layout=layout_correction_trace(&initial,&corrected).to_string();
            conn.execute(
                "UPDATE ocr_feedback SET layout_trace_json=?2
                 WHERE id=?1 AND layout_trace_json IS NULL",
                params![id,layout],
            ).map_err(|e|format!("기존 OCR 줄바꿈 학습 이력 보강 실패: {e}"))?;
        }
        // Non-destructive migration of the isolated egui preview database.
        // Never touch Tauri operational tables or truncate an existing source.
        let mut stmt = conn.prepare("PRAGMA table_info(working_source)")
            .map_err(|e| e.to_string())?;
        let columns = stmt.query_map([], |row| row.get::<_, String>(1))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
        drop(stmt);
        if !columns.iter().any(|name| name == "order_type") {
            conn.execute_batch(
                "ALTER TABLE working_source ADD COLUMN order_type TEXT
                 NOT NULL DEFAULT 'AGENCY'
                 CHECK(order_type IN ('AGENCY','DEALER','RETAIL'))"
            ).map_err(|e| format!("egui 접수 유형 마이그레이션 실패: {e}"))?;
        }
        if !columns.iter().any(|name| name == "active_id") {
            conn.execute_batch(
                "ALTER TABLE working_source ADD COLUMN active_id TEXT NOT NULL DEFAULT ''"
            ).map_err(|e| format!("egui 활성 접수 마이그레이션 실패: {e}"))?;
        }
        if !columns.iter().any(|name| name == "drafts_json") {
            conn.execute_batch(
                "ALTER TABLE working_source ADD COLUMN drafts_json TEXT NOT NULL DEFAULT '[]'"
            ).map_err(|e| format!("egui 접수 목록 마이그레이션 실패: {e}"))?;
        }
        // SQLite cannot alter a CHECK constraint. Rebuild only this private
        // singleton table atomically, retaining every column and value.
        let source_schema:String=conn.query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='working_source'",
            [],|r|r.get(0)
        ).map_err(|e|e.to_string())?;
        if source_schema.contains("CHECK(order_type IN ('AGENCY','DEALER'))"){
            let next_schema=source_schema.replacen("CHECK(order_type IN ('AGENCY','DEALER'))",
                "CHECK(order_type IN ('AGENCY','DEALER','RETAIL'))",1);
            let next_schema=next_schema.replacen("working_source","working_source_retail_next",1);
            let migrate=(||->Result<(),String>{
                conn.execute_batch("BEGIN IMMEDIATE;").map_err(|e|e.to_string())?;
                conn.execute_batch(&next_schema).map_err(|e|e.to_string())?;
                conn.execute_batch("INSERT INTO working_source_retail_next SELECT * FROM working_source;
                    DROP TABLE working_source;
                    ALTER TABLE working_source_retail_next RENAME TO working_source;
                    COMMIT;").map_err(|e|e.to_string())
            })();
            if let Err(error)=migrate{
                let _=conn.execute_batch("ROLLBACK;");
                return Err(format!("직접발송 접수 저장소 마이그레이션 실패: {error}"));
            }
        }
        // Preserve the fresh permission check formerly performed by reopening.
        crate::private_storage::protect_sqlite_files(&store.path)?;
        Ok((store,conn))
    }

    fn open_connection(&self) -> Result<Connection, String> {
        crate::private_storage::protect_sqlite_files(&self.path)?;
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE;
        let conn = Connection::open_with_flags(&self.path, flags)
            .map_err(|e| format!("egui 전용 SQLite 접근 오류: {e}"))?;
        conn.busy_timeout(Duration::from_secs(5)).map_err(|e| e.to_string())?;
        conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")
            .map_err(|e| e.to_string())?;
        Ok(conn)
    }

    pub fn load_catalog(&self) -> Result<Value, String> {
        let conn = self.open_connection()?;
        let serialized: String = conn.query_row(
            "SELECT payload FROM catalog_snapshot WHERE id=1", [], |r| r.get(0)
        ).map_err(|e| format!("egui 카탈로그를 읽지 못했습니다: {e}"))?;
        let catalog: Value = serde_json::from_str(&serialized)
            .map_err(|e| format!("egui 카탈로그 JSON 오류: {e}"))?;
        if !catalog["products"].is_array()
            || !catalog["aliases"].is_array()
            || !catalog["brands"].is_array()
        {
            return Err("egui 상품·별칭·브랜드 데이터 형식이 올바르지 않습니다.".into());
        }
        Ok(catalog)
    }

    pub(crate) fn load_initialized_source()->Result<WorkingSource,String>{
        let (_,conn)=Self::initialize_open(Self::directory()?)?;
        Self::read_source(&conn)
    }

    #[cfg(test)]
    pub fn load_source(&self) -> Result<WorkingSource, String> {
        let conn = self.open_connection()?;
        Self::read_source(&conn)
    }

    pub(crate) fn read_source(conn:&Connection)->Result<WorkingSource,String>{
        let (raw, order_type, rev, active, encoded): (String, String, i64, String, String) =
            conn.query_row(
                "SELECT raw,order_type,revision,active_id,drafts_json
                 FROM working_source WHERE id=1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            ).map_err(|e| format!("egui 접수 원문을 복원하지 못했습니다: {e}"))?;
        if !matches!(order_type.as_str(), "AGENCY" | "DEALER" | "RETAIL") {
            return Err("egui 저장된 접수 유형이 잘못되었습니다.".into());
        }
        let revision = u64::try_from(rev)
            .map_err(|_| "egui 저장 revision이 잘못되었습니다.".to_owned())?;
        let values: Value = serde_json::from_str(&encoded)
            .map_err(|e| format!("egui 접수 목록 형식 오류: {e}"))?;
        let rows = values.as_array()
            .ok_or("egui 접수 목록은 JSON 배열이어야 합니다.")?;
        let mut drafts = Vec::with_capacity(rows.len());
        for row in rows {
            let id = row.get("id").and_then(Value::as_str)
                .filter(|id| !id.trim().is_empty())
                .ok_or("저장된 접수 ID가 잘못되었습니다.")?;
            let source = row.get("raw").and_then(Value::as_str)
                .ok_or("저장된 접수 원문이 잘못되었습니다.")?;
            let kind = row.get("orderType").and_then(Value::as_str)
                .ok_or("저장된 접수 유형이 잘못되었습니다.")?;
            if !matches!(kind, "AGENCY" | "DEALER" | "RETAIL") {
                return Err("저장된 접수 유형이 잘못되었습니다.".into());
            }
            let analysis_raw = row.get("analysisRaw").and_then(Value::as_str)
                .map(str::to_owned);
            let analysis_evidence = row.get("analysisEvidence")
                .filter(|value| !value.is_null()).cloned();
            let client_match = row.get("clientMatch")
                .filter(|value| !value.is_null()).cloned();
            drafts.push(WorkingReception {
                id: id.to_owned(), raw: source.to_owned(), order_type: kind.to_owned(),
                source_input_method: row.get("sourceInputMethod").and_then(Value::as_str).map(str::to_owned),
                last_input_method: row.get("lastInputMethod").and_then(Value::as_str).map(str::to_owned),
                analysis_raw, analysis_evidence,
                analysis_view: row.get("analysisView").filter(|v|!v.is_null()).cloned(),
                client_match,
                chat_handle: row.get("chatHandle").and_then(Value::as_str).map(str::to_owned),
                chat_title: row.get("chatTitle").and_then(Value::as_str).map(str::to_owned),
                client_id: row.get("clientId").and_then(Value::as_str).map(str::to_owned),
                client_selection: row.get("clientSelection").and_then(Value::as_str).map(str::to_owned),
                pricing_preview: row.get("pricingPreview").filter(|v| !v.is_null()).cloned(),
                working_version: row.get("workingVersion").and_then(Value::as_u64),
                working_synced: row.get("workingSynced").and_then(Value::as_bool).unwrap_or(false),
                manual_model: row.get("manualModel").filter(|v|!v.is_null()).cloned(),
                folder_image_key:row.get("folderImageKey").and_then(Value::as_str).map(str::to_owned),
                edit_history: row.get("editHistory").and_then(Value::as_array)
                    .cloned().unwrap_or_default(),
            });
        }
        // Preserve a previous single-source editing session without changing
        // its SQLite row. A subsequent explicit edit migrates it atomically.
        if drafts.is_empty() && !raw.is_empty() {
            drafts.push(WorkingReception {
                id: "legacy-working-source".into(),
                raw: raw.clone(), order_type: order_type.clone(),
                source_input_method: None, last_input_method: None,
                analysis_raw: None, analysis_evidence: None, analysis_view:None,
                client_match: None,
                chat_handle: None, chat_title: None,
                client_id: None, client_selection: None, pricing_preview: None,
                working_version: None, working_synced: false, manual_model: None,
                folder_image_key:None,edit_history: Vec::new(),
            });
        }
        let active_id = if !active.is_empty() {
            Some(active)
        } else {
            drafts.first().map(|item| item.id.clone())
        };
        let result = WorkingSource { raw, order_type, revision, active_id, drafts };
        validate_source(&result)?;
        Ok(result)
    }

    /// This receipt is independent of the inbox file and survives draft removal.
    pub(crate) fn existing_image_connection()->Result<Connection,String>{
        Self::open_existing_image_connection(OpenFlags::SQLITE_OPEN_READ_WRITE)
    }

    pub(crate) fn existing_image_read_connection()->Result<Connection,String>{
        Self::open_existing_image_connection(OpenFlags::SQLITE_OPEN_READ_ONLY)
    }

    fn open_existing_image_connection(flags:OpenFlags)->Result<Connection,String>{
        let directory=Self::directory()?;
        if !directory.is_dir(){return Err("기존 접수·학습 DB 저장 폴더 누락".into())}
        let base=crate::private_storage::private_directory(&directory)?;
        let path=base.join("egui-preview.sqlite3");
        crate::private_storage::protect_sqlite_files(&path)?;
        if flags==OpenFlags::SQLITE_OPEN_READ_WRITE{verify_preview_identity(&path)?;}
        let conn=Connection::open_with_flags(&path,flags)
            .map_err(|_|"기존 접수·학습 DB 연결 실패")?;
        conn.busy_timeout(Duration::from_secs(5)).map_err(|e|e.to_string())?;
        if flags==OpenFlags::SQLITE_OPEN_READ_ONLY{
            conn.execute_batch("PRAGMA query_only=ON;").map_err(|e|e.to_string())?;
            let signature:String=conn.query_row("SELECT value FROM preview_meta WHERE key='signature'",[],|r|r.get(0))
                .map_err(|_|"기존 egui 전용 DB 식별자 확인 실패")?;
            if signature!=SIGNATURE{return Err("egui 전용 DB 식별자가 다릅니다.".into())}
        }
        Ok(conn)
    }

    pub(crate) fn owns_folder_image(conn:&Connection,key:&str,id:&str)->Result<bool,String>{
        conn.query_row("SELECT EXISTS(SELECT 1 FROM folder_image_receipts WHERE image_key=?1 AND order_id=?2)",
            params![key,id],|row|row.get(0)).map_err(|e|e.to_string())
    }

    pub(crate) fn pending_image_stages(conn:&Connection)->Result<Vec<Value>,String>{
        let mut stmt=conn.prepare("SELECT value FROM preview_meta WHERE key LIKE 'image-stage:%'").map_err(|e|e.to_string())?;
        let rows=stmt.query_map([],|r|r.get::<_,String>(0)).map_err(|e|e.to_string())?;
        rows.map(|row|serde_json::from_str(&row.map_err(|e|e.to_string())?).map_err(|e|e.to_string())).collect()
    }

    pub(crate) fn pending_image_returns(conn:&Connection)->Result<Vec<(String,String)>,String>{
        let mut stmt=conn.prepare("SELECT substr(key,14),value FROM preview_meta WHERE key LIKE 'image-return:%'").map_err(|e|e.to_string())?;
        let rows=stmt.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map_err(|e|e.to_string())?;
        rows.map(|row|row.map_err(|e|e.to_string())).collect()
    }

    pub(crate) fn pending_image_stages_for(conn:&Connection,ids:&[&str])->Result<Vec<Value>,String>{
        if ids.is_empty(){return Ok(Vec::new())}
        let ids=serde_json::to_string(ids).map_err(|e|e.to_string())?;
        let mut stmt=conn.prepare("SELECT value FROM preview_meta WHERE key IN
            (SELECT 'image-stage:'||value FROM json_each(?1))").map_err(|e|e.to_string())?;
        let rows=stmt.query_map([ids],|r|r.get::<_,String>(0)).map_err(|e|e.to_string())?;
        rows.map(|row|serde_json::from_str(&row.map_err(|e|e.to_string())?).map_err(|e|e.to_string())).collect()
    }

    pub(crate) fn pending_image_stage(conn:&Connection,id:&str)->Result<Option<Value>,String>{
        let raw:Option<String>=conn.query_row("SELECT value FROM preview_meta WHERE key=?1",
            [format!("image-stage:{id}")],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
        raw.map(|s|serde_json::from_str(&s).map_err(|e|e.to_string())).transpose()
    }

    pub(crate) fn pending_image_return(conn:&Connection,key:&str,id:&str)->Result<bool,String>{
        conn.query_row("SELECT EXISTS(SELECT 1 FROM preview_meta WHERE key=?1 AND value=?2)",
            params![format!("image-return:{id}"),key],|row|row.get(0)).map_err(|e|e.to_string())
    }

    pub(crate) fn folder_image_returned(conn:&Connection,key:&str,id:&str)->Result<bool,String>{
        conn.query_row("SELECT EXISTS(SELECT 1 FROM preview_meta WHERE key=?1 AND value=?2)",
            params![format!("image-returned:{id}"),key],|row|row.get(0)).map_err(|e|e.to_string())
    }

    pub(crate) fn release_returned_image(conn:&mut Connection,key:&str,id:&str)->Result<(),String>{
        let tx=conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e|e.to_string())?;
        if Self::read_source(&tx)?.drafts.iter().any(|row|row.id==id){
            return Err("발주서가 아직 접수 목록에 있습니다.".into())
        }
        if Self::folder_image_returned(&tx,key,id)?{return Ok(())}
        if !Self::pending_image_return(&tx,key,id)? || !Self::owns_folder_image(&tx,key,id)?{
            return Err("이미지 반환 소유권을 확인하지 못했습니다.".into())
        }
        let changed=tx.execute("INSERT OR IGNORE INTO preview_meta(key,value) VALUES(?1,?2)",
            params![format!("image-returned:{id}"),key]).map_err(|e|e.to_string())?;
        if changed!=1{return Err("기존 이미지 반환 기록 충돌".into())}
        tx.execute("DELETE FROM folder_image_receipts WHERE image_key=?1 AND order_id=?2",
            params![key,id]).map_err(|e|e.to_string())?;
        tx.execute("DELETE FROM preview_meta WHERE key=?1 AND value=?2",
            params![format!("image-return:{id}"),key]).map_err(|e|e.to_string())?;
        Self::complete_image_stage(&tx,id,key)?;
        tx.commit().map_err(|e|e.to_string())
    }

    pub(crate) fn complete_image_stage(conn:&Connection,id:&str,key:&str)->Result<(),String>{
        conn.execute("DELETE FROM preview_meta WHERE key=?1 AND json_extract(value,'$.imageKey')=?2",
            params![format!("image-stage:{id}"),key]).map_err(|e|e.to_string())?;
        Ok(())
    }

    #[cfg(any(windows,test))]
    pub(crate) fn folder_image_accepted(&self,key:&str)->Result<bool,String>{
        let conn=self.open_connection()?;
        conn.query_row("SELECT EXISTS(SELECT 1 FROM folder_image_receipts WHERE image_key=?1)",[key],|row|row.get(0))
            .map_err(|e|e.to_string())
    }

    /// Atomically persist the complete unconfirmed reception workspace.
    /// This never changes the Tauri ledger or marks a receipt confirmed.
    pub(crate) fn save_initialized_source(source:&WorkingSource,deleted:Option<&str>,
        images:&[(String,crate::folder_image_inbox::Candidate)])->Result<u64,String>{
        let (_,conn)=Self::initialize_open(Self::directory()?)?;
        Self::save_source_using(source,deleted,images,||Ok(conn))
    }

    #[cfg(test)]
    pub fn save_source(&self, source: &WorkingSource) -> Result<u64, String> {
        self.save_source_with_images(source,None,&[])
    }

    #[cfg(test)]
    pub(crate) fn save_source_with_images(&self,source:&WorkingSource,deleted:Option<&str>,
        images:&[(String,crate::folder_image_inbox::Candidate)])->Result<u64,String>{
        Self::save_source_using(source,deleted,images,||self.open_connection())
    }

    fn save_source_using(source:&WorkingSource,deleted:Option<&str>,
        images:&[(String,crate::folder_image_inbox::Candidate)],
        open:impl FnOnce()->Result<Connection,String>)->Result<u64,String>{
        validate_source(source)?;
        if deleted.is_some_and(|id|source.drafts.iter().any(|row|row.id==id)){
            return Err("삭제 대상 발주서가 저장 목록에 남아 있습니다.".into())
        }
        let expected = i64::try_from(source.revision)
            .map_err(|_| "egui 접수 저장 revision 범위를 초과했습니다.".to_owned())?;
        let next = expected.checked_add(1).ok_or("egui 접수 revision 한도 초과")?;
        let payload = Value::Array(source.drafts.iter().map(|item| json!({
            "id": item.id,
            "raw": item.raw,
            "orderType": item.order_type,
            "sourceInputMethod": item.source_input_method,
            "lastInputMethod": item.last_input_method,
            "analysisRaw": item.analysis_raw,
            "analysisEvidence": item.analysis_evidence,
            "analysisView": item.analysis_view,
            "clientMatch": item.client_match,
            "chatHandle": item.chat_handle,
            "chatTitle": item.chat_title,
            "clientId": item.client_id,
            "clientSelection": item.client_selection,
            "pricingPreview": item.pricing_preview,
            "workingVersion": item.working_version,
            "workingSynced": item.working_synced,
            "manualModel": item.manual_model,
            "editHistory": item.edit_history,
            "folderImageKey": item.folder_image_key,
        })).collect());
        let encoded = payload.to_string();
        let mut conn = open()?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let affected = tx.execute(
            "UPDATE working_source SET raw=?1,order_type=?2,revision=?3,
             active_id=?4,drafts_json=?5,updated_at=CURRENT_TIMESTAMP
             WHERE id=1 AND revision=?6",
            params![
                source.raw, source.order_type, next,
                source.active_id.as_deref().unwrap_or(""), encoded, expected
            ],
        ).map_err(|e| format!("egui 접수 목록 저장 실패: {e}"))?;
        if affected != 1 {
            return Err("다른 egui 창에서 원문이 변경됐습니다. 저장을 덮어쓰지 않았습니다.".into());
        }
        // Commit local image intentions with the exact source CAS. No file
        // movement, operating DB access or archive lock in this transaction.
        if let Some(id)=deleted{
            tx.execute("INSERT OR IGNORE INTO preview_meta(key,value)
                SELECT ?1,image_key FROM folder_image_receipts WHERE order_id=?2",
                params![format!("image-return:{id}"),id]).map_err(|e|e.to_string())?;
        }
        for (id,image) in images{
            if !source.drafts.iter().any(|row|row.id==*id&&row.folder_image_key.as_deref()==Some(image.key.as_str())){
                return Err("발주 이미지와 저장 대상이 일치하지 않습니다.".into())
            }
            let key=format!("image-stage:{id}");
            let intent=json!({"orderId":id,"imageKey":image.key,"inbox":image.inbox(),
                "sourcePath":image.source_path(),"day":chrono::Local::now().format("%Y-%m-%d").to_string()});
            tx.execute("INSERT OR IGNORE INTO preview_meta(key,value) VALUES(?1,?2)",
                params![key,intent.to_string()]).map_err(|e|e.to_string())?;
            let saved:String=tx.query_row("SELECT value FROM preview_meta WHERE key=?1",[&key],|r|r.get(0))
                .map_err(|e|e.to_string())?;
            let saved:Value=serde_json::from_str(&saved).map_err(|_|"기존 이미지 작업 기록 형식 오류")?;
            if ["orderId","imageKey","inbox","sourcePath"].iter().any(|field|saved[*field]!=intent[*field]){
                return Err("기존 이미지 작업 기록과 충돌합니다.".into())
            }
        }
        // Only audit snapshots submitted with a successful source CAS may
        // become durable. INSERT OR IGNORE makes retry/coalescing idempotent.
        // A saved audit is never deleted when an employee deletes the draft.
        for receipt in &source.drafts {
            if let Some(key)=receipt.folder_image_key.as_deref().filter(|_|!receipt.raw.trim().is_empty()){
                ensure_folder_image_receipts(&tx)?;
                tx.execute("INSERT OR IGNORE INTO folder_image_receipts(image_key,order_id) VALUES (?1,?2)",
                    params![key,receipt.id]).map_err(|e|e.to_string())?;
                let owner:String=tx.query_row("SELECT order_id FROM folder_image_receipts WHERE image_key=?1",
                    [key],|row|row.get(0)).map_err(|e|e.to_string())?;
                if owner!=receipt.id{return Err("이미 접수된 이미지입니다. 기존 접수 내역을 확인하세요.".into());}
            }
            for event in &receipt.edit_history {
                tx.execute(
                    "INSERT OR IGNORE INTO reception_edit_audit
                     (id,order_id,source_raw,initial_analysis_json,
                      before_rows_json,after_rows_json,recorded_at,context_json)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                    params![
                        event["id"].as_str().unwrap_or(""),
                        receipt.id.as_str(),
                        event["sourceRaw"].as_str().unwrap_or(""),
                        event["initialAnalysis"].to_string(),
                        event["beforeRows"].to_string(),
                        event["afterRows"].to_string(),
                        event["at"].as_str().unwrap_or(""),
                        event.get("context").filter(|v|!v.is_null()).map(Value::to_string)
                    ],
                ).map_err(|e|format!("수취인/품목 수정 감사 이력 저장 실패: {e}"))?;
            }
        }
        tx.commit().map_err(|e| format!("egui 접수 목록 저장 확정 실패: {e}"))?;
        Ok(next as u64)
    }

    /// Commit approved OCR comparisons only AFTER the reception source was
    /// successfully persisted. A stable UUID makes worker retries idempotent.
    pub fn append_ocr_feedback(samples: &[OcrFeedback]) -> Result<(), String> {
        if samples.is_empty() {return Ok(());}
        let store = Self::initialize()?;
        let mut conn = store.open_connection()?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for sample in samples {
            if sample.id.trim().is_empty() || sample.order_id.trim().is_empty() ||
                sample.original_text.trim().is_empty() ||
                sample.corrected_text.trim().is_empty() ||
                sample.original_text.chars().count()>20_000 ||
                sample.corrected_text.chars().count()>20_000 {
                return Err("OCR 학습용 원문·정정문 자료가 유효하지 않습니다.".into());
            }
            let changes=correction_changes(
                &sample.original_text,&sample.corrected_text
            ).to_string();
            let layout_trace=layout_correction_trace(
                &sample.original_text,&sample.corrected_text
            ).to_string();
            tx.execute(
                "INSERT OR IGNORE INTO ocr_feedback
                 (id,order_id,original_text,corrected_text,changes_json,
                  layout_trace_json,client_id,learning_used,model_suggestion)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![sample.id,sample.order_id,sample.original_text,
                    sample.corrected_text,changes,layout_trace,
                    sample.client_id,i64::from(sample.learning_used),
                    sample.model_suggestion],
            ).map_err(|e| format!("OCR 정정 이력 저장 실패: {e}"))?;
        }
        tx.commit().map_err(|e| format!("OCR 정정 이력 확정 실패: {e}"))
    }

    /// Enrich existing OCR pairs after a staff member explicitly assigns
    /// the dealer. The record may predate client selection; do not guess
    /// its origin from OCR text or an unconfirmed client suggestion.
    pub fn bind_verified_ocr_clients(source:&WorkingSource)->Result<(),String>{
        let verified=source.drafts.iter().filter_map(|row|{
            if row.client_selection.as_deref()!=Some("MANUAL"){
                return None;
            }
            Some((row.id.as_str(),row.client_id.as_deref()?))
        }).collect::<Vec<_>>();
        if verified.is_empty(){return Ok(());}
        let store=Self::initialize()?;
        let mut conn=store.open_connection()?;
        let tx=conn.transaction().map_err(|e|e.to_string())?;
        for (receipt_id,client_id) in verified{
            tx.execute("UPDATE ocr_feedback SET client_id=?2 WHERE order_id=?1",
                params![receipt_id,client_id])
                .map_err(|e|format!("OCR 양식 거래처 연결 실패: {e}"))?;
        }
        tx.commit().map_err(|e|e.to_string())
    }

    /// Candidate examples for the optional local pattern learner. Samples
    /// accepted unchanged from a model proposal are excluded so predictions
    /// cannot reinforce themselves as independent employee corrections.
    pub fn list_ocr_feedback(limit: usize) -> Result<Vec<(String,String,String,String)>,String> {
        let store=Self::initialize()?;
        let conn=store.open_connection()?;
        let mut stmt=conn.prepare(
            "SELECT id,order_id,original_text,corrected_text
             FROM ocr_feedback
             WHERE learning_used=0 OR model_suggestion IS NULL
                 OR corrected_text<>model_suggestion
             ORDER BY recorded_at DESC,id DESC LIMIT ?1"
        ).map_err(|e|e.to_string())?;
        let rows=stmt.query_map([limit.min(1000) as i64],|row|Ok((
            row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?
        ))).map_err(|e|e.to_string())?;
        rows.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())
    }

    /// Retrieve ONLY a confirmed client's form examples. A global LIMIT
    /// would starve infrequent clients when the shared OCR corpus grows.
    /// Unverified dealer associations and predictions accepted without an
    /// independent human correction cannot teach that client's layout.
    pub fn list_ocr_layout_examples_for_client(
        client_id:&str,limit:usize
    )->Result<Vec<OcrLayoutExample>,String>{
        if client_id.trim().is_empty(){return Ok(Vec::new());}
        let store=Self::initialize()?;
        let conn=store.open_connection()?;
        let mut stmt=conn.prepare(
            "SELECT order_id,client_id,original_text,corrected_text
             FROM ocr_feedback
             WHERE client_id=?1
               AND (learning_used=0 OR model_suggestion IS NULL
                 OR corrected_text<>model_suggestion)
               AND layout_trace_json IS NOT NULL
             ORDER BY recorded_at DESC,id DESC LIMIT ?2"
        ).map_err(|e|e.to_string())?;
        let rows=stmt.query_map(
            params![client_id,limit.min(1000) as i64],
            |row|Ok(OcrLayoutExample{
                order_id:row.get(0)?,
                client_id:row.get(1)?,
                original_text:row.get(2)?,
                corrected_text:row.get(3)?,
            })
        ).map_err(|e|e.to_string())?;
        rows.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())
    }

    /// Store BOTH Rust-order-analysis snapshots and their structured
    /// difference. A future engine version can re-run either original text.
    /// This local artifact is independent from the employee's approved order.
    pub fn store_ocr_analysis(
        id:&str,initial:&Value,corrected:&Value,catalog_revision:Option<String>
    )->Result<(),String>{
        let store=Self::initialize()?;
        let conn=store.open_connection()?;
        let diff=compare_ocr_analyses(initial,corrected);
        conn.execute(
            "UPDATE ocr_feedback SET initial_analysis_json=?2,
             corrected_analysis_json=?3,analysis_comparison_json=?4,
             analysis_status='complete',analysis_error=NULL,
             analyzer_label='rust.analyze_order',
             catalog_revision=?5,
             analyzed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
             WHERE id=?1",
            params![id,initial.to_string(),corrected.to_string(),
                diff.to_string(),catalog_revision],
        ).map_err(|e|format!("OCR 양쪽 분석 결과 저장 실패: {e}"))?;
        Ok(())
    }

    /// Preserve full originals even when analysis cannot run. Failures
    /// are visible to future reprocessing; reception stays unaffected.
    pub fn fail_ocr_analysis(id:&str,error:&str)->Result<(),String>{
        let store=Self::initialize()?;
        let conn=store.open_connection()?;
        conn.execute(
            "UPDATE ocr_feedback SET analysis_status='failed',
             analysis_error=?2,analyzer_label='rust.analyze_order',
             analyzed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
             WHERE id=?1",
            params![id,error.chars().take(1000).collect::<String>()],
        ).map_err(|e|format!("OCR 분석 실패 이력 저장 실패: {e}"))?;
        Ok(())
    }

    // Read the existing isolated audit DB without initializing or migrating it.
    pub(crate) fn read_reception_audit_page(query:&Value)->Result<Value,String>{
        let directory=Self::directory()?;
        if !directory.is_dir(){return Err("기존 접수·학습 DB 저장 폴더 누락".into())}
        let directory=crate::private_storage::private_directory(&directory)?;
        let path=directory.join("egui-preview.sqlite3");
        crate::private_storage::protect_sqlite_files(&path)?;
        let conn=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e|format!("정정 이력 읽기 실패: {e}"))?;
        conn.busy_timeout(Duration::from_secs(5)).map_err(|e|e.to_string())?;
        let signature:String=conn.query_row(
            "SELECT value FROM preview_meta WHERE key='signature'",[],|r|r.get(0))
            .map_err(|e|e.to_string())?;
        if signature!=SIGNATURE{return Err("egui 전용 DB 식별자가 다릅니다.".into());}
        query_reception_audit_page(&conn,query)
    }

    fn validate_backup(conn:&Connection)->Result<(),String>{
        let integrity:String=conn.query_row("PRAGMA integrity_check",[],|r|r.get(0))
            .map_err(|_|"접수·학습 백업 무결성 확인 실패".to_owned())?;
        if integrity!="ok"{return Err("접수·학습 백업 무결성 오류".into())}
        let signature:String=conn.query_row("SELECT value FROM preview_meta WHERE key='signature'",[],|r|r.get(0))
            .map_err(|_|"접수·학습 백업 식별자 확인 실패".to_owned())?;
        if signature!=SIGNATURE{return Err("접수·학습 백업 식별자가 다릅니다.".into())}
        Self::read_source(conn)?;
        let payload:String=conn.query_row("SELECT payload FROM catalog_snapshot WHERE id=1",[],|r|r.get(0))
            .map_err(|_|"접수·학습 백업 상품 자료 확인 실패".to_owned())?;
        let catalog:Value=serde_json::from_str(&payload).map_err(|_|"접수·학습 백업 상품 자료 오류".to_owned())?;
        if !["products","aliases","brands"].iter().all(|key|catalog[*key].is_array()){
            return Err("접수·학습 백업 상품 자료 형식 오류".into())
        }
        // Use the same fixed columns as record restoration, including the
        // enrichment fields queried by the live OCR/audit readers.
        for (table,columns) in [("ocr_feedback","id,order_id,original_text,corrected_text,changes_json,layout_trace_json,client_id,recorded_at,learning_used,model_suggestion,initial_analysis_json,corrected_analysis_json,analysis_comparison_json,analysis_status,analysis_error,analyzer_label,catalog_revision,analyzed_at"),
            ("reception_edit_audit","id,order_id,source_raw,initial_analysis_json,before_rows_json,after_rows_json,recorded_at,context_json"),
            ("folder_image_receipts","image_key,order_id,accepted_at")]{
            conn.prepare(&format!("SELECT {} FROM {table} LIMIT 0",columns))
                .map_err(|_|"접수·학습 백업 필수 기록 구조 오류".to_owned())?;
        }
        conn.prepare("SELECT updated_at FROM working_source LIMIT 0")
            .map_err(|_|"접수·학습 백업 저장 구조 오류".to_owned())?;
        // Check the actual row formats read by existing learning and audit
        // paths. integrity_check alone is not an application schema check.
        for sql in [
            "SELECT EXISTS(SELECT 1 FROM ocr_feedback WHERE
             typeof(id)<>'text' OR id='' OR typeof(order_id)<>'text' OR order_id=''
             OR typeof(original_text)<>'text' OR typeof(corrected_text)<>'text'
             OR typeof(recorded_at)<>'text' OR typeof(learning_used)<>'integer'
             OR learning_used NOT IN (0,1) OR NOT json_valid(changes_json)
             OR (client_id IS NOT NULL AND typeof(client_id)<>'text')
             OR (layout_trace_json IS NOT NULL AND NOT json_valid(layout_trace_json))
             OR (initial_analysis_json IS NOT NULL AND NOT json_valid(initial_analysis_json))
             OR (corrected_analysis_json IS NOT NULL AND NOT json_valid(corrected_analysis_json))
             OR (analysis_comparison_json IS NOT NULL AND NOT json_valid(analysis_comparison_json)))",
            "SELECT EXISTS(SELECT 1 FROM reception_edit_audit WHERE
             typeof(id)<>'text' OR id='' OR typeof(order_id)<>'text' OR order_id=''
             OR typeof(source_raw)<>'text' OR typeof(recorded_at)<>'text'
             OR NOT json_valid(initial_analysis_json) OR NOT json_valid(before_rows_json)
             OR NOT json_valid(after_rows_json) OR (context_json IS NOT NULL AND NOT json_valid(context_json)))",
            "SELECT EXISTS(SELECT 1 FROM folder_image_receipts WHERE
             typeof(image_key)<>'text' OR image_key='' OR typeof(order_id)<>'text' OR order_id=''
             OR typeof(accepted_at)<>'text')",
        ]{
            let invalid:bool=conn.query_row(sql,[],|row|row.get(0))
                .map_err(|_|"접수·학습 백업 기록 확인 실패".to_owned())?;
            if invalid{return Err("접수·학습 백업 기록 형식 오류".into())}
        }
        Ok(())
    }

    pub(crate) fn automatic_backup(today:chrono::NaiveDate)->Result<(),String>{
        Self::automatic_backup_at(Self::directory()?,today).map(|_|())
    }

    fn automatic_backup_at(directory:PathBuf,today:chrono::NaiveDate)->Result<Option<String>,String>{
        if !directory.is_dir(){return Err("기존 접수·학습 DB 저장 폴더 누락".into())}
        let base=crate::private_storage::private_directory(&directory)?;
        let path=base.join("egui-preview.sqlite3");
        crate::private_storage::protect_sqlite_files(&path)?;
        let conn=Connection::open_with_flags(&path,OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_|"기존 접수·학습 DB 조회 실패")?;
        conn.busy_timeout(Duration::from_secs(5)).map_err(|e|e.to_string())?;
        let signature:String=conn.query_row("SELECT value FROM preview_meta WHERE key='signature'",[],|r|r.get(0))
            .map_err(|_|"접수·학습 DB 식별자 확인 실패")?;
        if signature!=SIGNATURE{return Err("접수·학습 DB 식별자가 다릅니다.".into())}
        crate::private_storage::private_directory(&base.join("backups"))?;
        bando_data_access::backup_service::automatic_backup_if_needed_with(
            &conn,&base,today,Self::validate_backup,crate::private_storage::protect_file)
    }

    pub fn path(&self) -> &std::path::Path { &self.path }
}

// Stable keyset paging: no unbounded loading and no write on the audit path.
// A missing historical context is preserved as NULL, not reconstructed.
fn query_reception_audit_page(conn:&Connection,query:&Value)->Result<Value,String>{
    let limit=query.get("limit").and_then(Value::as_u64).unwrap_or(100).clamp(1,250) as usize;
    let order_id=query.get("orderId").and_then(Value::as_str);
    let client_id=query.get("clientId").and_then(Value::as_str);
    let since=query.get("since").and_then(Value::as_str);
    let cursor=query.get("cursor").filter(|v|!v.is_null());
    let (at,id)=if let Some(c)=cursor{
        (Some(c["at"].as_str().filter(|v|!v.is_empty()).ok_or("감사 조회 커서 시각 오류")?),
         Some(c["id"].as_str().filter(|v|!v.is_empty()).ok_or("감사 조회 커서 ID 오류")?))
    }else{(None,None)};
    let has_context:i64=conn.query_row(
        "SELECT count(*) FROM pragma_table_info('reception_edit_audit') WHERE name='context_json'",
        [],|r|r.get(0)).map_err(|e|e.to_string())?;
    let context=if has_context==1{"context_json"}else{"NULL"};
    let sql=format!("SELECT id,order_id,source_raw,initial_analysis_json,
        before_rows_json,after_rows_json,recorded_at,{context}
        FROM reception_edit_audit
        WHERE (?1 IS NULL OR order_id=?1)
          AND (?2 IS NULL OR json_extract({context},'$.clientId')=?2)
          AND (?3 IS NULL OR recorded_at>=?3)
          AND (?4 IS NULL OR (recorded_at,id)>(?4,?5))
        ORDER BY recorded_at,id LIMIT ?6");
    let mut stmt=conn.prepare(&sql).map_err(|e|e.to_string())?;
    let records=stmt.query_map(params![order_id,client_id,since,at,id,(limit+1) as i64],|r|Ok((
        r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,
        r.get::<_,String>(3)?,r.get::<_,String>(4)?,r.get::<_,String>(5)?,
        r.get::<_,String>(6)?,r.get::<_,Option<String>>(7)?
    ))).map_err(|e|e.to_string())?;
    let mut events=Vec::new();
    let mut has_more=false;
    for record in records{
        let (id,order,raw,initial,before,after,at,context)=record.map_err(|e|e.to_string())?;
        if events.len()==limit{has_more=true;break;}
        let parse=|s:&str|serde_json::from_str::<Value>(s)
            .map_err(|e|format!("저장된 정정 이력 JSON 오류: {e}"));
        events.push(json!({"id":id,"orderId":order,"sourceRaw":raw,
            "initialAnalysis":parse(&initial)?,"beforeRows":parse(&before)?,
            "afterRows":parse(&after)?,"at":at,
            "context":context.as_deref().map(parse).transpose()?}));
    }
    let next=if has_more{events.last().map(|v|json!({"at":v["at"],"id":v["id"]}))}else{None};
    Ok(json!({"events":events,"nextCursor":next}))
}

// Legacy events have unknown context. Never synthesize historical evidence.
fn ensure_reception_audit_context(conn:&Connection)->Result<(),String>{
    let has_context=||->Result<bool,String>{
        let exists:i64=conn.query_row(
            "SELECT count(*) FROM pragma_table_info('reception_edit_audit') WHERE name='context_json'",
            [],|row|row.get(0)).map_err(|e|e.to_string())?;
        Ok(exists!=0)
    };
    // The ordinary initialized path is read-only. A missing column still
    // obtains the original writer reservation and rechecks under that lock.
    if has_context()?{return Ok(())}
    conn.execute_batch("BEGIN IMMEDIATE;").map_err(|e|e.to_string())?;
    let result=(||->Result<(),String>{
        if !has_context()?{
            conn.execute_batch("ALTER TABLE reception_edit_audit ADD COLUMN context_json TEXT
                CHECK(context_json IS NULL OR json_valid(context_json));")
                .map_err(|e|e.to_string())?;
        }
        conn.execute_batch("COMMIT;").map_err(|e|e.to_string())
    })();
    if result.is_err(){let _=conn.execute_batch("ROLLBACK;");}
    result.map_err(|e|format!("수정 감사 이력 확장 실패: {e}"))
}

/// Audit the actual native worksheet, not an inferred reconstruction of
/// the initial parser output. Identical final values may have different
/// source bindings; a no-op or a reverted gesture must not count as a correction.
pub(crate) fn reception_edit_event(
    row:&WorkingReception,raw:&str,before:&Value,after_model:&Value,
    after_order:&[String],after_rows:&Value,
)->Option<Value>{
    if raw.trim().is_empty() || row.raw!=raw ||
        row.analysis_raw.as_deref()!=Some(raw){return None;}
    let original=row.analysis_evidence.as_ref()
        .filter(|v|v["recipients"].is_array())?;
    let previous=before.get("model")?;
    let before_rows=previous.get("rows").filter(|v|v.is_array())?;
    let snapshot=|model:&Value,order:&Value|json!({
        "blocks":model["blocks"],"assignments":model["assignments"],
        "assignmentOrder":order
    });
    let before_classification=snapshot(previous,&before["assignmentOrder"]);
    let after_classification=snapshot(after_model,&json!(after_order));
    if !valid_audit_classification(&before_classification) ||
       !valid_audit_classification(&after_classification) ||
       !after_model["rows"].is_array() || !after_rows.is_array(){return None;}
    if before_rows==&after_model["rows"] && before_classification==after_classification{
        return None;
    }
    Some(json!({
        "id":uuid::Uuid::new_v4().to_string(),
        "at":chrono::Utc::now().to_rfc3339(),
        "sourceRaw":raw,"initialAnalysis":original,
        "beforeRows":before_rows,"afterRows":after_rows,
        "context":{
            "schemaVersion":1,
            "beforeClassification":before_classification,
            "afterClassification":after_classification,
            "clientId":row.client_id,"clientSelection":row.client_selection,
            "orderType":row.order_type,
            "sourceInputMethod":row.source_input_method,
            "initialRecognition":original.get("recognitionContext"),
            "appVersionAtEdit":env!("CARGO_PKG_VERSION")
        }
    }))
}

fn valid_audit_classification(value:&Value)->bool{
    value.is_object() && value["blocks"].is_array() &&
        value["assignments"].is_object() && value["assignmentOrder"].is_array()
}

fn ensure_folder_image_receipts(conn:&Connection)->Result<(),String>{
    conn.execute_batch("CREATE TABLE IF NOT EXISTS folder_image_receipts(
        image_key TEXT PRIMARY KEY,order_id TEXT NOT NULL,
        accepted_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);")
        .map_err(|e|e.to_string())
}

fn validate_source(source: &WorkingSource) -> Result<(), String> {
    if !matches!(source.order_type.as_str(), "AGENCY" | "DEALER" | "RETAIL") {
        return Err("접수 유형은 대리발송 또는 대리점 납품이어야 합니다.".into());
    }
    let mut ids = HashSet::new();
    if source.drafts.len() > 1000 {
        return Err("egui 미확정 접수는 최대 1,000건까지 보관할 수 있습니다.".into());
    }
    let mut bytes = 0usize;
    let mut analysis_bytes = 0usize;
    for draft in &source.drafts {
        if draft.id.trim().is_empty() || !ids.insert(draft.id.as_str()) {
            return Err("접수 ID가 비었거나 중복되었습니다.".into());
        }
        if !matches!(draft.order_type.as_str(), "AGENCY" | "DEALER" | "RETAIL") {
            return Err("저장할 접수 유형이 잘못되었습니다.".into());
        }
        if draft.folder_image_key.as_deref().is_some_and(|key|key.len()!=64||!key.bytes().all(|b|b.is_ascii_hexdigit())){
            return Err("발주 이미지 식별 정보가 올바르지 않습니다.".into());
        }
        // Imported legacy drafts have unknown provenance. Never silently
        // reinterpret their input as typed text or OCR.
        for method in [
            draft.source_input_method.as_deref(),
            draft.last_input_method.as_deref(),
        ].into_iter().flatten() {
            if !matches!(method, "TEXT_PASTE" | "OCR" | "DIRECT") {
                return Err("발주원문 접수 경로 정보가 잘못되었습니다.".into());
            }
        }
        if draft.last_input_method.is_some() && draft.source_input_method.is_none()
            && draft.raw.trim().is_empty() {
            return Err("빈 발주서에는 마지막 접수 경로를 기록할 수 없습니다.".into());
        }
        bytes = bytes.checked_add(draft.raw.len())
            .ok_or("접수 원문 총 크기가 너무 큽니다.")?;
        // A new/cleared selection must not masquerade as a confirmed customer.
        if draft.chat_handle.is_some() != draft.chat_title.is_some() ||
           draft.chat_handle.as_deref().is_some_and(|x| x.trim().is_empty()) ||
           draft.chat_title.as_deref().is_some_and(|x| x.trim().is_empty()) {
            return Err("대화창 연결 정보가 올바르지 않습니다.".into());
        }
        match (draft.client_id.as_deref(), draft.client_selection.as_deref()) {
            (None, None) => {}
            (Some(""), Some("AUTO"|"MANUAL")) if draft.order_type=="RETAIL" => {}
            (Some(id), Some(source)) if draft.order_type!="RETAIL" && !id.trim().is_empty() &&
                matches!(source, "AUTO" | "MANUAL") => {}
            _ => return Err("거래처 선택 상태가 올바르지 않습니다.".into()),
        }
        if draft.working_version == Some(0) ||
           (draft.working_synced && (draft.working_version.is_none() ||
               draft.client_id.is_none() || draft.pricing_preview.is_none())) {
            return Err("운영 작업본 저장 상태가 올바르지 않습니다.".into());
        }
        if let Some(manual)=&draft.manual_model {
            let fields=["sourceRaw","orderType","clientId","model","assignmentOrder"];
            let record=manual.as_object()
                .ok_or("수동 분류 작업본 형식이 잘못되었습니다.")?;
            if record.keys().any(|key|!fields.contains(&key.as_str())) ||
               manual.get("sourceRaw").and_then(Value::as_str)!=Some(draft.raw.as_str()) ||
               manual.get("orderType").and_then(Value::as_str)!=Some(draft.order_type.as_str()) ||
               manual.get("clientId").and_then(Value::as_str)!=draft.client_id.as_deref() ||
               !manual["model"]["rows"].is_array() ||
               !manual["model"]["blocks"].is_array() ||
               !manual["model"]["assignments"].is_object() ||
               !manual["assignmentOrder"].is_array() ||
               manual["model"]["rows"].as_array().is_some_and(|rows|rows.is_empty()||
                   rows.len()>100) {
                return Err("수동 분류 기록이 현재 발주서와 일치하지 않습니다.".into());
            }
            analysis_bytes=analysis_bytes.checked_add(manual.to_string().len())
                .ok_or("수동 분류 작업본 크기 초과")?;
        }
        for event in &draft.edit_history {
            if event["id"].as_str().is_none_or(|value|value.trim().is_empty()) ||
               event["at"].as_str().is_none_or(|value|value.trim().is_empty()) ||
               event["sourceRaw"].as_str().is_none_or(str::is_empty) ||
               !event["initialAnalysis"]["recipients"].is_array() ||
               !event["beforeRows"].is_array() ||
               !event["afterRows"].is_array() {
                return Err("수정 전후의 감사 스냅샷이 손상되었습니다.".into());
            }
            if let Some(context)=event.get("context").filter(|v|!v.is_null()){
                if !context.is_object() || context["schemaVersion"]!=1 ||
                    !valid_audit_classification(&context["beforeClassification"]) ||
                    !valid_audit_classification(&context["afterClassification"]) {
                    return Err("원문 배정 감사 이력의 형식이 잘못되었습니다.".into());
                }
            }
            analysis_bytes=analysis_bytes.checked_add(event.to_string().len())
                .ok_or("수정 이력의 크기를 확인할 수 없습니다.")?;
        }
        if let Some(price)=&draft.pricing_preview {
            let keys=["sourceRaw","orderId","orderType","clientId","authorityRevision",
                "status","shippingFee","shippingVersion","vatAmount",
                "subtotal","total","pendingRecipients","notified","paid","linePrices","freightLines","pricingBasis"];
            let map=price.as_object()
                .ok_or("Rust 가격 계산 결과는 JSON 객체여야 합니다.")?;
            if map.keys().any(|key|!keys.contains(&key.as_str())) ||
               price.get("sourceRaw").and_then(Value::as_str)!=Some(draft.raw.as_str()) ||
               price.get("orderId").and_then(Value::as_str)!=Some(draft.id.as_str()) ||
               price.get("orderType").and_then(Value::as_str)!=Some(draft.order_type.as_str()) ||
               price.get("clientId").and_then(Value::as_str)!=draft.client_id.as_deref() ||
               price.get("authorityRevision").and_then(Value::as_u64).is_none() ||
               price.get("linePrices").and_then(Value::as_array).is_none() {
                return Err("Rust 주문 가격 근거가 원문 또는 거래처와 일치하지 않습니다.".into());
            }
            if let Some(basis)=price.get("pricingBasis").filter(|value|!value.is_null()){
                if !basis.is_object() ||
                   !matches!(basis.get("schema").and_then(Value::as_u64),Some(1|2)) ||
                   (basis["schema"]==2 &&
                    !basis.pointer("/orderInputs/recipients")
                        .is_some_and(Value::is_array)) {
                    return Err("거래처·상품·운임 계산 기준 스냅샷이 올바르지 않습니다.".into());
                }
            }
            if let Some(pending)=price.get("pendingRecipients"){
                if !pending.is_array(){
                    return Err("미확정 배송건 계산 결과는 배열이어야 합니다.".into());
                }
                for recipient in pending.as_array().into_iter().flatten(){
                    if recipient.get("recipientId").and_then(Value::as_str).is_none() ||
                       !recipient.get("product").is_some_and(Value::is_boolean) ||
                       !recipient.get("freight").is_some_and(Value::is_boolean) ||
                       !recipient.get("vat").is_some_and(Value::is_boolean) {
                        return Err("미확정 배송건 계산 근거가 올바르지 않습니다.".into());
                    }
                }
            }
            for line in price["linePrices"].as_array().into_iter().flatten() {
                let allowed=["recipientId","itemId","productId","variantId",
                    "quantity","unitPrice","manualUnitPrice","amount"];
                let fields=line.as_object().ok_or("Rust 주문 품목 가격 결과 오류")?;
                if fields.keys().any(|key|!allowed.contains(&key.as_str())) {
                    return Err("Rust 계산 결과에 허용하지 않은 개인정보가 포함됐습니다.".into());
                }
            }
            if let Some(freight)=price.get("freightLines"){
                let rows=freight.as_array().ok_or("수취인별 운임 계산 형식 오류")?;
                for line in rows{
                    let columns=line.as_object().ok_or("수취인 운임 행 오류")?;
                    if columns.keys().any(|key|!matches!(key.as_str(),
                        "recipientId"|"origin"|"appliedCharge"|"billableCharge"
                        |"freightCode"|"source"|"billingReason")) {
                        return Err("허용되지 않은 운임 계산 필드입니다.".into());
                    }
                    if !matches!(line["origin"].as_str(),Some("FACTORY")|Some("STORE")){
                        return Err("계산된 운임 발송지를 확인하세요.".into());
                    }
                }
            }
            analysis_bytes=analysis_bytes.checked_add(price.to_string().len())
                .ok_or("Rust 계산 결과 총 크기 초과")?;
        }
        if let Some(view)=draft.analysis_view.as_ref(){
            if draft.analysis_raw.as_deref()!=Some(draft.raw.as_str()) ||
               draft.analysis_evidence.is_none() ||
               draft.client_match.is_none() ||
               !view.is_object() ||
               !view["reference"].is_array() ||
               !view["clientCandidates"].is_array() ||
               !view["directoryCount"].is_u64() {
                return Err("저장된 발주서 인식 화면의 기준이 맞지 않습니다.".into());
            }
            analysis_bytes=analysis_bytes.checked_add(view.to_string().len())
                .ok_or("접수 인식 화면 기록 크기 초과")?;
        }
        match (&draft.analysis_raw, &draft.analysis_evidence, &draft.client_match) {
            (None, None, None) => {}
            (Some(raw), Some(evidence), Some(match_result)) if raw == &draft.raw &&
                evidence.get("recipients").is_some_and(Value::is_array) &&
                evidence.get("candidates").is_some_and(Value::is_array) &&
                evidence.get("unassigned").is_some_and(Value::is_array) &&
                match_result.is_object() => {
                analysis_bytes = analysis_bytes.checked_add(evidence.to_string().len())
                    .and_then(|size| size.checked_add(match_result.to_string().len()))
                    .ok_or("접수 분석 근거 총 크기가 너무 큽니다.")?;
            }
            _ => return Err("현재 발주원문과 분석 근거가 일치하지 않습니다.".into()),
        }
    }
    if analysis_bytes > 8 * 1024 * 1024 {
        return Err("접수 분석 근거 전체는 최대 8MB까지 저장할 수 있습니다.".into());
    }
    if bytes > SOURCE_LIMIT_BYTES {
        return Err("egui 접수 원문 전체는 최대 2MB까지 저장할 수 있습니다.".into());
    }
    match &source.active_id {
        Some(active_id) => {
            let active = source.drafts.iter().find(|row| &row.id == active_id)
                .ok_or("활성 접수 ID를 찾지 못했습니다.")?;
            if active.raw != source.raw || active.order_type != source.order_type {
                return Err("활성 접수와 저장할 원문이 일치하지 않습니다.".into());
            }
        }
        None if source.drafts.is_empty() && source.raw.is_empty() => {}
        None => return Err("활성 접수 ID가 없습니다.".into()),
    }
    Ok(())
}

#[cfg(test)]
mod ocr_layout_tests {
    use super::*;

    #[test]
    fn narrow_table_wraps_are_recoverable_without_changing_content(){
        // Synthetic layout, not a customer document or real phone number.
        let raw="김\n수\n현\n010-1234-\n5678\n서울특별시 강남구 테\n헤란로 3\n뮤직\n트레이 회색\n1개\n메모\n문 앞에";
        let fixed="김수현\n010-1234-5678\n서울특별시 강남구 테헤란로 3\n뮤직트레이 회색 1개\n메모 문 앞에";
        let trace=layout_correction_trace(raw,fixed);
        assert_eq!(trace["contentAligned"],true);
        assert_eq!(trace["schema"],"ocr-layout-boundaries-v1");
        let changes=trace["boundaryChanges"].as_array().expect("changes");
        assert!(changes.iter().any(|x|
            x["wasLineBreak"]==true && x["after"]==""));
        assert!(changes.iter().any(|x|
            x["wasLineBreak"]==true && x["after"]==" "));
        assert!(changes.len()>=6);
    }

    #[test]
    fn character_recognition_errors_are_not_guessed_as_layout_only(){
        let trace=layout_correction_trace(
            "서울특별시 테\n헤란로 3","서울특별시 테헤란로 8"
        );
        assert_eq!(trace["contentAligned"],false);
        assert_eq!(trace["boundaryChanges"],json!([]));
    }
}

#[cfg(test)]
mod reception_edit_audit_tests {
    use super::*;

    #[test]
    fn correction_query_pages_and_filters_without_inventing_legacy_context(){
        let conn=Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE reception_edit_audit(
            id TEXT PRIMARY KEY,order_id TEXT,source_raw TEXT,initial_analysis_json TEXT,
            before_rows_json TEXT,after_rows_json TEXT,recorded_at TEXT,context_json TEXT);
            INSERT INTO reception_edit_audit VALUES
            ('a','o1','709','{\"recipients\":[]}','[]','[]','2026-11-01',NULL),
            ('b','o2','709','{\"recipients\":[]}','[]','[]','2026-11-01','{\"clientId\":\"c1\"}'),
            ('c','o3','270','{\"recipients\":[]}','[]','[]','2026-11-02','{\"clientId\":\"c2\"}');").unwrap();
        let first=query_reception_audit_page(&conn,&json!({"limit":1})).unwrap();
        assert_eq!(first["events"][0]["id"],"a");
        assert!(first["events"][0]["context"].is_null());
        let second=query_reception_audit_page(&conn,&json!({"limit":1,"cursor":first["nextCursor"]})).unwrap();
        assert_eq!(second["events"][0]["id"],"b");
        let client=query_reception_audit_page(&conn,&json!({"clientId":"c1"})).unwrap();
        assert_eq!(client["events"].as_array().unwrap().len(),1);
        assert_eq!(client["events"][0]["id"],"b");
        let last=query_reception_audit_page(&conn,&json!({"since":"2026-11-02","orderId":"o3"})).unwrap();
        assert_eq!(last["events"][0]["id"],"c");
        assert!(last["nextCursor"].is_null());
    }

    #[test]
    fn binding_only_correction_is_captured_without_counting_a_noop(){
        let rows=json!([{"id":"r1","name":"가상","items":[]}]);
        let blocks=json!([{"id":"0:2","text":"가상","field":"address"}]);
        let before=json!({"model":{"rows":rows,"blocks":blocks,"assignments":{}},
            "assignmentOrder":[]});
        let mut after=before["model"].clone();
        after["assignments"]["0:2"]=json!({"recipientId":"r1","field":"name","value":"가상"});
        let row=WorkingReception{
            id:"synthetic-order".into(),raw:"가상".into(),order_type:"AGENCY".into(),
            source_input_method:None,last_input_method:None,
            analysis_raw:Some("가상".into()),
            analysis_evidence:Some(json!({"recipients":rows,"candidates":[],"unassigned":[],
                "recognitionContext":{"catalogRevision":42,"clientId":"c1"}})),
            analysis_view:None,client_match:Some(json!({})),
            chat_handle:None,chat_title:None,client_id:Some("c1".into()),
            client_selection:Some("MANUAL".into()),pricing_preview:None,
            working_version:None,working_synced:false,manual_model:None,folder_image_key:None,edit_history:vec![]
        };
        assert!(reception_edit_event(&row,"가상",&before,&before["model"],&[],&rows).is_none());
        let event=reception_edit_event(&row,"가상",&before,&after,&["0:2".into()],&rows).unwrap();
        assert_eq!(event["beforeRows"],event["afterRows"]);
        assert_eq!(event["context"]["beforeClassification"]["blocks"][0]["field"],"address");
        assert_eq!(event["context"]["afterClassification"]["assignments"]["0:2"]["field"],"name");
        assert_eq!(event["context"]["initialRecognition"]["catalogRevision"],42);
        assert_eq!(event["context"]["clientSelection"],"MANUAL");
        assert!(reception_edit_event(&row,"다른 원문",&before,&after,&["0:2".into()],&rows).is_none());
    }

    #[test]
    fn initial_and_revised_snapshots_are_cas_committed_and_survive_draft_removal() {
        let path=std::env::temp_dir().join(format!(
            "bando-egui-edit-audit-{}.sqlite",uuid::Uuid::new_v4()
        ));
        let conn=Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE working_source(
                id INTEGER PRIMARY KEY,raw TEXT NOT NULL,order_type TEXT NOT NULL,
                revision INTEGER NOT NULL,active_id TEXT NOT NULL,
                drafts_json TEXT NOT NULL,updated_at TEXT
             );
             INSERT INTO working_source
                (id,raw,order_type,revision,active_id,drafts_json)
             VALUES(1,'','AGENCY',0,'','[]');
             CREATE TABLE reception_edit_audit(
                id TEXT PRIMARY KEY,order_id TEXT NOT NULL,source_raw TEXT NOT NULL,
                initial_analysis_json TEXT NOT NULL,
                before_rows_json TEXT NOT NULL,after_rows_json TEXT NOT NULL,
                recorded_at TEXT NOT NULL
             );"
        ).unwrap();
        conn.execute("INSERT INTO reception_edit_audit VALUES
            ('legacy','legacy-order','원문','{}','[]','[]','2026-11-21')",[]).unwrap();
        ensure_reception_audit_context(&conn).unwrap();
        ensure_reception_audit_context(&conn).unwrap();
        let legacy:Option<String>=conn.query_row(
            "SELECT context_json FROM reception_edit_audit WHERE id='legacy'",[],
            |row|row.get(0)).unwrap();
        assert!(legacy.is_none());
        drop(conn);
        let store=PreviewStore{path:path.clone()};
        let initial=json!({
            "recipients":[{"id":"r1","name":"초기 수취인"}],
            "candidates":[],"unassigned":[]
        });
        let updated=json!([{"id":"r1","name":"수정 수취인"}]);
        let draft=WorkingReception{
            id:"order-1".into(),raw:"원문".into(),order_type:"AGENCY".into(),
            source_input_method:None,last_input_method:None,
            analysis_raw:Some("원문".into()),
            analysis_evidence:Some(initial.clone()),analysis_view:None,
            client_match:Some(json!({})),
            chat_handle:None,chat_title:None,client_id:None,
            client_selection:None,pricing_preview:None,
            working_version:None,working_synced:false,manual_model:None,
            folder_image_key:Some("a".repeat(64)),edit_history:vec![json!({
                "id":"change-1","at":"2026-11-22T00:00:00Z","sourceRaw":"원문",
                "initialAnalysis":initial,"beforeRows":[{"id":"r1","name":"초기 수취인"}],
                "afterRows":updated,
                "context":{"schemaVersion":1,"clientId":"c1",
                    "beforeClassification":{"blocks":[{"id":"0:3","field":"quantity","text":"709"}],
                        "assignments":{},"assignmentOrder":[]},
                    "afterClassification":{"blocks":[{"id":"0:3","field":"quantity","text":"709"}],
                        "assignments":{"0:3":{"field":"product","recipientId":"r1","itemId":"i1"}},
                        "assignmentOrder":["0:3"]}}
            })]
        };
        let source=WorkingSource{
            raw:"원문".into(),order_type:"AGENCY".into(),revision:0,
            active_id:Some("order-1".into()),drafts:vec![draft]
        };
        assert_eq!(store.save_source(&source).unwrap(),1);
        assert!(store.folder_image_accepted(&"a".repeat(64)).unwrap());
        let mut duplicate=source.clone();
        duplicate.revision=1;
        duplicate.active_id=Some("another-order".into());
        duplicate.drafts[0].id="another-order".into();
        assert!(store.save_source(&duplicate).is_err());
        assert_eq!(store.load_source().unwrap().revision,1);
        let conn=store.open_connection().unwrap();
        let (before,after):(String,String)=conn.query_row(
            "SELECT before_rows_json,after_rows_json FROM reception_edit_audit
             WHERE id='change-1'",[],|row|Ok((row.get(0)?,row.get(1)?))
        ).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&before).unwrap()[0]["name"],
            "초기 수취인");
        assert_eq!(serde_json::from_str::<Value>(&after).unwrap()[0]["name"],
            "수정 수취인");
        drop(conn);
        assert_eq!(store.save_source(&WorkingSource{
            raw:"".into(),order_type:"AGENCY".into(),revision:1,
            active_id:None,drafts:vec![]
        }).unwrap(),2);
        let conn=store.open_connection().unwrap();
        assert!(store.folder_image_accepted(&"a".repeat(64)).unwrap());
        let preserved:i64=conn.query_row(
            "SELECT count(*) FROM reception_edit_audit WHERE order_id='order-1'",
            [],|row|row.get(0)
        ).unwrap();
        assert_eq!(preserved,1);
        let context:String=conn.query_row(
            "SELECT context_json FROM reception_edit_audit WHERE id='change-1'",[],
            |row|row.get(0)).unwrap();
        let context:Value=serde_json::from_str(&context).unwrap();
        assert_eq!(context["beforeClassification"]["blocks"][0]["field"],"quantity");
        assert_eq!(context["afterClassification"]["assignments"]["0:3"]["field"],"product");
        assert_eq!(context["clientId"],"c1");
        drop(conn);
        let _=std::fs::remove_file(&path);
    }
}

#[cfg(test)]
mod cached_reception_roundtrip_tests {
    use super::*;

    #[test]
    fn completed_pricing_and_recognition_survive_sqlite_save_reopen(){
        let path=std::env::temp_dir().join(format!(
            "bando-egui-cached-quote-{}.sqlite",uuid::Uuid::new_v4()
        ));
        let conn=Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE working_source(
                id INTEGER PRIMARY KEY,raw TEXT NOT NULL,order_type TEXT NOT NULL,
                revision INTEGER NOT NULL,active_id TEXT NOT NULL,
                drafts_json TEXT NOT NULL,updated_at TEXT
             );
             INSERT INTO working_source
                (id,raw,order_type,revision,active_id,drafts_json)
             VALUES(1,'','AGENCY',0,'','[]');"
        ).unwrap();
        drop(conn);
        let store=PreviewStore{path:path.clone()};
        let quote=json!({
            "sourceRaw":"원문","orderId":"order-1","orderType":"AGENCY",
            "clientId":"c1","authorityRevision":44,"status":"REVIEW",
            "shippingFee":3000,"shippingVersion":1,
            "vatAmount":0,"subtotal":12000,"total":15000,
            "pendingRecipients":[],"notified":false,"paid":false,
            "linePrices":[{"recipientId":"r1","itemId":"i1",
                "productId":"p","variantId":"v","quantity":2,
                "unitPrice":6000,"manualUnitPrice":null,"amount":12000}],
            "freightLines":[{"recipientId":"r1","origin":"FACTORY",
                "appliedCharge":3000,"billableCharge":3000,
                "freightCode":"010","source":"RULE"}]
        });
        let recognized=json!({
            "recipients":[{
                "id":"r1","name":"수취인","address":"서울",
                "items":[{"id":"i1","productId":"p","variantId":"v",
                    "quantity":2,"unitPrice":6000}]
            }],"candidates":[],"unassigned":[]
        });
        let cache=json!({
            "reference":[{"remote":null,"remoteError":null,
                "itemPrices":[{"retail":6000,"error":null}]}],
            "clientCandidates":[{"clientId":"c1"}],
            "matchedClientName":"테스트 거래처",
            "chosenClientName":"테스트 거래처","directoryCount":1
        });
        let draft=WorkingReception{
            id:"order-1".into(),raw:"원문".into(),order_type:"AGENCY".into(),
            source_input_method:None,last_input_method:None,
            analysis_raw:Some("원문".into()),
            analysis_evidence:Some(recognized.clone()),
            analysis_view:Some(cache.clone()),
            client_match:Some(json!({"clientId":"c1"})),
            chat_handle:None,chat_title:None,client_id:Some("c1".into()),
            client_selection:Some("MANUAL".into()),
            pricing_preview:Some(quote.clone()),working_version:None,
            working_synced:false,manual_model:None,folder_image_key:None,edit_history:Vec::new(),
        };
        let source=WorkingSource{
            raw:"원문".into(),order_type:"AGENCY".into(),revision:0,
            active_id:Some("order-1".into()),drafts:vec![draft]
        };
        assert_eq!(store.save_source(&source).unwrap(),1);
        let loaded=store.load_source().unwrap();
        assert_eq!(loaded.revision,1);
        assert_eq!(loaded.active_id.as_deref(),Some("order-1"));
        assert_eq!(loaded.drafts[0].pricing_preview.as_ref(),Some(&quote));
        assert_eq!(loaded.drafts[0].analysis_evidence.as_ref(),Some(&recognized));
        assert_eq!(loaded.drafts[0].analysis_view.as_ref(),Some(&cache));
        assert_eq!(loaded.drafts[0].client_id.as_deref(),Some("c1"));
        drop(store);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn pending_recipient_details_must_keep_native_field_types(){
        let mut source=WorkingSource{
            raw:"원문".into(),order_type:"AGENCY".into(),revision:0,
            active_id:Some("order-1".into()),drafts:vec![WorkingReception{
                id:"order-1".into(),raw:"원문".into(),
                order_type:"AGENCY".into(),
                source_input_method:None,last_input_method:None,
                analysis_raw:None,analysis_evidence:None,analysis_view:None,
                client_match:None,chat_handle:None,chat_title:None,
                client_id:Some("c1".into()),
                client_selection:Some("MANUAL".into()),
                pricing_preview:Some(json!({
                    "sourceRaw":"원문","orderId":"order-1",
                    "orderType":"AGENCY","clientId":"c1",
                    "authorityRevision":4,"linePrices":[],
                    "freightLines":[],"pendingRecipients":[]
                })),
                working_version:None,working_synced:false,manual_model:None,
                folder_image_key:None,edit_history:Vec::new(),
            }]
        };
        assert!(validate_source(&source).is_ok());
        source.drafts[0].pricing_preview.as_mut().unwrap()["pendingRecipients"]=
            json!([{"recipientId":"r1","product":"yes",
                "freight":true,"vat":false}]);
        assert!(validate_source(&source).is_err());
    }
}

#[cfg(test)]
mod preview_data_root_tests{
    use super::preview_data_root;
    use std::{ffi::OsString,path::PathBuf};
    #[test]
    fn invalid_root_cannot_redirect_existing_reception_data_to_current_directory(){
        let absolute=std::env::temp_dir();
        assert!(absolute.is_absolute());
        for invalid in ["","relative-data","."]{
            assert!(preview_data_root(Some(OsString::from(invalid)),Some(absolute.clone().into_os_string())).is_err());
            assert!(preview_data_root(None,Some(OsString::from(invalid))).is_err());
        }
        assert!(preview_data_root(None,None).is_err());
        assert_eq!(preview_data_root(Some(absolute.clone().into_os_string()),None).unwrap(),absolute);
        assert_eq!(preview_data_root(None,Some(absolute.clone().into_os_string())).unwrap(),absolute.join(".config"));
        assert!(preview_data_root(Some(PathBuf::from("relative").into_os_string()),None).is_err());
    }
}

#[cfg(test)]
mod preview_security_tests{
    use super::*;
    struct Fixture(PathBuf);
    impl Fixture{
        fn new()->Self{
            let root=std::env::temp_dir().join(format!("bando-preview-security-{}",uuid::Uuid::new_v4()));
            fs::create_dir(&root).unwrap();Self(root)
        }
    }
    impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    #[test]
    fn missing_primary_with_sidecar_is_not_recreated(){
        let f=Fixture::new();
        let path=f.0.join("egui-preview.sqlite3");
        let side=f.0.join("egui-preview.sqlite3-wal");
        fs::write(&side,b"synthetic recovery bytes").unwrap();
        assert!(prepare_preview_primary(&path).is_err());
        assert!(!path.exists());
        assert_eq!(fs::read(&side).unwrap(),b"synthetic recovery bytes");
        assert!(PreviewStore{path}.open_connection().is_err());
    }
    #[test]
    fn image_intent_and_receipt_follow_source_cas_and_explicit_deletion(){
        let f=Fixture::new();
        let store=PreviewStore::initialize_at(f.0.join("preview")).unwrap();
        let key="a".repeat(64);
        let image=crate::folder_image_inbox::Candidate::synthetic(f.0.clone(),key.clone());
        let mut source=store.load_source().unwrap();
        source.raw="synthetic".into();source.active_id=Some("order".into());
        source.drafts.push(WorkingReception{
            id:"order".into(),raw:"synthetic".into(),order_type:"AGENCY".into(),
            source_input_method:None,last_input_method:None,analysis_raw:None,analysis_evidence:None,
            analysis_view:None,client_match:None,chat_handle:None,chat_title:None,client_id:None,
            client_selection:None,pricing_preview:None,working_version:None,working_synced:false,
            manual_model:None,folder_image_key:Some(key.clone()),edit_history:vec![]
        });
        let images=vec![("order".into(),image)];
        assert_eq!(store.save_source_with_images(&source,None,&images).unwrap(),1);
        assert!(store.save_source_with_images(&source,None,&images).is_err());
        source.revision=1;
        let wrong=crate::folder_image_inbox::Candidate::synthetic(f.0.clone(),"b".repeat(64));
        assert!(store.save_source_with_images(&source,None,&[("order".into(),wrong)]).is_err());
        assert_eq!(store.load_source().unwrap().revision,1);
        let conn=store.open_connection().unwrap();
        let raw:String=conn.query_row("SELECT value FROM preview_meta WHERE key='image-stage:order'",[],|r|r.get(0)).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&raw).unwrap()["imageKey"],key);
        assert_eq!(conn.query_row("SELECT count(*) FROM folder_image_receipts",[],|r|r.get::<_,i64>(0)).unwrap(),1);
        drop(conn);
        source.drafts.clear();source.active_id=None;source.raw.clear();
        assert_eq!(store.save_source_with_images(&source,Some("order"),&[]).unwrap(),2);
        let conn=store.open_connection().unwrap();
        assert_eq!(conn.query_row("SELECT value FROM preview_meta WHERE key='image-return:order'",[],|r|r.get::<_,String>(0)).unwrap(),key);
        assert_eq!(PreviewStore::pending_image_returns(&conn).unwrap(),vec![("order".to_owned(),key.clone())]);
        assert_eq!(PreviewStore::pending_image_stages(&conn).unwrap().len(),1);
        assert_eq!(conn.query_row("SELECT count(*) FROM folder_image_receipts",[],|r|r.get::<_,i64>(0)).unwrap(),1);
        drop(conn);
        let mut conn=store.open_connection().unwrap();
        assert!(PreviewStore::release_returned_image(&mut conn,&key,"other").is_err());
        PreviewStore::release_returned_image(&mut conn,&key,"order").unwrap();
        assert!(PreviewStore::folder_image_returned(&conn,&key,"order").unwrap());
        assert!(!PreviewStore::pending_image_return(&conn,&key,"order").unwrap());
        assert!(!PreviewStore::owns_folder_image(&conn,&key,"order").unwrap());
        conn.execute("INSERT INTO folder_image_receipts(image_key,order_id) VALUES(?1,'later')",[&key]).unwrap();
        PreviewStore::release_returned_image(&mut conn,&key,"order").unwrap();
        assert!(PreviewStore::owns_folder_image(&conn,&key,"later").unwrap());
    }
    #[test]
    fn learning_recovery_is_atomic_idempotent_and_preserves_current_source(){
        let f=Fixture::new();
        let live=PreviewStore::initialize_at(f.0.join("current")).unwrap();
        let saved=PreviewStore::initialize_at(f.0.join("saved")).unwrap();
        let mut current=live.open_connection().unwrap();
        let backup=saved.open_connection().unwrap();
        current.execute_batch("UPDATE working_source SET raw='current',revision=41;
            INSERT INTO ocr_feedback(id,order_id,original_text,corrected_text,changes_json,recorded_at,client_id)
            VALUES('shared','o','raw','corrected','[]','date','current-client');
            INSERT INTO reception_edit_audit(id,order_id,source_raw,initial_analysis_json,before_rows_json,after_rows_json,recorded_at)
            VALUES('shared-audit','o','current','{}','[]','[]','date');").unwrap();
        backup.execute_batch("UPDATE working_source SET raw='old',revision=2;
            INSERT INTO ocr_feedback(id,order_id,original_text,corrected_text,changes_json,recorded_at,client_id)
            VALUES('shared','o','raw','corrected','[]','date','old-client'),('missing','o','raw','corrected','[]','date','old-client');
            INSERT INTO reception_edit_audit(id,order_id,source_raw,initial_analysis_json,before_rows_json,after_rows_json,recorded_at)
            VALUES('shared-audit','o','conflict','{}','[]','[]','date'),('missing-audit','o','raw','{}','[]','[]','date');
            INSERT INTO folder_image_receipts(image_key,order_id) VALUES('returned-image','o');").unwrap();
        let business=Connection::open_in_memory().unwrap();
        let returned=json!({"id":"image-return:o","at":"date","source":"발주 이미지","phase":"return",
            "orderId":"o","imageKey":"returned-image","archivePending":false,"dismissed":true});
        bando_data_access::notification_store::begin_image_archive(&business,&returned).unwrap();
        assert!(recover_learning_records(&mut current,&backup,&business).is_err());
        assert_eq!(current.query_row("SELECT count(*) FROM ocr_feedback",[],|r|r.get::<_,i64>(0)).unwrap(),1);
        backup.execute("UPDATE reception_edit_audit SET source_raw='current' WHERE id='shared-audit'",[]).unwrap();
        assert_eq!(recover_learning_records(&mut current,&backup,&business).unwrap(),json!({"ocr":1,"audit":1,"receipts":0}));
        assert_eq!(recover_learning_records(&mut current,&backup,&business).unwrap(),json!({"ocr":0,"audit":0,"receipts":0}));
        let source=PreviewStore::read_source(&current).unwrap();
        assert_eq!((source.raw.as_str(),source.revision),("current",41));
        assert_eq!(current.query_row("SELECT client_id FROM ocr_feedback WHERE id='shared'",[],|r|r.get::<_,String>(0)).unwrap(),"current-client");
        assert_eq!(current.query_row("SELECT count(*) FROM folder_image_receipts",[],|r|r.get::<_,i64>(0)).unwrap(),0);
    }
    #[test]
    fn receipt_recovery_preserves_new_ownership_and_skips_exact_completed_returns(){
        let f=Fixture::new();
        let live=PreviewStore::initialize_at(f.0.join("current")).unwrap();
        let saved=PreviewStore::initialize_at(f.0.join("saved")).unwrap();
        let mut current=live.open_connection().unwrap();
        let backup=saved.open_connection().unwrap();
        let business=Connection::open_in_memory().unwrap();
        current.execute_batch("INSERT INTO preview_meta VALUES('image-returned:local','local-key');
            INSERT INTO folder_image_receipts(image_key,order_id) VALUES('local-key','later'),('business-key','later');").unwrap();
        backup.execute_batch("INSERT INTO folder_image_receipts(image_key,order_id) VALUES
            ('local-key','local'),('business-key','old'),('safe-key','safe'),('pending-key','pending');
            INSERT INTO ocr_feedback(id,order_id,original_text,corrected_text,changes_json) VALUES('new','safe','raw','corrected','[]');").unwrap();
        for (id,key,pending) in [("old","business-key",false),("pending","pending-key",true)]{
            let job=json!({"id":format!("image-return:{id}"),"at":"date","source":"발주 이미지","phase":"return",
                "orderId":id,"imageKey":key,"archivePending":pending});
            bando_data_access::notification_store::begin_image_archive(&business,&job).unwrap();
        }
        assert_eq!(recover_learning_records(&mut current,&backup,&business).unwrap(),json!({"ocr":1,"audit":0,"receipts":2}));
        assert!(PreviewStore::owns_folder_image(&current,"local-key","later").unwrap());
        assert!(PreviewStore::owns_folder_image(&current,"business-key","later").unwrap());
        assert!(PreviewStore::owns_folder_image(&current,"safe-key","safe").unwrap());
        assert!(PreviewStore::owns_folder_image(&current,"pending-key","pending").unwrap());
        assert_eq!(recover_learning_records(&mut current,&backup,&business).unwrap(),json!({"ocr":0,"audit":0,"receipts":0}));
        backup.execute_batch("INSERT INTO folder_image_receipts(image_key,order_id) VALUES('conflict','old');
            INSERT INTO ocr_feedback(id,order_id,original_text,corrected_text,changes_json) VALUES('rollback','old','raw','corrected','[]');").unwrap();
        current.execute("INSERT INTO folder_image_receipts(image_key,order_id) VALUES('conflict','new')",[]).unwrap();
        assert!(recover_learning_records(&mut current,&backup,&business).is_err());
        assert_eq!(current.query_row("SELECT count(*) FROM ocr_feedback WHERE id='rollback'",[],|r|r.get::<_,i64>(0)).unwrap(),0);
        assert!(PreviewStore::owns_folder_image(&current,"conflict","new").unwrap());
    }
    #[cfg(all(windows,debug_assertions))]
    #[test]
    fn developer_test_preview_admission_precedes_fresh_and_existing_db_binding(){
        // Exercise the actual startup functions with the DEV CMD environment
        // in a separate process, never modifying the test runner's environment.
        const CHILD:&str="BANDO_PREVIEW_ADMISSION_REGRESSION_CHILD";
        if std::env::var_os(CHILD).is_none(){
            let f=Fixture::new();
            let status=std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact","preview_store::preview_security_tests::developer_test_preview_admission_precedes_fresh_and_existing_db_binding","--nocapture"])
                .env(CHILD,"1")
                .env("APPDATA",f.0.join("Roaming"))
                .env("LOCALAPPDATA",f.0.join("Local"))
                .env("BANDO_EGUI_DEVELOPER_TEST","1")
                .env("BANDO_HUB_GATEWAY","local")
                .env("BANDO_EGUI_UI_SAMPLE_DATA","0")
                .env_remove("BANDO_EGUI_BUSINESS_DB")
                .env_remove("BANDO_EGUI_CLIENT_INDEX")
                .status().unwrap();
            assert!(status.success(),"isolated DEV startup regression failed");
            return;
        }
        let roaming=PathBuf::from(std::env::var_os("APPDATA").unwrap());
        assert!(!roaming.exists());
        assert!(std::env::var_os("BANDO_EGUI_BUSINESS_DB").is_none());
        let guard=PreviewStore::process_access().expect("fresh TEST preview admission before DB binding");
        let directory=crate::business_state::test_preview_admission_directory().unwrap();
        let root=directory.parent().unwrap();
        let db=root.join("bando-hub-test.sqlite");
        let operating=root.parent().unwrap().join("bando-hub-v001.sqlite");
        assert!(directory.join("preview-access.lock").is_file());
        assert!(!db.exists(),"admission must not create the business DB");
        assert!(!operating.exists(),"admission must not create operating DB");
        assert!(preview_process_access(&directory,true).is_err());
        assert_eq!(crate::business_state::bind_existing_tauri_database().unwrap(),Some(db.clone()));
        assert_eq!(PreviewStore::directory().unwrap(),directory);
        let (_,conn)=PreviewStore::initialize_open(directory.clone()).unwrap();
        drop(conn);
        drop(guard);
        // Reproduce DEV CMD on the next launch, with an existing DB and
        // a cleared binding. An exclusive recovery lock still blocks admission.
        std::env::remove_var("BANDO_EGUI_BUSINESS_DB");
        let exclusive=preview_process_access(&directory,true).unwrap();
        assert!(PreviewStore::process_access().is_err());
        drop(exclusive);
        let guard=PreviewStore::process_access().expect("existing TEST preview admission before DB binding");
        assert_eq!(crate::business_state::bind_existing_tauri_database().unwrap(),Some(db));
        assert_eq!(PreviewStore::directory().unwrap(),directory);
        assert!(directory.join("egui-preview.sqlite3").is_file());
        assert!(!operating.exists());
        drop(guard);
    }
    #[cfg(windows)]
    #[test]
    fn preview_recovery_lock_excludes_active_processes(){
        let f=Fixture::new();
        let base=crate::private_storage::private_directory(&f.0.join("preview")).unwrap();
        let a=preview_process_access(&base,false).unwrap();
        let b=preview_process_access(&base,false).unwrap();
        assert!(preview_process_access(&base,true).is_err());
        drop(a);drop(b);
        let exclusive=preview_process_access(&base,true).unwrap();
        assert!(preview_process_access(&base,false).is_err());
        drop(exclusive);
        assert!(preview_process_access(&base,false).is_ok());
    }
    #[test]
    fn initialized_source_handle_preserves_cas(){
        let f=Fixture::new();
        let directory=f.0.join("preview");
        let (_,conn)=PreviewStore::initialize_open(directory.clone()).unwrap();
        let source=PreviewStore::read_source(&conn).unwrap();
        assert_eq!(PreviewStore::save_source_using(&source,None,&[],||Ok(conn)).unwrap(),source.revision+1);
        let (_,conn)=PreviewStore::initialize_open(directory.clone()).unwrap();
        assert!(PreviewStore::save_source_using(&source,None,&[],||Ok(conn)).is_err());
        let (_,conn)=PreviewStore::initialize_open(directory).unwrap();
        assert_eq!(PreviewStore::read_source(&conn).unwrap().revision,source.revision+1);
    }

    #[test]
    fn initialized_audit_context_does_not_take_another_writer_reservation(){
        let root=std::env::temp_dir().join(format!("bando-preview-audit-lock-{}",uuid::Uuid::new_v4()));
        std::fs::create_dir(&root).unwrap();
        let path=root.join("fixture.sqlite");
        let writer=rusqlite::Connection::open(&path).unwrap();
        writer.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE reception_edit_audit(id TEXT PRIMARY KEY);").unwrap();
        super::ensure_reception_audit_context(&writer).unwrap();
        writer.execute_batch("BEGIN IMMEDIATE;").unwrap();
        let reader=rusqlite::Connection::open(&path).unwrap();
        reader.busy_timeout(std::time::Duration::ZERO).unwrap();
        super::ensure_reception_audit_context(&reader).unwrap();
        assert!(reader.execute_batch("BEGIN IMMEDIATE;").is_err());
        writer.execute_batch("ROLLBACK;").unwrap();
        drop(reader);drop(writer);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn automatic_backup_preserves_preview_records_and_never_recreates_missing_primary(){
        let f=Fixture::new();
        let root=f.0.join("preview");
        let store=PreviewStore::initialize_at(root.clone()).unwrap();
        let conn=store.open_connection().unwrap();
        conn.execute("UPDATE working_source SET raw='합성 발주 원문' WHERE id=1",[]).unwrap();
        conn.execute("INSERT INTO ocr_feedback(id,order_id,original_text,corrected_text,changes_json) VALUES('a','order','원문','수정문','[]')",[]).unwrap();
        conn.execute("INSERT INTO reception_edit_audit(id,order_id,source_raw,initial_analysis_json,before_rows_json,after_rows_json,recorded_at) VALUES('b','order','원문','{}','[]','[]','2026-11-30')",[]).unwrap();
        conn.execute("INSERT INTO folder_image_receipts(image_key,order_id) VALUES('image','order')",[]).unwrap();
        let day=chrono::NaiveDate::from_ymd_opt(2026,11,30).unwrap();
        let saved=PreviewStore::automatic_backup_at(root.clone(),day).unwrap().unwrap();
        assert!(PreviewStore::automatic_backup_at(root.clone(),day).unwrap().is_none());
        let backup=Connection::open_with_flags(&saved,OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        PreviewStore::validate_backup(&backup).unwrap();
        assert_eq!(PreviewStore::read_source(&backup).unwrap().raw,"합성 발주 원문");
        for table in ["ocr_feedback","reception_edit_audit","folder_image_receipts"]{
            assert_eq!(backup.query_row(&format!("SELECT count(*) FROM {table}"),[],|r|r.get::<_,i64>(0)).unwrap(),1);
        }
        drop(backup);drop(conn);
        fs::remove_file(store.path()).unwrap();
        assert!(PreviewStore::initialize_at(root.clone()).is_err());
        assert!(PreviewStore::automatic_backup_at(root.clone(),day).is_err());
        assert!(!store.path().exists());
        assert_eq!(bando_data_access::backup_service::list_backups(&root).unwrap().len(),1);
    }
    #[test]
    fn existing_identity_is_checked_before_wal_and_bytes_are_preserved(){
        let f=Fixture::new();
        let base=crate::private_storage::private_directory(&f.0.join("preview")).unwrap();
        let path=base.join("egui-preview.sqlite3");
        assert!(!prepare_preview_primary(&path).unwrap());
        let conn=Connection::open(&path).unwrap();
        conn.execute_batch("CREATE TABLE unrelated(value TEXT); INSERT INTO unrelated VALUES('synthetic');").unwrap();
        drop(conn);
        let bytes=fs::read(&path).unwrap();
        assert!(prepare_preview_primary(&path).unwrap());
        assert!(verify_preview_identity(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(),bytes);
        assert!(!base.join("egui-preview.sqlite3-wal").exists());
        let conn=Connection::open(&path).unwrap();
        conn.execute_batch("CREATE TABLE preview_meta(key TEXT PRIMARY KEY,value TEXT NOT NULL);").unwrap();
        conn.execute("INSERT INTO preview_meta VALUES('signature',?1)",[SIGNATURE]).unwrap();
        drop(conn);
        verify_preview_identity(&path).unwrap();
        let conn=PreviewStore{path}.open_connection().unwrap();
        let value:String=conn.query_row("SELECT value FROM unrelated",[],|r|r.get(0)).unwrap();
        assert_eq!(value,"synthetic");
    }
}
