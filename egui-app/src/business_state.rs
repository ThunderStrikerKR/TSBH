//! Consistent read-only reconstruction of the Tauri v2 business snapshot.
//! This adapter is not an order writer. It cannot change app_state, relational
//! rows, receipts or the revision. On Windows, the existing Tauri app-data
//! path is discovered without creating any operational file. Release uses
//! the existing operating DB; debug builds never auto-discover it. Explicit
//! isolated unit/integration fixtures remain available to the test harness.

use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::path::PathBuf;

#[path="test_workspace_init.rs"]
mod test_workspace_init;
#[path="developer_ui_samples.rs"]
mod developer_ui_samples;

/// The Tauri app-data path is RoamingAppData/{identifier}. Read the identifier
/// from the exact bundled Tauri configuration rather than making up a second
/// egui directory. This function is pure, so path precedence can be tested
/// without touching the actual employee files.
fn tauri_database_path(roaming:&std::path::Path)->Result<PathBuf,String>{
    let config:Value=serde_json::from_str(include_str!("../../src-tauri/tauri.conf.json"))
        .map_err(|_|"Tauri 프로그램 식별자 설정을 읽지 못했습니다.".to_owned())?;
    if config.pointer("/app/appDirectoriesOverride").is_some_and(|v|!v.is_null()){
        return Err("Tauri 데이터 폴더가 별도로 지정돼 있어 자동 연결을 중단했습니다.".into());
    }
    let identifier=config.get("identifier").and_then(Value::as_str)
        .filter(|id|!id.is_empty() && !id.contains('/') && !id.contains('\\'))
        .ok_or("Tauri 프로그램 식별자가 올바르지 않습니다.")?;
    Ok(roaming.join(identifier).join("bando-hub-v001.sqlite"))
}

// Compatibility entry for existing business callers; the launch profile
// is shared with native window persistence, not owned by the database.
pub use crate::launch_profile::test_launch;
fn test_database_path(roaming:&std::path::Path)->Result<PathBuf,String>{
    let production=tauri_database_path(roaming)?;
    Ok(production.parent().ok_or("업무 DB 폴더 오류")?
        .join("developer-test").join("bando-hub-test.sqlite"))
}
fn checked_test_database(roaming:&std::path::Path)->Result<PathBuf,String>{
    let production=tauri_database_path(roaming)?;
    let root=production.parent().ok_or("업무 DB 폴더 오류")?
        .canonicalize().map_err(|_|"업무 DB 폴더 확인 실패")?;
    let expected=root.join("developer-test").join("bando-hub-test.sqlite");
    let db=test_database_path(roaming)?;
    let actual=db.canonicalize().map_err(|_|"기존 테스트 DB가 없습니다. 운영 DB를 사용하지 않습니다.")?;
    if actual!=expected || !actual.is_file() ||
        production.canonicalize().ok().as_ref()==Some(&actual){
        return Err("테스트 DB 경로가 격리된 위치와 일치하지 않습니다.".into());
    }
    Ok(actual)
}
fn test_path()->Result<PathBuf,String>{
    let roaming=std::env::var_os("APPDATA").ok_or("APPDATA 누락")?;
    let root=std::path::Path::new(&roaming);
    if !root.is_absolute(){return Err("테스트 데이터 폴더가 절대 경로가 아닙니다.".into());}
    checked_test_database(root)
}
pub fn test_directory(name:&str)->Result<PathBuf,String>{
    if !matches!(name,"Excel"|"factory-inbox"|"order-image-inbox"|"preview"){
        return Err("허용되지 않은 테스트 폴더".into());
    }
    let db=authorized_business_write_path()?;
    let root=db.parent().ok_or("테스트 DB 폴더 오류")?;
    let folder=root.join(name);
    std::fs::create_dir_all(&folder).map_err(|e|e.to_string())?;
    let actual=folder.canonicalize().map_err(|e|e.to_string())?;
    if actual!=folder || !actual.is_dir(){return Err("테스트 폴더 격리 위반".into());}
    Ok(actual)
}
fn prepare_test_directories(db:&PathBuf)->Result<(),String>{
    let mut conn=Connection::open_with_flags(db,OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e|e.to_string())?;
    conn.busy_timeout(std::time::Duration::from_secs(5)).map_err(|e|e.to_string())?;
    conn.execute_batch("PRAGMA foreign_keys=ON").map_err(|e|e.to_string())?;
    let state=bando_data_access::read_v2_settings_snapshot(&conn)?;
    let mut changes=serde_json::Map::new();
    let mut expected=serde_json::Map::new();
    for (key,name) in [("excelDirectory","Excel"),("factoryReplyDirectory","factory-inbox"),
        ("orderImageInboxDirectory","order-image-inbox")]{
        let dir=test_directory(name)?;
        let value=Value::String(dir.to_string_lossy().into_owned());
        let old=state["settings"].get(key).unwrap_or(&Value::Null);
        if old!=&value{
            changes.insert(key.into(),value);
            expected.insert(key.into(),old.clone());
        }
    }
    if !changes.is_empty(){
        // Only the already-validated isolated DB is touched, before workers.
        bando_data_access::patch_settings_v2(&mut conn,false,&Value::Object(changes),&Value::Object(expected))?;
    }
    Ok(())
}

