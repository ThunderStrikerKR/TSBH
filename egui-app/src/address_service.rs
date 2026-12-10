//! Official Korean road-address search. Network access stays outside pure
//! recognition and SQLite reducers. Only explicit basic-address queries go
//! to the fixed HTTPS endpoint; no order, contact or credential is logged.
use reqwest::blocking::Client;
use serde_json::{json,Value};
use std::{collections::HashMap,io::Read,sync::{Mutex,OnceLock},time::{Duration,Instant}};

const ENDPOINT:&str="https://business.juso.go.kr/addrlink/addrLinkApi.do";
const PUBLIC_QUERY:&str="서울특별시 중구 세종대로 110";
const MAX_RESPONSE:u64=1024*1024;
const CACHE_LIMIT:usize=128;
const CACHE_AGE:Duration=Duration::from_secs(600);

#[derive(Clone)]
struct SearchResult{total:usize,rows:Vec<Value>}
type Cache=HashMap<String,(Instant,SearchResult)>;
static CACHE:OnceLock<Mutex<Cache>>=OnceLock::new();
static HTTP:OnceLock<Result<Client,String>>=OnceLock::new();
fn cache()->&'static Mutex<Cache>{CACHE.get_or_init(||Mutex::new(HashMap::new()))}
fn clear_cache(){if let Ok(mut entries)=cache().lock(){entries.clear();}}
fn allowed()->Result<(),String>{
    if cfg!(test)||crate::business_state::test_launch(){
        return Err("격리 검증 환경에서는 운영 주소 API를 사용하지 않습니다.".into());
    }
    Ok(())
}
fn valid_key(key:&str)->bool{
    !key.is_empty()&&key.len()<=1024&&key.bytes().all(|b|b.is_ascii_graphic())
}

#[cfg(windows)]
mod credentials{
    use std::ptr;
    use windows_sys::Win32::{
        Foundation::{GetLastError,ERROR_NOT_FOUND},
        Security::Credentials::{CredReadW,CredWriteW,CredDeleteW,CredFree,
            CREDENTIALW,CRED_TYPE_GENERIC,CRED_PERSIST_LOCAL_MACHINE},
    };
    fn target()->Vec<u16>{"BANDO-HUB/official-address-search".encode_utf16().chain(Some(0)).collect()}
    pub(super) fn read()->Result<String,String>{
        let target=target();
        let mut raw:*mut CREDENTIALW=ptr::null_mut();
        unsafe{
            if CredReadW(target.as_ptr(),CRED_TYPE_GENERIC,0,&mut raw)==0||raw.is_null(){
                return Err("공식 주소 API 인증키를 먼저 등록하세요.".into());
            }
            let credential=&*raw;
            let len=credential.CredentialBlobSize as usize;
            let result=if len>0&&len<=1024&&!credential.CredentialBlob.is_null(){
                std::str::from_utf8(std::slice::from_raw_parts(credential.CredentialBlob,len))
                    .ok().filter(|key|super::valid_key(key)).map(str::to_owned)
                    .ok_or_else(||"저장된 주소 API 인증키 형식 오류".to_owned())
            }else{Err("저장된 주소 API 인증키 형식 오류".into())};
            CredFree(raw.cast());
            result
        }
    }
    pub(super) fn write(key:&str)->Result<(),String>{
        let mut target=target();
        let mut user:Vec<u16>="Juso".encode_utf16().chain(Some(0)).collect();
        unsafe{
            let mut credential:CREDENTIALW=std::mem::zeroed();
            credential.Type=CRED_TYPE_GENERIC;
            credential.TargetName=target.as_mut_ptr();
            credential.UserName=user.as_mut_ptr();
            credential.CredentialBlobSize=key.len() as u32;
            credential.CredentialBlob=key.as_ptr() as *mut u8;
            credential.Persist=CRED_PERSIST_LOCAL_MACHINE;
            if CredWriteW(&credential,0)==0{
                return Err("Windows 자격 증명에 주소 API 인증키를 저장하지 못했습니다.".into());
            }
        }
        Ok(())
    }
    pub(super) fn remove()->Result<(),String>{
        let target=target();
        unsafe{
            if CredDeleteW(target.as_ptr(),CRED_TYPE_GENERIC,0)==0&&GetLastError()!=ERROR_NOT_FOUND{
                return Err("주소 API 인증키 삭제 실패".into());
            }
        }
        Ok(())
    }
}
#[cfg(not(windows))]
mod credentials{
    pub(super) fn read()->Result<String,String>{Err("주소 API 인증키 저장은 Windows 운영 환경에서 지원합니다.".into())}
    pub(super) fn write(_key:&str)->Result<(),String>{Err("주소 API 인증키 저장은 Windows 운영 환경에서 지원합니다.".into())}
    pub(super) fn remove()->Result<(),String>{Err("주소 API 인증키 저장은 Windows 운영 환경에서 지원합니다.".into())}
}

