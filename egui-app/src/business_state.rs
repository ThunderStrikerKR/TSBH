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
    checked_test_database(std::path::Path::new(&roaming))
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

fn plain_entry(path:&std::path::Path,directory:bool)->Result<(),String>{
    let meta=std::fs::symlink_metadata(path)
        .map_err(|_|"업무 DB 또는 보관 경로를 확인할 수 없습니다.")?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0{
            return Err("업무 DB 경로에 연결 또는 재분석 지점을 사용할 수 없습니다.".into());
        }
    }
    if meta.file_type().is_symlink() ||
        (directory && !meta.is_dir()) || (!directory && !meta.is_file()){
        return Err("업무 DB 경로의 파일 형식이 올바르지 않습니다.".into());
    }
    Ok(())
}
// Preserve explicitly selected external databases as well as the standard
// operating DB. Validate the actual file and SQLite sidecars before opening.
// This is a path check, not a guarantee against concurrent external changes.
fn checked_existing_db_path(path:&std::path::Path)->Result<PathBuf,String>{
    let parent=path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or_else(||std::path::Path::new("."));
    plain_entry(parent,true)?;
    plain_entry(path,false)?;
    let canonical=path.canonicalize().map_err(|_|"업무 DB 경로 확인 실패")?;
    let expected=parent.canonicalize().map_err(|_|"업무 DB 폴더 확인 실패")?
        .join(path.file_name().ok_or("업무 DB 이름 오류")?);
    if canonical!=expected{return Err("업무 DB 경로가 변경되었습니다.".into())}
    plain_entry(&canonical,false)?;
    for suffix in ["-wal","-shm","-journal"]{
        let mut name=canonical.as_os_str().to_os_string();name.push(suffix);
        let side=PathBuf::from(name);
        match std::fs::symlink_metadata(&side){
            Ok(_)=>plain_entry(&side,false)?,
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
            Err(_)=>return Err("운영 DB 보조 파일 경로 확인 실패".into()),
        }
    }
    Ok(canonical)
}

pub(crate) fn authorized_business_read_path()->Result<PathBuf,String>{
    if !std::env::var("BANDO_HUB_GATEWAY").unwrap_or_else(|_|"local".into()).trim().eq_ignore_ascii_case("local"){
        return Err("로컬 업무 DB 조회는 로컬 연결에서만 허용됩니다.".into());
    }
    if std::env::var_os("BANDO_EGUI_CLIENT_INDEX").is_some_and(|v|!v.is_empty()){
        return Err("거래처 JSON 인덱스와 업무 DB를 함께 연결할 수 없습니다.".into());
    }
    let path=std::env::var_os("BANDO_EGUI_BUSINESS_DB").filter(|v|!v.is_empty()).map(PathBuf::from)
        .ok_or("운영 DB가 연결되지 않았습니다.")?;
    let actual=checked_existing_db_path(&path)?;
    if test_launch(){
        if actual!=test_path()?{return Err("테스트 실행은 격리 테스트 DB만 조회할 수 있습니다.".into())}
    }else if retired_workspace_path(&path)||retired_workspace_path(&actual){
        return Err("폐기된 개발자 DB는 운영 DB로 사용할 수 없습니다.".into());
    }
    Ok(actual)
}