/// A developer test workspace is not a valid operating database.
/// Check both lexical and canonical paths (including aliases/junctions).
fn retired_workspace_path(path:&std::path::Path)->bool{
    path.components().any(|part|{
        let name=part.as_os_str().to_string_lossy();
        name.eq_ignore_ascii_case("developer-test") ||
        name.eq_ignore_ascii_case("bando-hub-test.sqlite")
    })
}
fn reject_retired_workspace(path:&std::path::Path)->Result<(),String>{
    if retired_workspace_path(path) ||
        path.canonicalize().ok().is_some_and(|p|retired_workspace_path(&p)){
        return Err("폐기된 개발자 DB는 운영 DB로 사용할 수 없습니다.".into());
    }
    Ok(())
}

/// Existing DB read-only auto-binding happens once at the app entrypoint,
/// before any workers start. Explicit configured DB/index or HTTP gateway wins.
/// Debug builds cannot silently bind the production database.
/// No schema creation, copies, migrations or edits are performed here.
pub fn bind_existing_tauri_database() -> Result<Option<PathBuf>,String>{
    if std::env::var("BANDO_EGUI_DEVELOPER_TEST").ok().as_deref()==Some("1"){
        if !test_launch(){return Err("테스트 실행은 Windows 디버그 빌드에서만 허용됩니다.".into());}
        let roaming=std::env::var_os("APPDATA").ok_or("APPDATA 누락")?;
        if !std::path::Path::new(&roaming).is_absolute(){return Err("테스트 데이터 폴더가 절대 경로가 아닙니다.".into());}
        let candidate=test_database_path(std::path::Path::new(&roaming))?;
        if !candidate.exists(){
            // Never clone the operating DB. Only a new dedicated test file
            // from the bundled seed may be created, under a verified root.
            let operating=tauri_database_path(std::path::Path::new(&roaming))?;
            let base=operating.parent().ok_or("업무 DB 폴더 오류")?;
            std::fs::create_dir_all(base).map_err(|e|e.to_string())?;
            let canonical_base=base.canonicalize().map_err(|e|e.to_string())?;
            let dir=canonical_base.join("developer-test");
            std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
            if dir.canonicalize().map_err(|e|e.to_string())?!=dir{
                return Err("테스트 폴더가 격리 경로와 일치하지 않습니다.".into());
            }
            test_workspace_init::initialize_new(&dir.join("bando-hub-test.sqlite"))?;
        }
        let db=test_path()?;
        // Ignore inherited operational paths, indexes and remote gateways.
        std::env::set_var("BANDO_HUB_GATEWAY","local");
        std::env::remove_var("BANDO_EGUI_CLIENT_INDEX");
        std::env::set_var("BANDO_EGUI_BUSINESS_DB",&db);
        prepare_test_directories(&db)?;
        developer_ui_samples::seed_if_requested()?;
        return Ok(Some(db));
    }
    let mode=std::env::var("BANDO_HUB_GATEWAY").unwrap_or_else(|_|"local".into());
    if mode.trim().eq_ignore_ascii_case("http"){
        // Remote mode is selected explicitly. Do not allow inherited local
        // paths or local-only worker flags to mix data sources.
        clear_local_binding(|name|std::env::remove_var(name));
        return Ok(None);
    }
    if !cfg!(windows){return Ok(None);}
    if !mode.trim().eq_ignore_ascii_case("local"){
        return Err("BANDO_HUB_GATEWAY는 local 또는 http여야 합니다.".into());
    }
    let explicit=std::env::var_os("BANDO_EGUI_BUSINESS_DB")
        .filter(|v|!v.is_empty()).map(PathBuf::from);
    if let Some(path)=explicit.as_ref(){reject_retired_workspace(path)?;}
    let indexed=std::env::var_os("BANDO_EGUI_CLIENT_INDEX").is_some_and(|v|!v.is_empty());
    if indexed{
        if explicit.is_some(){
            return Err("거래처 JSON 인덱스와 업무 DB를 함께 연결할 수 없습니다.".into());
        }
        return Ok(None);
    }
    if cfg!(debug_assertions){return Ok(explicit);}
    let standard=std::env::var_os("APPDATA").filter(|v|!v.is_empty())
        .map(|roaming|tauri_database_path(std::path::Path::new(&roaming))).transpose()?;
    let path=match explicit.as_ref(){
        Some(path)=>path.clone(),
        None=>standard.clone().ok_or("운영 데이터 폴더를 확인할 수 없습니다. 기존 업무 데이터를 확인해 주세요.")?,
    };
    validate_existing_operating_db(&path)?;
    // Bind the validated absolute file. Only the standard operating path
    // may be written; an explicit nonstandard connection is read-only.
    let path=path.canonicalize().map_err(|e|e.to_string())?;
    std::env::set_var("BANDO_EGUI_BUSINESS_DB",&path);
    Ok(Some(path))
}