fn field<'a>(row:&'a Value,key:&str)->&'a str{
    row.get(key).and_then(Value::as_str).unwrap_or("").trim()
}
fn normalize(value:&str)->String{value.split_whitespace().collect::<Vec<_>>().join(" ")}
fn postal(value:&str)->bool{value.len()==5&&value.bytes().all(|b|b.is_ascii_digit())}
fn search_with_key(keyword:&str,key:&str)->Result<SearchResult,String>{
    let http=HTTP.get_or_init(||Client::builder().https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(3)).build()
        .map_err(|_|"공식 주소 HTTPS 연결 초기화 실패".to_owned())).as_ref().map_err(Clone::clone)?;
    // POST form keeps the credential out of the URL. Do not expose reqwest
    // errors or external bodies: either can contain credentials or input.
    let response=http.post(ENDPOINT).form(&[
        ("confmKey",key),("keyword",keyword),("currentPage","1"),
        ("countPerPage","100"),("resultType","json"),("hstryYn","N"),("addInfoYn","Y")
    ]).send().map_err(|_|"공식 주소 API 연결 실패 또는 응답 시간 초과".to_owned())?;
    if !response.status().is_success(){return Err("공식 주소 API HTTP 응답 실패".into());}
    let mut bytes=Vec::new();
    response.take(MAX_RESPONSE+1).read_to_end(&mut bytes)
        .map_err(|_|"공식 주소 API 응답 읽기 실패".to_owned())?;
    if bytes.len() as u64>MAX_RESPONSE{return Err("공식 주소 API 응답 크기 초과".into());}
    let root:Value=serde_json::from_slice(&bytes).map_err(|_|"공식 주소 API 응답 형식 오류".to_owned())?;
    let result=&root["results"];
    let common=&result["common"];
    if field(common,"errorCode")!="0"{return Err("공식 주소 API 요청 거절: 검색용 인증키 및 이용 권한을 확인하세요.".into());}
    let total=field(common,"totalCount").parse::<usize>().ok()
        .or_else(||common["totalCount"].as_u64().and_then(|n|usize::try_from(n).ok()))
        .ok_or("공식 주소 API 검색 건수 형식 오류")?;
    if total==0{return Ok(SearchResult{total,rows:Vec::new()});}
    let list=result["juso"].as_array().ok_or("공식 주소 검색 결과 누락")?;
    let rows=list.iter().filter_map(|row|{
        let road=field(row,"roadAddrPart1");
        let postcode=field(row,"zipNo");
        let building=field(row,"bdMgtSn");
        if road.is_empty()||building.is_empty()||!postal(postcode)||field(row,"hstryYn")=="1"{return None;}
        Some(json!({
            "roadAddress":road,"jibunAddress":field(row,"jibunAddr"),
            "postcode":postcode,"buildingManagementNo":building,
            "administrativeCode":field(row,"admCd"),"roadCode":field(row,"rnMgtSn"),
            "buildingName":field(row,"bdNm"),
            "province":field(row,"siNm"),"district":field(row,"sggNm"),
            "town":field(row,"emdNm"),"village":field(row,"liNm")
        }))
    }).collect();
    Ok(SearchResult{total,rows})
}

