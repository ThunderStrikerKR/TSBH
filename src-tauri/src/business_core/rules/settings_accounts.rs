//! One native settings-account rule for both the React Tauri command and
//! the isolated egui settings editor. UI and persistence do not duplicate it.
use serde_json::{json,Value};
use std::collections::{HashMap,HashSet};
type Finding=(Vec<String>,Value,String);

pub fn sales_channel_platform_key(row:&Value)->String{
    let value=row["platform"].as_str().unwrap_or("").trim().to_lowercase();
    match value.as_str(){
        "b2b 접수"|"b2b"=>"b2b".into(),
        "카페24"|"cafe24"=>"cafe24".into(),
        "오프라인"|"offline"=>"offline".into(),
        "카카오톡"|"kakao"=>"kakao".into(),
        "네이버"|"네이버 스마트스토어"|"naver"|"smartstore"=>"smartstore".into(),
        "쿠팡"|"coupang"=>"coupang".into(),
        _=>value,
    }
}


pub fn validate(state: &Value) -> Result<(), String> {
    diagnostics(state).into_iter().next().map_or(Ok(()),|(_,_,message)|Err(message))
}

/// Optional client directory links use the existing independent registries.
pub fn validate_client_directory(settings:&Value,client:&Value)->Result<(),String>{
    let exists=|key:&str,id:&str|settings[key].as_array().is_some_and(|rows|
        rows.iter().any(|row|row["id"].as_str()==Some(id)));
    if let Some(value)=client.get("defaultBusinessId").filter(|v|!v.is_null()){
        let id=value.as_str().ok_or("거래처 기본 사업자 형식 오류")?;
        if !id.is_empty()&&!exists("businessProfiles",id){
            return Err("거래처의 기본 사업자가 등록되어 있지 않습니다.".into());
        }
    }
    if let Some(value)=client.get("businessAccountIds").filter(|v|!v.is_null()){
        let map=value.as_object().ok_or("사업자별 추천 계좌 형식 오류")?;
        for (business,account) in map{
            let id=account.as_str().filter(|id|!id.is_empty()).ok_or("사업자별 추천 계좌 ID 오류")?;
            if business.is_empty()||!exists("businessProfiles",business){
                return Err("거래처의 추천 계좌에 연결된 사업자가 등록되어 있지 않습니다.".into());
            }
            if !exists("accounts",id){
                return Err("거래처의 사업자별 추천 계좌가 등록되어 있지 않습니다.".into());
            }
        }
    }
    Ok(())
}

/// Complete findings. Unidentifiable and duplicate IDs cannot be exempted.
pub(crate) fn diagnostics(state:&Value)->Vec<Finding>{
    let mut out=Vec::new();
    let Some(accounts)=state["settings"]["accounts"].as_array()else{
        out.push((vec![],Value::Null,"입금 계좌 목록 형식 오류".into()));
        return out;
    };
    let mut counts=HashMap::new();
    for account in accounts{
        if let Some(id)=account["id"].as_str(){*counts.entry(id).or_insert(0usize)+=1;}
    }
    let mut ids=HashSet::new();
    for account in accounts{
        let Some(id)=account["id"].as_str()else{
            out.push((vec![],Value::Null,"계좌 ID 오류".into()));continue;
        };
        if id.is_empty()||!ids.insert(id){
            out.push((vec![],Value::Null,"입금 계좌 ID가 중복되거나 비어 있습니다.".into()));
        }
        for field in ["bank","number","holder"]{
            if account[field].as_str().unwrap_or("").trim().is_empty(){
                let key=if !id.is_empty()&&counts.get(id)==Some(&1){
                    vec!["account-field".into(),id.into(),field.into()]
                }else{vec![]};
                let evidence=match &account[field]{
                    Value::Null=>json!({"present":account.get(field).is_some()}),
                    Value::String(s)=>json!(s),
                    _=>{out.push((vec![],Value::Null,"은행명, 계좌번호, 예금주를 모두 입력한 뒤 저장하세요.".into()));continue;}
                };
                out.push((key,evidence,"은행명, 계좌번호, 예금주를 모두 입력한 뒤 저장하세요.".into()));
            }
        }
    }
    let mut check_id=|key:Vec<String>,value:&Value,message:&str|{
        if let Some(id)=value.as_str().filter(|x|!x.is_empty()){
            if !ids.contains(id){out.push((key,json!(id),message.into()));}
        }
    };
    check_id(vec!["default-account".into()],&state["settings"]["defaultAccountId"],"추천 계좌가 등록된 입금 계좌 목록에 없습니다.");
    for brand in ["BANDOSTAND","BANDOMALL"]{
        check_id(vec!["brand-account".into(),brand.into()],&state["settings"]["brandAccounts"][brand],"추천 계좌가 등록된 입금 계좌 목록에 없습니다.");
    }
    let Some(clients)=state["clients"].as_array()else{
        out.push((vec![],Value::Null,"거래처 데이터 형식 오류".into()));return out;
    };
    let mut client_counts=HashMap::new();
    for client in clients{
        if let Some(id)=client["id"].as_str(){*client_counts.entry(id).or_insert(0usize)+=1;}
    }
    for client in clients{
        if !client["deletedAt"].is_null(){continue;}
        let key=client["id"].as_str().filter(|id|!id.is_empty()&&client_counts.get(id)==Some(&1))
            .map(|id|vec!["client-account".into(),id.into()]).unwrap_or_default();
        check_id(key,&client["preferredAccountId"],"거래처에서 사용하는 입금 계좌는 삭제할 수 없습니다. 거래처의 주 사용 계좌부터 변경하세요.");
        if let Some(map)=client["businessAccountIds"].as_object(){
            for (business,account) in map{
                let key=client["id"].as_str().filter(|id|!id.is_empty()&&client_counts.get(id)==Some(&1))
                    .map(|id|vec!["client-business-account".into(),id.into(),business.clone()]).unwrap_or_default();
                check_id(key,account,"거래처에서 사용하는 사업자별 추천 계좌는 삭제할 수 없습니다.");
            }
        }
    }
    out
}