fn standard_write_path(path:&std::path::Path,standard:&std::path::Path)->Result<PathBuf,String>{
    let actual=path.canonicalize().map_err(|e|e.to_string())?;
    let expected=standard.canonicalize().map_err(|_|"표준 운영 DB 경로를 확인하지 못했습니다.")?;
    if actual!=expected || !actual.is_file(){
        return Err("표준 운영 DB 이외의 연결은 읽기 전용입니다.".into());
    }
    reject_retired_workspace(&actual)?;
    Ok(actual)
}

fn validate_existing_operating_db(path:&std::path::Path)->Result<(),String>{
    reject_retired_workspace(path)?;
    if !path.is_file(){
        return Err("기존 운영 DB가 없습니다. 백업 및 기존 데이터 위치를 확인해 주세요. 새 업무 DB를 생성하지 않았습니다.".into());
    }
    // A malformed existing file is NOT a reason to silently load a preview
    // seed. Fail here without touching it; Tauri owns all migrations.
    let connection=Connection::open_with_flags(
        path,OpenFlags::SQLITE_OPEN_READ_ONLY
    ).map_err(|_|"기존 Tauri 업무 DB를 읽기 전용으로 열지 못했습니다.".to_owned())?;
    connection.execute_batch("PRAGMA query_only=ON; PRAGMA busy_timeout=2000;")
        .map_err(|_|"기존 업무 DB를 읽기 전용으로 검증하지 못했습니다.".to_owned())?;
    let version:i64=connection.query_row(
        "SELECT version FROM core_schema WHERE key='business-core'",[],|r|r.get(0)
    ).map_err(|_|"기존 Tauri DB의 업무 스키마를 확인하지 못했습니다.".to_owned())?;
    if version!=2{
        return Err("기존 Tauri DB의 업무 스키마 버전이 지원되지 않습니다. 자동 변경하지 않았습니다.".into());
    }
    Ok(())
}