fn validate_business_schema(conn:&Connection)->Result<(),String>{
    let version:i64=conn.query_row(
        "SELECT version FROM core_schema WHERE key='business-core'",[],|r|r.get(0)
    ).map_err(|_|"운영 DB 스키마 버전을 확인하지 못했습니다.")?;
    if version!=2{return Err("지원되지 않는 운영 DB 스키마입니다. 자동 변경하지 않았습니다.".into())}
    Ok(())
}
// Every native egui business connection retains a shared admission token
// until its SQLite handle closes. Only an explicit restore needs exclusive
// admission. Ordinary readers/writers remain concurrent; SQLite still owns
// their transaction ordering. Try rather than block the UI or nested callers.
static BUSINESS_ACCESS:std::sync::RwLock<()>=std::sync::RwLock::new(());
pub(crate) const RESTORE_IN_PROGRESS:&str="업무 DB 복원 중입니다. 복원이 끝난 후 다시 시도하세요.";
struct BusinessAccess<'a>{
    _shared:Option<std::sync::RwLockReadGuard<'a,()>>,
    _restore:Option<std::sync::RwLockWriteGuard<'a,()>>,
}
fn acquire_business_access(gate:&std::sync::RwLock<()>,restore:bool)->Result<BusinessAccess<'_>,String>{
    if restore{
        let guard=gate.try_write().map_err(|_|"다른 업무 작업이 진행 중입니다. 작업이 끝난 후 복원을 다시 시도하세요.")?;
        Ok(BusinessAccess{_shared:None,_restore:Some(guard)})
    }else{
        let guard=gate.try_read().map_err(|error|match error{
            std::sync::TryLockError::WouldBlock=>RESTORE_IN_PROGRESS,
            std::sync::TryLockError::Poisoned(_)=>"업무 DB 접근 상태를 확인하지 못했습니다.",
        })?;
        Ok(BusinessAccess{_shared:Some(guard),_restore:None})
    }
}
pub(crate) struct BusinessConnection{
    // Field drop order closes SQLite before releasing the admission token.
    connection:Connection,
    _access:BusinessAccess<'static>,
    bound_path:PathBuf,
}
impl BusinessConnection{
    /// Resolve only this connection's approved DB backup workspace. Callers
    /// cannot supply a second database path to the backup policy.
    pub(crate) fn backup_base(&self,create:bool)->Result<Option<PathBuf>,String>{
        business_backup_base(&self.bound_path,create)
    }
}
impl std::ops::Deref for BusinessConnection{
    type Target=Connection;
    fn deref(&self)->&Connection{&self.connection}
}
impl std::ops::DerefMut for BusinessConnection{
    fn deref_mut(&mut self)->&mut Connection{&mut self.connection}
}

/// Open an already authorized business DB without CREATE, then validate the
/// schema on that same handle before any business mutation or query.
pub(crate) fn open_business_connection(path:impl AsRef<std::path::Path>,flags:OpenFlags)->Result<BusinessConnection,String>{
    open_business_connection_with_access(Some(path.as_ref()),flags,false)
}
/// Open the configured DB directly when the caller does not need a prior
/// path for filesystem work. Authorization is checked once, at open time.
pub(crate) fn open_bound_business_connection(flags:OpenFlags)->Result<BusinessConnection,String>{
    open_business_connection_with_access(None,flags,false)
}
pub(crate) fn open_restore_connection(path:impl AsRef<std::path::Path>)->Result<BusinessConnection,String>{
    open_business_connection_with_access(Some(path.as_ref()),OpenFlags::SQLITE_OPEN_READ_WRITE,true)
}
fn open_business_connection_with_access(supplied:Option<&std::path::Path>,flags:OpenFlags,restore:bool)->Result<BusinessConnection,String>{
    if flags!=OpenFlags::SQLITE_OPEN_READ_ONLY&&flags!=OpenFlags::SQLITE_OPEN_READ_WRITE{
        return Err("업무 DB 연결 모드가 올바르지 않습니다.".into())
    }
    let access=acquire_business_access(&BUSINESS_ACCESS,restore)?;
    let allowed=if flags==OpenFlags::SQLITE_OPEN_READ_WRITE{
        authorized_business_write_path()?
    }else{authorized_business_read_path()?};
    if supplied.is_some_and(|path|path!=allowed){return Err("업무 DB 연결 경로가 변경되었습니다.".into())}
    let conn=Connection::open_with_flags(&allowed,flags)
        .map_err(|_|"기존 업무 DB를 열지 못했습니다.")?;
    conn.busy_timeout(std::time::Duration::from_secs(5)).map_err(|e|e.to_string())?;
    if flags==OpenFlags::SQLITE_OPEN_READ_ONLY{
        conn.execute_batch("PRAGMA query_only=ON;").map_err(|e|e.to_string())?;
    }
    validate_business_schema(&conn)?;
    Ok(BusinessConnection{connection:conn,_access:access,bound_path:allowed})
}