pub const LEGACY_ACCOUNT_KEYS:[&str;2]=["BANDOSTAND","BANDOMALL"];
/// A reviewed binding is stable across business renames; no implicit name matching
/// is used by the runtime resolver. An empty account on a bound business is explicit.
pub fn legacy_account_business<'a>(settings:&'a Value,key:&str)->Option<&'a Value>{
    if !LEGACY_ACCOUNT_KEYS.contains(&key){return None;}
    let mut rows=settings["businessProfiles"].as_array()?.iter()
        .filter(|row|row["legacyAccountKey"].as_str()==Some(key));
    let row=rows.next()?;
    if rows.next().is_some(){return None;}
    Some(row)
}
pub fn legacy_account_id<'a>(settings:&'a Value,key:&str,mall_default:bool)->&'a str{
    if let Some(row)=legacy_account_business(settings,key){
        return row["accountId"].as_str().unwrap_or("");
    }
    let branded=settings["brandAccounts"][key].as_str().unwrap_or("");
    if branded.is_empty()&&(key=="BANDOSTAND"||mall_default){
        settings["defaultAccountId"].as_str().unwrap_or("")
    }else{branded}
}
/// Compatibility values are projections, not separately editable settings.
pub fn project_legacy_accounts(settings:&mut Value)->Result<bool,String>{
    let mut bindings=HashSet::new();
    for row in settings["businessProfiles"].as_array().into_iter().flatten(){
        if let Some(value)=row.get("legacyAccountKey"){
            let key=value.as_str().filter(|key|LEGACY_ACCOUNT_KEYS.contains(key))
                .ok_or("기존 추천 계좌 연결 형식 오류")?;
            if !bindings.insert(key.to_owned()){return Err("기존 추천 계좌에 연결된 사업자가 중복됩니다.".into());}
        }
    }
    if bindings.is_empty(){return Ok(false);}
    let before=(settings["brandAccounts"].clone(),settings["defaultAccountId"].clone());
    for key in LEGACY_ACCOUNT_KEYS{
        if let Some(row)=legacy_account_business(settings,key){
            let id=row["accountId"].as_str().unwrap_or("").to_owned();
            if !settings["brandAccounts"].is_object(){settings["brandAccounts"]=json!({});}
            settings["brandAccounts"][key]=json!(id);
        }
    }
    if bindings.len()==2{settings["defaultAccountId"]=json!("");}
    Ok(before!=(settings["brandAccounts"].clone(),settings["defaultAccountId"].clone()))
}
pub fn unresolved_legacy_account_count(settings:&Value,id:&str)->usize{
    let unresolved=LEGACY_ACCOUNT_KEYS.into_iter().filter(|key|legacy_account_business(settings,key).is_none()).collect::<Vec<_>>();
    let branded=unresolved.iter().filter(|key|settings["brandAccounts"][**key].as_str()==Some(id)).count();
    let default=usize::from(!unresolved.is_empty()&&settings["defaultAccountId"].as_str()==Some(id));
    branded+default
}
pub fn has_unresolved_legacy_accounts(settings:&Value)->bool{
    LEGACY_ACCOUNT_KEYS.into_iter().any(|key|legacy_account_business(settings,key).is_none()&&
        (!settings["brandAccounts"][key].as_str().unwrap_or("").is_empty()||
         !settings["defaultAccountId"].as_str().unwrap_or("").is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn an_active_client_prevents_deletion_of_its_account() {
        let value=json!({"settings":{"accounts":[],"brandAccounts":{}},
            "clients":[{"preferredAccountId":"client-bank","deletedAt":null}]});
        assert!(validate(&value).unwrap_err().contains("거래처에서 사용"));
    }
    #[test]
    fn archived_clients_do_not_reserve_an_account() {
        let value=json!({"settings":{"accounts":[],"brandAccounts":{}},
            "clients":[{"preferredAccountId":"client-bank","deletedAt":"2026-01-01"}]});
        assert!(validate(&value).is_ok());
    }
}