fn clear_local_binding(mut remove:impl FnMut(&str)){
    remove("BANDO_EGUI_BUSINESS_DB");
    remove("BANDO_EGUI_CLIENT_INDEX");
}

/// Session-only explanation of the actual DB boundary, not a write grant.
pub(crate) fn production_write_warning()->Option<String>{
    if !cfg!(windows)||cfg!(debug_assertions)||
        std::env::var("BANDO_HUB_GATEWAY").ok().is_some_and(|mode|mode.trim().eq_ignore_ascii_case("http")){
        return None;
    }
    authorized_business_write_path().err().map(|reason|format!("업무 기능 수정 제한: {reason}"))
}

#[cfg(test)]
mod production_launch_defaults_tests{
    use super::{checked_write_target,clear_local_binding,standard_write_path,validate_existing_operating_db};
    use rusqlite::{Connection,ErrorCode};
    #[test]
    fn remote_mode_detaches_local_paths(){
        let mut removed=Vec::new();
        clear_local_binding(|name|removed.push(name.to_owned()));
        assert_eq!(removed,["BANDO_EGUI_BUSINESS_DB","BANDO_EGUI_CLIENT_INDEX"]);
    }
    #[test]
    fn existing_standard_identity_and_read_validation_preserve_data(){
        let root=std::env::temp_dir().join(format!("bando-launch-{}",uuid::Uuid::new_v4()));
        std::fs::create_dir(&root).unwrap();
        let path=root.join("standard.sqlite");
        let other=root.join("other.sqlite");
        let missing=root.join("missing.sqlite");
        let conn=Connection::open(&path).unwrap();
        conn.execute_batch("CREATE TABLE core_schema(key TEXT PRIMARY KEY,version INTEGER); INSERT INTO core_schema VALUES('business-core',2); CREATE TABLE sample(value INTEGER); INSERT INTO sample VALUES(7);").unwrap();
        drop(conn);
        drop(Connection::open(&other).unwrap());
        assert_eq!(standard_write_path(&root.join(".").join("standard.sqlite"),&path).unwrap(),path.canonicalize().unwrap());
        assert!(standard_write_path(&other,&path).is_err());
        assert!(standard_write_path(&missing,&path).is_err());
        assert!(validate_existing_operating_db(&other).is_err());
        // A schema-valid backup is still not an authorized operating target.
        std::fs::copy(&path,&other).unwrap();
        validate_existing_operating_db(&other).unwrap();
        assert!(standard_write_path(&other,&path).is_err());
        validate_existing_operating_db(&path).unwrap();
        assert!(validate_existing_operating_db(&missing).is_err());
        assert!(!missing.exists());
        let test_dir=root.join("developer-test");
        std::fs::create_dir(&test_dir).unwrap();
        let test_db=test_dir.join("bando-hub-test.sqlite");
        std::fs::copy(&path,&test_db).unwrap();
        let isolated=test_db.canonicalize().unwrap();
        // Run the same production target check for each supported mode.
        assert!(checked_write_target(&path,None,false,Some(&path)).is_ok());
        assert!(checked_write_target(&other,None,false,Some(&path)).is_err());
        assert!(checked_write_target(&test_db,None,false,Some(&path)).is_err());
        assert!(checked_write_target(&path,None,true,None).is_err());
        assert!(checked_write_target(&test_db,Some(&isolated),true,None).is_ok());
        assert!(checked_write_target(&path,Some(&isolated),true,None).is_err());
        assert!(checked_write_target(&missing,None,false,Some(&path)).is_err());
        // An existing writer owns a RESERVED lock in rollback-journal
        // mode. Startup's read-only validation must still succeed.
        let owner=Connection::open(&path).unwrap();
        owner.execute_batch("PRAGMA journal_mode=DELETE; BEGIN IMMEDIATE;").unwrap();
        validate_existing_operating_db(&path).unwrap();
        let contender=Connection::open(&path).unwrap();
        contender.busy_timeout(std::time::Duration::ZERO).unwrap();
        let blocked=contender.execute_batch("BEGIN IMMEDIATE;").unwrap_err();
        assert_eq!(blocked.sqlite_error_code(),Some(ErrorCode::DatabaseBusy));
        owner.execute_batch("ROLLBACK;").unwrap();
        contender.execute_batch("BEGIN IMMEDIATE; ROLLBACK;").unwrap();
        assert_eq!(contender.query_row("SELECT value FROM sample",[],|row|row.get::<_,i64>(0)).unwrap(),7);
        drop(contender);
        drop(owner);
        std::fs::remove_dir_all(root).unwrap();
    }

}

