//! Local official Korean road-address TXT data. The database is replaceable
//! public reference data, never the business DB or part of its backups.
use chrono::NaiveDate;
use rusqlite::{params,Connection,OpenFlags,OptionalExtension,Transaction};
use serde_json::{json,Value};
use std::{collections::{BTreeMap,BTreeSet},fs::{self,File},io::{BufRead,BufReader},path::{Path,PathBuf},time::Duration};

const SCHEMA:&str="
CREATE TABLE IF NOT EXISTS metadata(key TEXT PRIMARY KEY,value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS addresses(
 id TEXT NOT NULL,road_code TEXT NOT NULL,level INTEGER NOT NULL,main INTEGER NOT NULL,sub INTEGER NOT NULL,
 road TEXT NOT NULL,jibun TEXT NOT NULL,postcode TEXT NOT NULL,legal_code TEXT NOT NULL,
 province TEXT NOT NULL,district TEXT NOT NULL,town TEXT NOT NULL,village TEXT NOT NULL,
 building TEXT NOT NULL,active INTEGER NOT NULL,
 PRIMARY KEY(id,road_code,level,main,sub));
CREATE TABLE IF NOT EXISTS related_lots(
 id TEXT NOT NULL,legal_code TEXT NOT NULL,mountain INTEGER NOT NULL,main INTEGER NOT NULL,sub INTEGER NOT NULL,
 road_code TEXT NOT NULL,level INTEGER NOT NULL,road_main INTEGER NOT NULL,road_sub INTEGER NOT NULL,
 jibun TEXT NOT NULL,active INTEGER NOT NULL,
 PRIMARY KEY(id,legal_code,mountain,main,sub));
CREATE INDEX IF NOT EXISTS addresses_road ON addresses(road,active);
CREATE INDEX IF NOT EXISTS addresses_jibun ON addresses(jibun,active);
CREATE INDEX IF NOT EXISTS related_jibun ON related_lots(jibun,active);";
fn db_error(_:rusqlite::Error)->String{"주소 DB 처리에 실패했습니다. 기존 정상 데이터는 유지됩니다.".into()}
fn io_error(_:std::io::Error)->String{"공식 주소 자료를 읽거나 저장하지 못했습니다.".into()}
fn path()->Result<PathBuf,String>{
    if cfg!(test)||crate::business_state::test_launch(){return Err("격리 검증 환경에서는 운영 주소 DB를 사용하지 않습니다.".into());}
    let root=std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .ok_or("주소 DB 저장 경로를 확인할 수 없습니다.")?;
    let dir=crate::private_storage::private_directory(&root.join("BANDO-HUB-address-data"))?;
    let path=dir.join("address.sqlite3");
    if path.exists(){crate::private_storage::protect_file(&path)?;}
    Ok(path)
}
fn open_read()->Result<Connection,String>{
    let path=path()?;
    if !path.is_file(){return Err("주소 데이터를 먼저 설치하세요.".into());}
    let conn=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(db_error)?;
    conn.busy_timeout(Duration::from_secs(5)).map_err(db_error)?;
    Ok(conn)
}
fn open_write()->Result<Connection,String>{
    let path=path()?;
    let conn=Connection::open(&path).map_err(db_error)?;
    crate::private_storage::protect_file(&path)?;
    conn.busy_timeout(Duration::from_secs(5)).map_err(db_error)?;
    Ok(conn)
}
fn meta(conn:&Connection,key:&str)->Result<Option<String>,String>{
    conn.query_row("SELECT value FROM metadata WHERE key=?1",[key],|r|r.get(0))
        .optional().map_err(db_error)
}
fn set_meta(tx:&Transaction<'_>,key:&str,value:&str)->Result<(),String>{
    tx.execute("INSERT INTO metadata VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value]).map_err(db_error)?;
    Ok(())
}
fn date(value:&str)->Result<NaiveDate,String>{
    if value.len()!=8||!value.bytes().all(|b|b.is_ascii_digit()){return Err("자료 기준일은 YYYYMMDD 형식이어야 합니다.".into());}
    NaiveDate::parse_from_str(value,"%Y%m%d").map_err(|_|"자료 기준일이 올바르지 않습니다.".into())
}
fn normalize(s:&str)->String{s.split_whitespace().collect::<Vec<_>>().join(" ")}
fn digits(s:&str)->bool{!s.is_empty()&&s.bytes().all(|b|b.is_ascii_digit())}
fn postal(s:&str)->bool{s.len()==5&&digits(s)}
fn number(s:&str)->Result<u32,String>{
    if !digits(s){return Err("공식 주소 번호 형식 오류".into());}
    s.parse::<u32>().map_err(|_|"공식 주소 번호 범위 오류".into())
}
fn numbered(main:u32,sub:u32)->String{if sub==0{main.to_string()}else{format!("{main}-{sub}")}}
fn road_text(f:&[&str],level:u32,main:u32,sub:u32)->Result<String,String>{
    let town=if f[4].ends_with('읍')||f[4].ends_with('면'){f[4]}else{""};
    let floor=match level{0=>"",1=>"지하",2=>"공중",_=>return Err("공식 주소 지상·지하 구분 오류".into())};
    Ok(normalize(&format!("{} {} {} {} {}{}",f[2],f[3],town,f[10],floor,numbered(main,sub))))
}
fn lot_text(f:&[&str],mountain:u32,main:u32,sub:u32)->Result<String,String>{
    let prefix=match mountain{0=>"",1=>"산",_=>return Err("공식 주소 산여부 오류".into())};
    Ok(normalize(&format!("{} {} {} {} {}{}",f[2],f[3],f[4],f[5],prefix,numbered(main,sub))))
}
fn decode(bytes:&[u8],utf8:bool)->Result<String,String>{
    if utf8{return std::str::from_utf8(bytes).map(str::to_owned).map_err(|_|"공식 주소 UTF-8 인코딩 오류".into());}
    #[cfg(windows)]
    {
        use windows_sys::Win32::Globalization::{MultiByteToWideChar,MB_ERR_INVALID_CHARS};
        let len=i32::try_from(bytes.len()).map_err(|_|"공식 주소 행 길이 오류")?;
        unsafe{
            let count=MultiByteToWideChar(949,MB_ERR_INVALID_CHARS,bytes.as_ptr(),len,std::ptr::null_mut(),0);
            if count<=0{return Err("공식 주소 CP949 인코딩 오류".into());}
            let mut wide=vec![0u16;count as usize];
            if MultiByteToWideChar(949,MB_ERR_INVALID_CHARS,bytes.as_ptr(),len,wide.as_mut_ptr(),count)!=count{
                return Err("공식 주소 CP949 변환 실패".into());
            }
            String::from_utf16(&wide).map_err(|_|"공식 주소 문자 변환 실패".into())
        }
    }
    #[cfg(not(windows))]
    Err("이 환경에서는 CP949 원본 변환을 지원하지 않습니다.".into())
}
fn rows(file:&Path,width:usize,mut consume:impl FnMut(&[&str])->Result<(),String>)->Result<u64,String>{
    let mut reader=BufReader::new(File::open(file).map_err(io_error)?);
    let mut bytes=Vec::new();let mut count=0;
    // The official raw TXT uses CP949; UTF-8 is accepted with a BOM.
    // Never switch character encodings between rows in the same file.
    let mut utf8=cfg!(not(windows));let mut first=true;
    loop{
        bytes.clear();
        if reader.read_until(b'\n',&mut bytes).map_err(io_error)?==0{break;}
        if bytes.len()>16384{return Err("공식 주소 자료 행 길이 초과".into());}
        while matches!(bytes.last(),Some(b'\r'|b'\n')){bytes.pop();}
        if bytes.is_empty(){continue;}
        if first{first=false;if bytes.starts_with(&[0xef,0xbb,0xbf]){utf8=true;}}
        let line=decode(&bytes,utf8)?;
        let mut fields:Vec<_>=line.trim_start_matches('\u{feff}').split('|').collect();
        if fields.len()==width+1&&fields.last()==Some(&""){fields.pop();}
        if fields.len()!=width{return Err("공식 주소 TXT 필드 수가 일치하지 않습니다.".into());}
        consume(&fields)?;count+=1;
    }
    Ok(count)
}
fn active(code:&str,full:bool)->Result<i32,String>{
    match code{"" if full=>Ok(1),"31"|"34"=>Ok(1),"63" if !full=>Ok(0),_=>Err("공식 주소 이동사유코드를 확인하세요.".into())}
}
fn addresses(tx:&Transaction<'_>,file:&Path,full:bool)->Result<u64,String>{
    let mut stmt=tx.prepare_cached("INSERT INTO addresses VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)
      ON CONFLICT(id,road_code,level,main,sub) DO UPDATE SET road=excluded.road,jibun=excluded.jibun,
      postcode=excluded.postcode,legal_code=excluded.legal_code,province=excluded.province,district=excluded.district,
      town=excluded.town,village=excluded.village,building=excluded.building,active=excluded.active").map_err(db_error)?;
    let mut retire=tx.prepare_cached("UPDATE addresses SET active=0 WHERE id=?1 AND road_code=?2 AND level=?3 AND main=?4 AND sub=?5").map_err(db_error)?;
    rows(file,24,|f|{
        if !digits(f[0])||f[0].len()>26||f[9].len()!=12||!digits(f[9]){return Err("도로명주소 식별키 오류".into());}
        let level=number(f[11])?;let main=number(f[12])?;let sub=number(f[13])?;
        let state=active(f[20],full)?;
        if state==0{
            retire.execute(params![f[0],f[9],level,main,sub]).map_err(db_error)?;
            return Ok(());
        }
        if f[1].len()!=10||!digits(f[1])||f[2].is_empty()||f[10].is_empty()||(!f[16].is_empty()&&!postal(f[16])){
            return Err("도로명주소 필수 속성 형식 오류".into());
        }
        let road=road_text(f,level,main,sub)?;
        let jibun=lot_text(f,number(f[6])?,number(f[7])?,number(f[8])?)?;
        let building=if f[22].is_empty(){f[21]}else{f[22]};
        stmt.execute(params![f[0],f[9],level,main,sub,road,jibun,f[16],f[1],f[2],f[3],f[4],f[5],building,state]).map_err(db_error)?;
        Ok(())
    })
}
fn related(tx:&Transaction<'_>,file:&Path,full:bool)->Result<u64,String>{
    let mut stmt=tx.prepare_cached("INSERT INTO related_lots VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
      ON CONFLICT(id,legal_code,mountain,main,sub) DO UPDATE SET road_code=excluded.road_code,
      level=excluded.level,road_main=excluded.road_main,road_sub=excluded.road_sub,jibun=excluded.jibun,active=excluded.active").map_err(db_error)?;
    let mut retire=tx.prepare_cached("UPDATE related_lots SET active=0 WHERE id=?1 AND legal_code=?2 AND mountain=?3 AND main=?4 AND sub=?5").map_err(db_error)?;
    rows(file,14,|f|{
        if !digits(f[0])||f[0].len()>26||f[1].len()!=10||!digits(f[1]){return Err("관련지번 식별키 오류".into());}
        let mountain=number(f[6])?;let main=number(f[7])?;let sub=number(f[8])?;
        let state=active(f[13],full)?;
        if state==0{
            retire.execute(params![f[0],f[1],mountain,main,sub]).map_err(db_error)?;
            return Ok(());
        }
        if f[9].len()!=12||!digits(f[9]){return Err("관련지번 도로명코드 오류".into());}
        let jibun=lot_text(f,mountain,main,sub)?;
        stmt.execute(params![f[0],f[1],mountain,main,sub,f[9],number(f[10])?,number(f[11])?,number(f[12])?,jibun,state]).map_err(db_error)?;
        Ok(())
    })
}
type Pair=(Option<PathBuf>,Option<PathBuf>);
fn files(folder:&Path,full:bool)->Result<BTreeMap<String,Pair>,String>{
    let mut pairs:BTreeMap<String,Pair>=BTreeMap::new();
    for entry in fs::read_dir(folder).map_err(io_error)?{
        let entry=entry.map_err(io_error)?;
        if !entry.file_type().map_err(io_error)?.is_file(){continue;}
        let name=entry.file_name().to_string_lossy().to_ascii_lowercase();
        let Some(stem)=name.strip_suffix(".txt")else{continue};
        let (key,lot)=if full{
            if let Some(region)=stem.strip_prefix("jibun_rnaddrkor_"){(region.to_owned(),true)}
            else if let Some(region)=stem.strip_prefix("rnaddrkor_"){(region.to_owned(),false)}
            else{continue}
        }else{
            let Some(rest)=stem.strip_prefix("alterd.jusukr.")else{continue};
            if let Some(day)=rest.strip_suffix(".th_sgco_rnadr_mst"){(day.to_owned(),false)}
            else if let Some(day)=rest.strip_suffix(".th_sgco_rnadr_lnbr"){(day.to_owned(),true)}
            else{continue}
        };
        if key.is_empty()||key=="mod"{return Err("전체분과 변동분을 구분하여 선택하세요.".into());}
        let pair=pairs.entry(key).or_default();
        let slot=if lot{&mut pair.1}else{&mut pair.0};
        if slot.replace(entry.path()).is_some(){return Err("동일한 공식 자료가 중복되었습니다.".into());}
    }
    if pairs.is_empty()||pairs.values().any(|(a,b)|a.is_none()||b.is_none()){
        return Err("도로명주소 및 관련지번 TXT 전체 쌍이 필요합니다.".into());
    }
    Ok(pairs)
}
pub(crate) fn pick_source_folder()->Option<PathBuf>{
    #[cfg(windows)]
    {rfd::FileDialog::new().pick_folder()}
    #[cfg(not(windows))]
    {None}
}
pub(crate) fn install_full(folder:&Path,day:&str)->Result<(),String>{
    let _=date(day)?;
    let pairs=files(folder,true)?;
    // Whole-country files are expected, not an individual province. Do not
    // claim completeness from a filename alone; require the full regional set.
    if pairs.len()<16{return Err("전국 전체분의 시도별 주소·관련지번 파일을 모두 준비하세요.".into());}
    let mut conn=open_write()?;
    let tx=conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(db_error)?;
    tx.execute_batch(SCHEMA).map_err(db_error)?;
    tx.execute_batch("DELETE FROM related_lots; DELETE FROM addresses;").map_err(db_error)?;
    let mut count=0;
    let mut provinces=BTreeSet::new();
    for (a,b) in pairs.values(){
        let n=addresses(&tx,a.as_ref().unwrap(),true)?;
        if n==0{return Err("비어 있는 전국 주소 전체분이 있습니다.".into());}
        count+=n;
        related(&tx,b.as_ref().unwrap(),true)?;
    }
    {
        let mut stmt=tx.prepare("SELECT DISTINCT province FROM addresses").map_err(db_error)?;
        let names=stmt.query_map([],|r|r.get::<_,String>(0)).map_err(db_error)?;
        for name in names{provinces.insert(name.map_err(db_error)?);}
    }
    if provinces.len()<16||count<1_000_000{return Err("전국 주소 전체분의 범위가 부족합니다.".into());}
    set_meta(&tx,"regions",&provinces.len().to_string())?;
    set_meta(&tx,"date",day)?;
    set_meta(&tx,"source","juso-rnaddrkor-v1")?;
    tx.commit().map_err(db_error)
}
pub(crate) fn apply_daily(folder:&Path)->Result<(),String>{
    let pairs=files(folder,false)?;
    let mut conn=open_write()?;
    let tx=conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(db_error)?;
    if meta(&tx,"source")?.as_deref()!=Some("juso-rnaddrkor-v1"){return Err("주소 전체분을 먼저 설치하세요.".into());}
    let mut last=date(&meta(&tx,"date")?.ok_or("주소 전체분 기준일이 없습니다.")?)?;
    for (day,(a,b)) in pairs{
        let next=date(&day)?;
        if Some(next)!=last.succ_opt(){
            return Err("일변동분 날짜가 연속되지 않습니다. 누락분을 준비하세요. 과거 정정 자료는 최신 전체분으로 재설치해야 합니다.".into());
        }
        addresses(&tx,a.as_ref().unwrap(),false)?;
        related(&tx,b.as_ref().unwrap(),false)?;
        set_meta(&tx,"date",&day)?;
        last=next;
    }
    tx.commit().map_err(db_error)
}
pub(crate) fn status()->Result<String,String>{
    if !path()?.is_file(){return Ok("주소 데이터 미설치".into());}
    let conn=open_read()?;
    let day=meta(&conn,"date")?.ok_or("정상 설치된 주소 데이터가 없습니다.")?;
    let count:i64=conn.query_row("SELECT COUNT(*) FROM addresses WHERE active=1",[],|r|r.get(0)).map_err(db_error)?;
    let regions=meta(&conn,"regions")?.unwrap_or_else(||"미확인".into());
    Ok(format!("자료 기준일: {day} / {regions}개 시도 / 사용 가능 주소: {count}건"))
}
fn field<'a>(v:&'a Value,key:&str)->&'a str{v[key].as_str().unwrap_or("")}
pub(crate) fn lookup_exact_address(keyword:&str,address:&str,existing_postcode:&str)->Result<Value,String>{
    let query=normalize(keyword);
    if query.is_empty()||query.chars().count()>160||keyword.chars().any(char::is_control){return Err("검색할 기본 주소를 확인하세요.".into());}
    let full=normalize(address);
    if full!=query&&!full.strip_prefix(query.as_str()).is_some_and(|tail|tail.starts_with(' ')){
        return Err("입력한 기본 주소가 현재 주소와 일치하지 않습니다.".into());
    }
    let conn=open_read()?;
    let mut stmt=conn.prepare("WITH matches AS (
        SELECT id,road_code,level,main,sub FROM addresses WHERE road=?1 AND active=1
        UNION SELECT id,road_code,level,main,sub FROM addresses WHERE jibun=?1 AND active=1
        UNION SELECT id,road_code,level,road_main,road_sub FROM related_lots WHERE jibun=?1 AND active=1
      ) SELECT a.id,a.road,a.jibun,a.postcode,a.legal_code,a.road_code,a.building,a.province,a.district,a.town,a.village
      FROM matches m JOIN addresses a USING(id,road_code,level,main,sub) WHERE a.active=1 LIMIT 2").map_err(db_error)?;
    let rows=stmt.query_map([&query],|r|Ok(json!({
        "roadAddressManagementNo":r.get::<_,String>(0)?,"roadAddress":r.get::<_,String>(1)?,
        "jibunAddress":r.get::<_,String>(2)?,"postcode":r.get::<_,String>(3)?,
        "administrativeCode":r.get::<_,String>(4)?,"roadCode":r.get::<_,String>(5)?,
        "buildingName":r.get::<_,String>(6)?,"province":r.get::<_,String>(7)?,
        "district":r.get::<_,String>(8)?,"town":r.get::<_,String>(9)?,"village":r.get::<_,String>(10)?
    }))).map_err(db_error)?.collect::<rusqlite::Result<Vec<_>>>().map_err(db_error)?;
    if rows.len()!=1{return Err("공식 주소가 정확히 한 건 일치하지 않습니다.".into());}
    let mut info=rows.into_iter().next().unwrap();
    let code=field(&info,"postcode").to_owned();
    if !postal(&code){return Err("공식 우편번호가 확인되지 않았습니다.".into());}
    if !existing_postcode.trim().is_empty()&&existing_postcode.trim()!=code{return Err("기존 우편번호와 공식 우편번호가 다릅니다.".into());}
    info["detailAddress"]=json!(full[query.len()..].trim());
    info["verifiedAddress"]=json!(address);
    info["verifiedAt"]=json!(chrono::Utc::now().to_rfc3339());
    info["dataDate"]=json!(meta(&conn,"date")?.ok_or("주소 DB 기준일 누락")?);
    Ok(json!({"postcode":code,"officialAddress":info}))
}