fn lookup(keyword:&str)->Result<SearchResult,String>{
    allowed()?;
    if keyword.chars().count()>160||keyword.chars().any(char::is_control){
        return Err("기본 주소만 입력하세요.".into());
    }
    let keyword=normalize(keyword);
    if keyword.is_empty(){return Err("검색할 기본 주소를 입력하세요.".into());}
    let key=credentials::read()?;
    if let Ok(entries)=cache().lock(){
        if let Some((at,result))=entries.get(&keyword){
            if at.elapsed()<CACHE_AGE{return Ok(result.clone());}
        }
    }
    let result=search_with_key(&keyword,&key)?;
    if let Ok(mut entries)=cache().lock(){
        entries.retain(|_,(at,_)|at.elapsed()<CACHE_AGE);
        if entries.len()>=CACHE_LIMIT{entries.clear();}
        entries.insert(keyword,(Instant::now(),result.clone()));
    }
    Ok(result)
}

pub(crate) fn register_key(key:&str)->Result<(),String>{
    allowed()?;
    let key=key.trim();
    if !valid_key(key){return Err("공식 주소 검색용 인증키 형식을 확인하세요.".into());}
    search_with_key(PUBLIC_QUERY,key)?;
    credentials::write(key)?;
    clear_cache();
    Ok(())
}
pub(crate) fn check_connection()->Result<(),String>{
    allowed()?;
    search_with_key(PUBLIC_QUERY,&credentials::read()?)?;
    Ok(())
}
pub(crate) fn remove_key()->Result<(),String>{
    allowed()?;
    credentials::remove()?;
    clear_cache();
    Ok(())
}

/// Foundation consumer: compare an explicitly entered basic address against
/// complete current official results. Preserve the entire existing address,
/// including every detail, and never infer ownership from an API match.
/// The returned fields use the existing postcode and optional JSON evidence.
pub(crate) fn lookup_exact_address(keyword:&str,address:&str,existing_postcode:&str)->Result<Value,String>{
    let result=lookup(keyword)?;
    let query=normalize(keyword);
    if result.total!=result.rows.len(){
        return Err("공식 주소 검색 결과가 불완전합니다. 기본 주소를 더 정확히 입력하세요.".into());
    }
    let matches:Vec<_>=result.rows.iter().filter(|row|{
        ["roadAddress","jibunAddress"].iter().any(|key|normalize(field(row,key))==query)
    }).collect();
    if matches.len()!=1{return Err("공식 주소가 정확히 한 건 일치하지 않습니다. 기본 주소를 확인하세요.".into());}
    let mut info=(*matches[0]).clone();
    let full=normalize(address);
    // Only accept exact complete address tokens, never substring matches
    // such as a building number 12 matched against 123.
    let base=["roadAddress","jibunAddress"].iter().map(|key|normalize(field(&info,key)))
        .filter(|value|!value.is_empty()&&(full==*value||
            full.strip_prefix(value.as_str()).is_some_and(|suffix|suffix.starts_with(' '))))
        .max_by_key(String::len).ok_or("입력한 기본 주소가 현재 주소와 일치하지 않습니다.")?;
    let code=field(&info,"postcode").to_owned();
    if !existing_postcode.trim().is_empty()&&existing_postcode.trim()!=code{
        return Err("기존 우편번호와 공식 우편번호가 다릅니다. 주소와 우편번호를 확인하세요.".into());
    }
    info["detailAddress"]=json!(full[base.len()..].trim());
    info["verifiedAddress"]=json!(address);
    info["verifiedAt"]=json!(chrono::Utc::now().to_rfc3339());
    Ok(json!({"postcode":code,"officialAddress":info}))
}