/// All local business writes require the standard operating DB or the
/// verified isolated developer TEST DB. Ordinary Debug is read-only.
/// Compiled unit-test harnesses retain explicitly supplied isolated fixtures.
pub fn authorized_business_write_path() -> Result<PathBuf,String> {
    if !std::env::var("BANDO_HUB_GATEWAY").unwrap_or_else(|_|"local".into())
        .trim().eq_ignore_ascii_case("local"){
        return Err("로컬 업무 DB 저장은 로컬 연결에서만 허용됩니다.".into());
    }
    let path=std::env::var_os("BANDO_EGUI_BUSINESS_DB")
        .filter(|v|!v.is_empty()).map(PathBuf::from)
        .ok_or("운영 DB가 연결되지 않았습니다.")?;
    if std::env::var_os("BANDO_EGUI_CLIENT_INDEX").is_some_and(|v|!v.is_empty()){
        return Err("거래처 JSON 인덱스를 운영 DB 저장과 함께 사용할 수 없습니다.".into());
    }
    let isolated=if test_launch(){Some(test_path()?)}else{None};
    // Only the compiled unit-test harness (never the deployed executable)
    // may explicitly supply a synthetic fixture instead of the standard DB.
    if cfg!(test) && isolated.is_none(){
        if !path.is_file(){return Err("지정한 업무 DB 파일이 없습니다. 새 DB를 만들지 않았습니다.".into());}
        reject_retired_workspace(&path)?;
        return Ok(path);
    }
    let standard=if isolated.is_none()&&!cfg!(debug_assertions){
        let roaming=std::env::var_os("APPDATA").filter(|v|!v.is_empty())
            .ok_or("표준 운영 데이터 폴더를 확인할 수 없습니다.")?;
        let root=std::path::Path::new(&roaming);
        if !root.is_absolute(){return Err("운영 데이터 폴더가 절대 경로가 아닙니다.".into());}
        Some(tauri_database_path(root)?)
    }else{None};
    checked_write_target(&path,isolated.as_deref(),cfg!(debug_assertions),standard.as_deref())
}

fn checked_write_target(path:&std::path::Path,isolated:Option<&std::path::Path>,debug:bool,
    standard:Option<&std::path::Path>)->Result<PathBuf,String>{
    if !path.is_file(){
        return Err("지정한 업무 DB 파일이 없습니다. 새 DB를 만들지 않았습니다.".into());
    }
    if let Some(expected)=isolated{
        let actual=path.canonicalize().map_err(|e|e.to_string())?;
        if actual!=expected{return Err("테스트 실행은 격리 테스트 DB에만 저장할 수 있습니다.".into());}
        return Ok(actual);
    }
    reject_retired_workspace(path)?;
    if debug{
        return Err("디버그 빌드에서는 운영 DB에 저장할 수 없습니다. Release 실행파일을 사용하세요.".into());
    }
    standard_write_path(path,standard.ok_or("표준 운영 DB 경로를 확인하지 못했습니다.")?)
}

/// Explicit startup maintenance, separate from read-only DB binding.
/// Existing DB only, with verified backup and revision-CAS in the shared
/// data-access migration. Never run for an ordinary debug or HTTP session.
pub fn migrate_bound_product_colors() -> Result<usize,String> {
    let path=authorized_business_write_path()?;
    // Inspect a consistent catalog snapshot without a write connection.
    // The shared migration rechecks current data and keeps its backup/CAS
    // contract if normalization is required.
    let mut catalog=load_catalog()?;
    if bando_data_access::product_colors::normalize_catalog_attributes(&mut catalog)?==0{return Ok(0);}
    let root=path.parent().ok_or("상품 색상 정리 백업 경로를 확인할 수 없습니다.")?;
    let mut conn=Connection::open_with_flags(&path,OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e|e.to_string())?;
    conn.busy_timeout(std::time::Duration::from_secs(5)).map_err(|e|e.to_string())?;
    conn.execute_batch("PRAGMA foreign_keys=ON").map_err(|e|e.to_string())?;
    bando_data_access::product_colors::migrate_v2(&mut conn,root)
}