/// Existing DB read-only auto-binding happens once at the app entrypoint,
/// before any workers start. Explicit configured DB/index or HTTP gateway wins.
/// Debug builds cannot silently bind the production database.
/// No schema creation, copies, migrations or edits are performed here.
pub fn bind_existing_tauri_database() -> Result<Option<PathBuf>,String>{
    if std::env::var("BANDO_EGUI_DEVELOPER_TEST").ok().as_deref()==Some("1"){
        if !test_launch(){return Err("테스트 실행은 Windows 디버그 빌드에서만 허용됩니다.".into());}
        let roaming=std::env::var_os("APPDATA").ok_or("APPDATA 누락")?;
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
    let path=checked_existing_db_path(&path)?;
    validate_existing_operating_db(&path)?;
    let standard_binding=standard.as_ref().is_some_and(|standard|same_existing_path(standard,&path));
    if standard_binding{
        // These flags authorize operations, not filesystem writes. A
        // temporary writer lock must not prevent an otherwise readable
        // operating DB from being selected. Each writer checks its own
        // connection, transaction, and revision at operation time.
        apply_production_write_defaults(
            |name| std::env::var_os(name).is_some(),
            |name| std::env::set_var(name,"1"),
        );
    }
    std::env::set_var("BANDO_EGUI_BUSINESS_DB",&path);
    Ok(Some(path))
}

fn same_existing_path(a:&std::path::Path,b:&std::path::Path)->bool{
    match (a.canonicalize(),b.canonicalize()){
        (Ok(a),Ok(b))=>a==b,
        _=>false,
    }
}

fn validate_existing_operating_db(path:&std::path::Path)->Result<(),String>{
    reject_retired_workspace(path)?;
    if !path.is_file(){
        return Err("기존 운영 DB가 없습니다. 백업 및 기존 데이터 위치를 확인해 주세요. 새 업무 DB를 생성하지 않았습니다.".into());
    }
    let path=checked_existing_db_path(path)?;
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

const PRODUCTION_WRITE_FLAGS:[(&str,&str);5]=[
    ("BANDO_EGUI_ENABLE_CLIENT_WRITE","거래처 관리"),
    ("BANDO_EGUI_ENABLE_PRODUCT_WRITE","상품 관리"),
    ("BANDO_EGUI_ENABLE_SHIPPING_WRITE","운임 관리"),
    ("BANDO_EGUI_ENABLE_SETTINGS_WRITE","설정 관리"),
    ("BANDO_EGUI_ENABLE_EXCEL_WRITE","Excel 관리"),
];

fn clear_local_binding(mut remove:impl FnMut(&str)){
    remove("BANDO_EGUI_BUSINESS_DB");
    remove("BANDO_EGUI_CLIENT_INDEX");
    for (name,_) in PRODUCTION_WRITE_FLAGS{remove(name);}
}

fn apply_production_write_defaults(
    mut has_value:impl FnMut(&str)->bool,
    mut enable:impl FnMut(&str),
){
    for (name,_) in PRODUCTION_WRITE_FLAGS{
        if !has_value(name){enable(name);}
    }
}

/// Session-only explanation, not a persisted factory reply or a write grant.
pub(crate) fn production_write_warning()->Option<String>{
    if !cfg!(windows)||cfg!(debug_assertions)||
        std::env::var("BANDO_HUB_GATEWAY").ok().is_some_and(|mode|mode.trim().eq_ignore_ascii_case("http")){
        return None;
    }
    if let Err(reason)=authorized_business_write_path(){
        return Some(format!("업무 기능 수정 제한: {reason}"));
    }
    let blocked=PRODUCTION_WRITE_FLAGS.iter().filter_map(|(name,label)|
        (std::env::var(name).ok().as_deref()!=Some("1")).then_some(*label))
        .collect::<Vec<_>>();
    if blocked.is_empty(){None}else{
        Some(format!("실행 권한 설정으로 다음 업무가 제한되어 있습니다: {}",blocked.join(", ")))
    }
}

#[cfg(test)]
mod production_launch_defaults_tests{
    use super::{apply_production_write_defaults,clear_local_binding,same_existing_path,validate_existing_operating_db,PRODUCTION_WRITE_FLAGS};
    use rusqlite::{Connection,ErrorCode};
    #[test]
    fn remote_mode_detaches_only_local_paths_and_write_flags(){
        let mut removed=Vec::new();
        clear_local_binding(|name|removed.push(name.to_owned()));
        let mut expected=vec!["BANDO_EGUI_BUSINESS_DB".to_owned(),"BANDO_EGUI_CLIENT_INDEX".to_owned()];
        expected.extend(PRODUCTION_WRITE_FLAGS.iter().map(|(name,_)|name.to_string()));
        assert_eq!(removed,expected);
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
        assert!(same_existing_path(&path,&root.join(".").join("standard.sqlite")));
        assert!(!same_existing_path(&path,&other));
        assert!(!same_existing_path(&path,&missing));
        validate_existing_operating_db(&path).unwrap();
        assert!(validate_existing_operating_db(&other).is_err());
        assert!(validate_existing_operating_db(&missing).is_err());
        assert!(!missing.exists());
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
    #[test]
    fn direct_release_launch_enables_all_five_missing_capabilities(){
        let mut enabled=Vec::new();
        apply_production_write_defaults(|_|false,|name|enabled.push(name.to_owned()));
        assert_eq!(enabled,[
            "BANDO_EGUI_ENABLE_CLIENT_WRITE",
            "BANDO_EGUI_ENABLE_PRODUCT_WRITE",
            "BANDO_EGUI_ENABLE_SHIPPING_WRITE",
            "BANDO_EGUI_ENABLE_SETTINGS_WRITE",
            "BANDO_EGUI_ENABLE_EXCEL_WRITE",
        ]);
    }
    #[test]
    fn explicit_flags_are_not_overwritten(){
        let mut enabled=Vec::new();
        apply_production_write_defaults(
            |name|matches!(name,"BANDO_EGUI_ENABLE_PRODUCT_WRITE"|"BANDO_EGUI_ENABLE_EXCEL_WRITE"),
            |name|enabled.push(name.to_owned()),
        );
        assert_eq!(enabled,[
            "BANDO_EGUI_ENABLE_CLIENT_WRITE",
            "BANDO_EGUI_ENABLE_SHIPPING_WRITE",
            "BANDO_EGUI_ENABLE_SETTINGS_WRITE",
        ]);
        enabled.clear();
        apply_production_write_defaults(|_|true,|name|enabled.push(name.to_owned()));
        assert!(enabled.is_empty());
    }
}

/// Client writes require a pre-existing explicitly bound business database.
/// Debug application builds are read-only; compiled test harnesses retain
/// explicitly supplied isolated fixtures. No retired developer workspace.
pub fn authorized_business_write_path() -> Result<PathBuf,String> {
    if !test_launch() && cfg!(debug_assertions) && !cfg!(test){
        return Err("디버그 빌드에서는 운영 DB에 저장할 수 없습니다. Release 실행파일을 사용하세요.".into());
    }
    authorized_business_read_path()
}

// Display-only availability. Several controls ask this in a single egui
// frame. Reuse only the boolean probe briefly, never a path or write grant.
// Every actual business connection still runs the uncached authorization.
const UI_WRITE_PROBE_TTL:std::time::Duration=std::time::Duration::from_millis(250);
type UiWriteKey=[Option<std::ffi::OsString>;5];
struct UiWriteProbe{
    key:UiWriteKey,
    at:std::time::Instant,
    available:bool,
}
impl UiWriteProbe{
    fn cached(&self,key:&UiWriteKey,now:std::time::Instant)->Option<bool>{
        (self.key==*key&&now.saturating_duration_since(self.at)<UI_WRITE_PROBE_TTL)
            .then_some(self.available)
    }
}
thread_local!{
    static UI_WRITE_PROBE:std::cell::RefCell<Option<UiWriteProbe>>=const{std::cell::RefCell::new(None)};
}
pub(crate) fn ui_business_write_available()->bool{
    // Test fixtures and relative bindings retain immediate validation.
    // Relative paths could change meaning with the working directory.
    let key:UiWriteKey=["BANDO_EGUI_BUSINESS_DB","BANDO_HUB_GATEWAY",
        "BANDO_EGUI_CLIENT_INDEX","BANDO_EGUI_DEVELOPER_TEST","APPDATA"].map(std::env::var_os);
    if cfg!(test)||key[0].as_ref().is_some_and(|p|!std::path::Path::new(p).is_absolute()){
        return authorized_business_write_path().is_ok();
    }
    let now=std::time::Instant::now();
    UI_WRITE_PROBE.with(|slot|{
        let mut slot=slot.borrow_mut();
        if let Some(value)=slot.as_ref().and_then(|probe|probe.cached(&key,now)){return value}
        let available=authorized_business_write_path().is_ok();
        *slot=Some(UiWriteProbe{key,at:std::time::Instant::now(),available});
        available
    })
}

#[cfg(test)]
mod ui_write_probe_tests{
    use super::*;
    #[test]
    fn display_probe_expires_and_never_reuses_a_different_binding(){
        let now=std::time::Instant::now();
        let key:UiWriteKey=[Some("fixture-a".into()),None,None,None,None];
        let probe=UiWriteProbe{key:key.clone(),at:now,available:true};
        assert_eq!(probe.cached(&key,now),Some(true));
        assert_eq!(probe.cached(&key,now+UI_WRITE_PROBE_TTL),None);
        let mut changed=key.clone();changed[0]=Some("fixture-b".into());
        assert_eq!(probe.cached(&changed,now),None);
        let mut remote=key.clone();remote[1]=Some("http".into());
        assert_eq!(probe.cached(&remote,now),None);
    }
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
    if !test_launch() && std::env::var("BANDO_EGUI_ENABLE_PRODUCT_WRITE").ok().as_deref()!=Some("1"){
        // Shared business writers may also normalize legacy colors. Do not
        // start an ostensibly unrestricted session on an unnormalized
        // catalog when the required maintenance is explicitly prohibited.
        return Err("상품 색상/옵션 데이터 정리가 필요하지만 상품 수정 권한이 제한되어 있습니다.".into());
    }
    let mut conn=open_business_connection(&path,OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    conn.execute_batch("PRAGMA foreign_keys=ON").map_err(|e|e.to_string())?;
    let base=conn.backup_base(true)?.ok_or("상품 색상 정리 백업 경로를 확인할 수 없습니다.")?;
    bando_data_access::product_colors::migrate_v2(&mut conn,&base)
}

/// Standard operating and isolated TEST backups retain their historical
/// directory. Explicit nonstandard DB files get a separate backup workspace.
/// Never adopt unidentified legacy backups from a shared external parent.
fn backup_workspace_base(path:&std::path::Path,legacy:bool,create:bool)->Result<Option<PathBuf>,String>{
    let parent=path.parent().ok_or("운영 DB 보관 폴더가 없습니다.")?;
    if legacy{return Ok(Some(parent.to_path_buf()));}
    let mut name=path.file_name().ok_or("업무 DB 파일 이름 오류")?.to_os_string();
    name.push(".backup-workspace");
    let base=parent.join(name);
    match std::fs::symlink_metadata(&base){
        Ok(_)=>{},
        Err(e) if e.kind()==std::io::ErrorKind::NotFound && create=>{
            match std::fs::create_dir(&base){
                Ok(())=>{},
                Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},
                Err(_)=>return Err("외부 DB 백업 폴더 생성 실패".into()),
            }
        }
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),
        Err(_)=>return Err("외부 DB 백업 폴더 확인 실패".into()),
    }
    plain_entry(&base,true)?;
    if base.canonicalize().map_err(|_|"외부 DB 백업 폴더 확인 실패")?!=base{
        return Err("외부 DB 백업 폴더 경로가 변경되었습니다.".into());
    }
    Ok(Some(base))
}

// Private path policy: production callers reach it only through the
// authorized BusinessConnection, not an independent path argument.
fn business_backup_base(path:&std::path::Path,create:bool)->Result<Option<PathBuf>,String>{
    let standard=std::env::var_os("APPDATA").filter(|p|!p.is_empty())
        .map(|root|tauri_database_path(std::path::Path::new(&root))).transpose()?;
    // An authorized TEST connection has already been constrained to the exact
    // reserved test path. Do not let a later launch flag reclassify an open DB.
    let legacy=retired_workspace_path(path)||standard.as_ref().is_some_and(|p|same_existing_path(p,path));
    backup_workspace_base(path,legacy,create)
}

/// Existing operating DB automatic backup: once per normal application
/// launch, after binding and startup maintenance, outside the GUI thread.
/// The shared backup service owns the daily/monthly/retention policy.
pub(crate) type StartupBackupResult=std::sync::mpsc::Receiver<Result<(),()>>;

pub(crate) fn start_automatic_backup(ctx:&eframe::egui::Context)->Option<StartupBackupResult>{
    if cfg!(test)||(cfg!(debug_assertions)&&!test_launch())||
        std::env::var_os("BANDO_EGUI_BUSINESS_DB").is_none_or(|p|p.is_empty()){
        return None;
    }
    let (tx,rx)=std::sync::mpsc::channel();
    let worker_ctx=ctx.clone();
    if std::thread::Builder::new().name("bando-startup-backup".into()).spawn(move||{
        let result=(||{
            let path=authorized_business_write_path()?;
            let conn=open_business_connection(&path,OpenFlags::SQLITE_OPEN_READ_WRITE)?;
            let base=conn.backup_base(true)?.ok_or("백업 폴더를 확인할 수 없습니다.")?;
            bando_data_access::backup_service::automatic_backup_if_needed(
                &conn,&base,chrono::Local::now().date_naive())?;
            Ok::<(),String>(())
        })();
        // Independent private DB backup is attempted even if the operating
        // backup failed. Reuse the existing worker and one generic outcome.
        let preview=crate::preview_store::PreviewStore::automatic_backup(chrono::Local::now().date_naive());
        // The GUI receives only the outcome, never sensitive diagnostics.
        let _=tx.send(result.and(preview).map_err(|_|()));
        worker_ctx.request_repaint();
    }).is_err(){
        // Dropping the failed spawn's closure disconnects the receiver.
        ctx.request_repaint();
    }
    Some(rx)
}

// Consume only after the current frame's page and overlay initialization.
// An early completion or a worker failure cannot be erased by begin_page.
pub(crate) fn take_startup_backup_result(receiver:&mut Option<StartupBackupResult>)->Option<Result<(),()>>{
    let result=match receiver.as_ref()?.try_recv(){
        Ok(result)=>result,
        Err(std::sync::mpsc::TryRecvError::Empty)=>return None,
        Err(std::sync::mpsc::TryRecvError::Disconnected)=>Err(()),
    };
    *receiver=None;
    Some(result)
}

#[cfg(test)]
mod startup_backup_result_tests{
    use super::*;
    #[test]
    fn early_result_and_worker_disconnect_are_consumed_once(){
        let (tx,rx)=std::sync::mpsc::channel();
        let mut pending=Some(rx);
        assert_eq!(take_startup_backup_result(&mut pending),None);
        assert!(pending.is_some());
        tx.send(Err(())).unwrap();
        drop(tx);
        assert_eq!(take_startup_backup_result(&mut pending),Some(Err(())));
        assert_eq!(take_startup_backup_result(&mut pending),None);

        let (tx,rx)=std::sync::mpsc::channel();
        tx.send(Ok(())).unwrap();
        drop(tx);
        let mut pending=Some(rx);
        assert_eq!(take_startup_backup_result(&mut pending),Some(Ok(())));
        assert!(pending.is_none());

        let (tx,rx)=std::sync::mpsc::channel();
        drop(tx);
        let mut pending=Some(rx);
        assert_eq!(take_startup_backup_result(&mut pending),Some(Err(())));
        assert!(pending.is_none());
    }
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

fn open_read_projection()->Result<BusinessConnection,String>{
    let conn=open_bound_business_connection(OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    conn.execute_batch("PRAGMA busy_timeout=2000; BEGIN DEFERRED TRANSACTION;")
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
    // Preserve the current explicit-external-DB policy while testing the
    // read-only schema and path boundaries of the actual startup validator.
    struct SchemaFixture(PathBuf);
    impl SchemaFixture{
        fn new()->Self{
            let root=std::env::temp_dir().join(format!("bando-schema-test-{}",uuid::Uuid::new_v4()));
            std::fs::create_dir(&root).unwrap();
            Self(root.canonicalize().unwrap())
        }
        fn valid_db(&self)->PathBuf{
            let db=tauri_database_path(&self.0).unwrap();
            std::fs::create_dir_all(db.parent().unwrap()).unwrap();
            let conn=Connection::open(&db).unwrap();
            conn.execute_batch("CREATE TABLE core_schema(key TEXT PRIMARY KEY,version INTEGER);
                INSERT INTO core_schema VALUES('business-core',2);").unwrap();
            db
        }
    }
    impl Drop for SchemaFixture{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    #[test]
    fn standard_and_explicit_existing_valid_db_are_accepted_without_mutation(){
        let t=SchemaFixture::new();
        let db=t.valid_db();
        let external=t.0.join("external.sqlite");
        std::fs::copy(&db,&external).unwrap();
        for path in [&db,&external]{
            let before=std::fs::read(path).unwrap();
            assert!(validate_existing_operating_db(path).is_ok());
            assert_eq!(std::fs::read(path).unwrap(),before);
        }
        assert!(!same_existing_path(&db,&external));
    }
    #[test]
    fn missing_or_invalid_schema_does_not_create_or_change_database(){
        let t=SchemaFixture::new();
        let db=t.0.join("invalid.sqlite");
        assert!(validate_existing_operating_db(&db).is_err());
        assert!(!db.exists());
        std::fs::write(&db,b"synthetic non-database").unwrap();
        assert!(validate_existing_operating_db(&db).is_err());
        assert_eq!(std::fs::read(&db).unwrap(),b"synthetic non-database");
        let other=t.0.join("no-schema.sqlite");
        let conn=Connection::open(&other).unwrap();
        conn.execute_batch("CREATE TABLE unrelated(id INTEGER);").unwrap();
        drop(conn);
        let before=std::fs::read(&other).unwrap();
        assert!(validate_existing_operating_db(&other).is_err());
        assert_eq!(std::fs::read(&other).unwrap(),before);
    }
    #[test]
    fn wrong_schema_version_rejected_read_only(){
        let t=SchemaFixture::new();
        let db=t.valid_db();
        let conn=Connection::open(&db).unwrap();
        conn.execute("UPDATE core_schema SET version=1",[]).unwrap();
        drop(conn);
        let before=std::fs::read(&db).unwrap();
        assert!(validate_existing_operating_db(&db).is_err());
        assert_eq!(std::fs::read(&db).unwrap(),before);
    }
    #[cfg(unix)]
    #[test]
    fn symlink_database_and_directory_are_rejected(){
        use std::os::unix::fs::symlink;
        let t=SchemaFixture::new();
        let db=t.valid_db();
        let other=t.0.join("other.sqlite");
        std::fs::rename(&db,&other).unwrap();
        symlink(&other,&db).unwrap();
        assert!(checked_existing_db_path(&db).is_err());
        std::fs::remove_file(&db).unwrap();
        std::fs::rename(&other,&db).unwrap();
        let dir=db.parent().unwrap();
        let moved=t.0.join("other-dir");
        std::fs::rename(dir,&moved).unwrap();
        symlink(&moved,dir).unwrap();
        assert!(checked_existing_db_path(&db).is_err());
    }
    #[test]
    fn existing_explicit_db_path_rejects_invalid_sidecars_without_creating_files(){
        let root=std::env::temp_dir().join(format!("bando-db-path-{}",uuid::Uuid::new_v4()));
        std::fs::create_dir(&root).unwrap();
        let path=root.join("explicit.sqlite");
        let missing=root.join("missing.sqlite");
        assert!(checked_existing_db_path(&missing).is_err());
        assert!(!missing.exists());
        std::fs::write(&path,b"synthetic").unwrap();
        assert_eq!(checked_existing_db_path(&path).unwrap(),path.canonicalize().unwrap());
        let side=root.join("explicit.sqlite-wal");
        std::fs::create_dir(&side).unwrap();
        assert!(checked_existing_db_path(&path).is_err());
        std::fs::remove_dir(&side).unwrap();
        #[cfg(unix)]{
            std::os::unix::fs::symlink(&path,&side).unwrap();
            assert!(checked_existing_db_path(&path).is_err());
            std::fs::remove_file(&side).unwrap();
        }
        assert_eq!(std::fs::read(&path).unwrap(),b"synthetic");
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn external_database_backups_are_isolated_without_adopting_legacy_files(){
        use bando_data_access::backup_service as backups;
        let root=std::env::temp_dir().join(format!("bando-backup-workspace-{}",uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let root=root.canonicalize().unwrap();
        let a=root.join("external-a.sqlite");
        let b=root.join("external-b.sqlite");
        test_workspace_init::initialize_new(&a).unwrap();
        test_workspace_init::initialize_new(&b).unwrap();
        // Exercise the production connection-owned workspace method. A local
        // admission gate isolates this fixture from parallel runtime tests.
        static FIXTURE_ACCESS:std::sync::RwLock<()>=std::sync::RwLock::new(());
        let fixture_connection=|path:&PathBuf|BusinessConnection{
            connection:Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_WRITE).unwrap(),
            _access:acquire_business_access(&FIXTURE_ACCESS,false).unwrap(),
            bound_path:path.clone(),
        };
        let a_conn=fixture_connection(&a);
        let mut b_conn=fixture_connection(&b);
        let legacy=backup_workspace_base(&a,true,true).unwrap().unwrap();
        assert_eq!(legacy,root);
        let legacy_file=backups::manual_backup(&a_conn,&legacy).unwrap();
        assert!(a_conn.backup_base(false).unwrap().is_none());
        assert!(b_conn.backup_base(false).unwrap().is_none());
        let a_base=a_conn.backup_base(true).unwrap().unwrap();
        let b_base=b_conn.backup_base(true).unwrap().unwrap();
        assert_ne!(a_base,b_base);
        assert!(backups::list_backups(&a_base).unwrap().is_empty());
        assert!(backups::list_backups(&b_base).unwrap().is_empty());
        let day=chrono::NaiveDate::from_ymd_opt(2026,12,1).unwrap();
        let a_file=backups::automatic_backup_if_needed(&a_conn,&a_base,day).unwrap().unwrap();
        let b_file=backups::automatic_backup_if_needed(&b_conn,&b_base,day).unwrap().unwrap();
        assert_ne!(a_file,b_file);
        assert_eq!(backups::list_backups(&a_base).unwrap(),vec![a_file.clone()]);
        assert_eq!(backups::list_backups(&b_base).unwrap(),vec![b_file.clone()]);
        assert_eq!(backups::list_backups(&legacy).unwrap(),vec![legacy_file.clone()]);
        let before=bando_data_access::read_v2_snapshot(&b_conn).unwrap();
        assert!(backups::restore_backup(&mut b_conn,&b_base,&a_file).is_err());
        assert!(backups::restore_backup(&mut b_conn,&b_base,&legacy_file).is_err());
        assert_eq!(bando_data_access::read_v2_snapshot(&b_conn).unwrap(),before);
        assert_eq!(backups::list_backups(&b_base).unwrap(),vec![b_file]);
        let blocked=root.join("blocked.sqlite");
        let blocked_base=root.join("blocked.sqlite.backup-workspace");
        std::fs::write(&blocked_base,b"preserve").unwrap();
        assert!(backup_workspace_base(&blocked,false,true).is_err());
        assert_eq!(std::fs::read(&blocked_base).unwrap(),b"preserve");
        drop(a_conn);drop(b_conn);
        std::fs::remove_dir_all(root).unwrap();
    }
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

#[cfg(test)]
mod restore_access_tests {
    use super::*;
    #[test]
    fn restore_admission_excludes_active_connections_without_serializing_normal_access(){
        let gate=std::sync::RwLock::new(());
        let first=acquire_business_access(&gate,false).unwrap();
        let second=acquire_business_access(&gate,false).unwrap();
        assert!(acquire_business_access(&gate,true).is_err());
        drop(first);drop(second);
        let restore=acquire_business_access(&gate,true).unwrap();
        assert!(acquire_business_access(&gate,false).is_err());
        assert!(acquire_business_access(&gate,true).is_err());
        drop(restore);
        assert!(acquire_business_access(&gate,false).is_ok());
    }
}