/// Backward-compatible client adapter; all direct writers use the same guard.
pub fn authorized_client_write_path() -> Result<PathBuf,String> {
    authorized_business_write_path()
}

/// The live catalog requires a real v2 Tauri DB. A seed fallback would mix
/// unrelated product IDs with prices and freight rules.
pub fn load() -> Result<Value,String> {
    load_projection(ReadScope::Full)
}

/// The operational catalog does not require order/recipient/item records.
/// Keep the same path, schema, revision and read-only transaction checks as
/// the full business snapshot, but avoid loading unrelated customer orders.
pub fn load_catalog() -> Result<Value,String> {
    load_projection(ReadScope::Catalog)
}
pub fn load_reception_catalog()->Result<Value,String>{
    load_projection(ReadScope::ReceptionCatalog)
}

pub fn load_settings_metadata()->Result<Value,String>{
    load_projection(ReadScope::Settings)
}

pub fn load_export_metadata()->Result<Value,String>{
    load_projection(ReadScope::Exports)
}

/// Recommendation-only typed evidence; never use it for order editing.
pub fn load_recommendation_state(client:&str)
    ->Result<bando_data_access::recommendation_evidence::RecommendationSnapshot,String>{
    let conn=open_read_projection()?;
    let snapshot=bando_data_access::read_v2_recommendation_snapshot(&conn,client)?;
    finish_read_projection(&conn,&snapshot.catalog)?;
    Ok(snapshot)
}

enum ReadScope{Full,Catalog,ReceptionCatalog,Settings,Exports}

fn open_read_projection()->Result<Connection,String>{
    let path=std::env::var_os("BANDO_EGUI_BUSINESS_DB")
        .filter(|p|!p.is_empty())
        .map(PathBuf::from)
        .ok_or("기존 운영 DB를 찾지 못했습니다. 원본 DB를 새로 생성하거나 초기화하지 않았습니다.")?;
    if test_launch(){
        if path.canonicalize().map_err(|e|e.to_string())?!=test_path()?{
            return Err("테스트 실행은 격리 테스트 DB만 조회할 수 있습니다.".into());
        }
    }else{reject_retired_workspace(&path)?;}
    if std::env::var_os("BANDO_EGUI_CLIENT_INDEX").is_some_and(|p|!p.is_empty()) {
        return Err("JSON 거래처 인덱스는 주문 가격 변경의 근거가 될 수 없습니다. 운영 DB 읽기 전용 연결을 사용하세요.".into());
    }
    if !path.is_file() {return Err("연결한 운영 DB 파일을 찾지 못했습니다.".into());}
    let conn=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_|"운영 DB를 읽기 전용으로 열지 못했습니다.".to_owned())?;
    conn.execute_batch("PRAGMA query_only=ON; PRAGMA busy_timeout=2000; BEGIN DEFERRED TRANSACTION;")
        .map_err(|_|"운영 DB 읽기 전용 트랜잭션을 열지 못했습니다.".to_owned())?;
    // Keep all table reads inside ONE consistent snapshot. Concurrent
    // production writes cannot mix old orders with new prices.
    let version:i64=conn.query_row(
        "SELECT version FROM core_schema WHERE key='business-core'",[],|r|r.get(0)
    ).map_err(|_|"운영 DB 스키마 버전을 확인하지 못했습니다.".to_owned())?;
    if version!=2 {return Err("지원되지 않는 운영 DB 스키마입니다. 아무 것도 저장하지 않았습니다.".into());}
    Ok(conn)
}
fn load_projection(scope:ReadScope)->Result<Value,String>{
    let conn=open_read_projection()?;
    // Share the same app_state and catalog-hydration rules with Tauri.
    let state=match scope{
        ReadScope::Full=>bando_data_access::read_v2_snapshot(&conn)?,
        ReadScope::Catalog=>bando_data_access::read_v2_catalog_snapshot(&conn)?,
        ReadScope::ReceptionCatalog=>{
            let mut catalog=bando_data_access::read_v2_catalog_snapshot(&conn)?;
            // Only compact match metadata, not recipients/items or raw orders.
            let mut stmt=conn.prepare("SELECT json_extract(payload,'$.clientId'),
                json_extract(payload,'$.clientMatch.chatTitle'), COUNT(*)
                FROM core_orders
                WHERE coalesce(json_extract(payload,'$.confirmedAt'),'')<>'' 
                AND coalesce(json_extract(payload,'$.deletedAt'),'')=''
                AND json_extract(payload,'$.clientMatch.source') IN ('KAKAO_TITLE','KAKAO_REMEMBERED')
                AND coalesce(json_extract(payload,'$.clientMatch.chatTitle'),'')<>''
                GROUP BY 1,2").map_err(|e|e.to_string())?;
            let records=stmt.query_map([],|row|Ok((row.get::<_,String>(0)?,
                row.get::<_,String>(1)?,row.get::<_,u64>(2)?))).map_err(|e|e.to_string())?;
            let mut counts=serde_json::Map::new();
            for record in records{
                let (id,title,count)=record.map_err(|e|e.to_string())?;
                let title=crate::gateway::kakao_title_key(&title);
                let entry=counts.entry(title).or_insert_with(||serde_json::json!({}));
                let previous=entry.get(&id).and_then(Value::as_u64).unwrap_or(0);
                entry[&id]=serde_json::json!(previous.saturating_add(count));
            }
            catalog["confirmedTitleCounts"]=Value::Object(counts);
            catalog
        },
        ReadScope::Settings=>bando_data_access::read_v2_settings_snapshot(&conn)?,
        ReadScope::Exports=>bando_data_access::read_v2_export_metadata(&conn)?,
    };
    finish_read_projection(&conn,&state)?;
    Ok(state)
}
fn finish_read_projection(conn:&Connection,state:&Value)->Result<(),String>{
    let revision=state.get("revision").and_then(Value::as_u64)
        .ok_or("운영 DB revision을 확인할 수 없습니다.")?;
    if revision==u64::MAX{return Err("운영 DB revision 범위를 확인할 수 없습니다.".into());}
    conn.execute_batch("COMMIT")
        .map_err(|_|"운영 DB 읽기 트랜잭션을 완료하지 못했습니다.".to_owned())?;
    Ok(())
}


#[cfg(test)]
mod auto_database_location_tests {
    use super::*;
    #[test]
    fn resolves_only_the_existing_operating_database(){
        let root=std::path::Path::new("roaming-root");
        let production=tauri_database_path(root).unwrap();
        assert!(production.ends_with(
            std::path::Path::new("com.bandostand.bandohub.tauri")
                .join("bando-hub-v001.sqlite")));
        assert!(!retired_workspace_path(&production));
    }
    #[test]
    fn developer_test_location_is_distinct_from_operating_database(){
        let root=std::path::Path::new("roaming-root");
        let test=test_database_path(root).unwrap();
        assert!(test.ends_with("developer-test/bando-hub-test.sqlite"));
        assert_ne!(test,tauri_database_path(root).unwrap());
        assert!(reject_retired_workspace(&test).is_err());
    }
    #[test]
    fn retired_workspace_cannot_be_selected_as_operating_database(){
        let root=std::path::Path::new("roaming-root");
        assert!(reject_retired_workspace(&root.join("developer-test").join("other.sqlite")).is_err());
        assert!(reject_retired_workspace(&root.join("BANDO-HUB-TEST.SQLITE")).is_err());
        assert!(reject_retired_workspace(&root.join("bando-freight-gateway-e2e.sqlite")).is_ok());
    }
}
