//! SC-03: shared sender-profile data owner. The legacy settings fields are
//! compatibility projections after an explicit import, never a second registry.
//! No automatic migration, seller attribution or frozen-order mutation.
use serde_json::{json,Value};

fn field(row:&Value,key:&str)->String {
    row[key].as_str().unwrap_or("").to_owned()
}

pub fn sender_identity(row:&Value)->[String;5]{
    ["name","postcode","address","phone","mobile"].map(|key|{
        let value=if key=="address"{sender_address(row)}else{field(row,key)};
        if matches!(key,"phone"|"mobile"|"postcode"){
            value.chars().filter(|c|!c.is_whitespace()&&*c!='-').collect()
        }else{value.split_whitespace().collect::<Vec<_>>().join(" ")}
    })
}

pub fn sender_address(row:&Value)->String{
    format!("{} {}",field(row,"address"),field(row,"detailAddress")).trim().to_owned()
}

pub fn legacy_sender_row(settings:&Value)->Value{
    json!({"name":field(settings,"senderName"),"address":field(settings,"senderAddress"),
        "postcode":field(settings,"senderPostcode"),"phone":field(settings,"senderPhone"),
        "mobile":field(settings,"senderMobile"),"officialAddress":settings["senderOfficialAddress"],
        "active":true})
}

pub fn legacy_sender(settings:&Value)->Option<&Value>{
    settings["senderProfiles"].as_array()?.iter().find(|row|row["legacyDefault"]==true)
}
pub fn project_legacy_sender(settings:&mut Value)->Result<bool,String>{
    let mut rows=settings["senderProfiles"].as_array().into_iter().flatten().filter(|row|row["legacyDefault"]==true);
    let Some(sender)=rows.next() else{return Ok(false);};
    if rows.next().is_some(){return Err("기존 기본 송하인 연결은 하나만 유지할 수 있습니다.".into());}
    if sender["active"]==false{return Err("기존 기본 송하인은 사용 중지할 수 없습니다.".into());}
    let sender=sender.clone();
    let address=format!("{} {}",sender["address"].as_str().unwrap_or("").trim(),sender["detailAddress"].as_str().unwrap_or("").trim()).trim().to_owned();
    let mut changed=false;
    for (key,field) in [("senderName","name"),("senderPostcode","postcode"),("senderPhone","phone"),("senderMobile","mobile")]{
        let next=serde_json::json!(sender[field].as_str().unwrap_or(""));
        if settings[key]!=next{settings[key]=next;changed=true;}
    }
    if settings["senderAddress"]!=address{settings["senderAddress"]=serde_json::json!(address);changed=true;}
    let official=&sender["officialAddress"];
    let next=if official.is_object()&&official["postcode"]==settings["senderPostcode"]{
        if official["verifiedAddress"]==settings["senderAddress"]{official.clone()}
        else if official["verifiedAddress"]==sender["address"]&&official["matchedAddress"]==sender["address"]
            &&official["detailAddress"].as_str()==Some("")&&sender["address"].as_str().is_some_and(|v|!v.trim().is_empty()){
            // Only the base is official; the suffix remains employee input.
            let mut combined=official.clone();
            combined["verifiedAddress"]=settings["senderAddress"].clone();
            combined["detailAddress"]=serde_json::json!(sender["detailAddress"].as_str().unwrap_or("").trim());
            combined
        }else{Value::Null}
    }else{Value::Null};
    if settings["senderOfficialAddress"]!=next{settings["senderOfficialAddress"]=next;changed=true;}
    Ok(changed)
}

/// Resolve the existing profile as a whole identity. Retain the established
/// address formatting and inactive-profile behavior in operational callers.
pub fn registered_sender(state:&Value,id:&str)->Value{
    let Some(sender)=super::find_by_id(super::field(super::field(state,"settings"),"senderProfiles"),id)
        .filter(|s|!id.is_empty()&&super::field(s,"active").as_bool()!=Some(false))
        else{return json!({});};
    let mut value=sender.clone();
    let detail=super::str_field(sender,"detailAddress").trim();
    if !detail.is_empty(){
        value["address"]=json!(format!("{} {}",super::str_field(sender,"address").trim(),detail).trim());
    }
    value
}


/// Prepare the existing explicit import/link action without mutating the
/// caller. Reuse an active exact match; never create an identical second
/// profile, revive an inactive record or infer which business owns it.
pub fn prepare_legacy_sender_import(settings:&Value, selected_id:Option<&str>, new_id:&str)->Result<Value,String>{
    if !settings.is_object(){return Err("설정 데이터 오류".into());}
    if legacy_sender(settings).is_some(){return Err("기존 기본 송하인이 이미 연결되어 있습니다.".into());}
    let legacy=legacy_sender_row(settings);
    if field(&legacy,"name").trim().is_empty() ||
        !["address","postcode","phone","mobile"].iter().any(|key|!field(&legacy,key).trim().is_empty()){
        return Err("가져올 기존 송하인 정보가 없습니다.".into());
    }
    let mut rows=match settings.get("senderProfiles"){
        None=>Vec::new(),
        Some(value)=>value.as_array().ok_or("송하인 목록 형식 오류")?.clone(),
    };
    let identity=sender_identity(&legacy);
    if let Some(id)=selected_id{
        if id.trim().is_empty(){return Err("등록 송하인을 선택하세요.".into());}
        let mut matches=rows.iter_mut().filter(|r|r["id"].as_str()==Some(id));
        let row=matches.next().ok_or("등록 송하인을 선택하세요.")?;
        if matches.next().is_some()||row["active"]==false||sender_identity(row)!=identity{
            return Err("기존 정보와 일치하는 사용 중인 송하인을 선택하세요.".into());
        }
        row["legacyDefault"]=json!(true);
    }else{
        if rows.iter().any(|r|sender_identity(r)==identity){
            return Err("동일한 송하인이 이미 등록되어 있습니다. 사용 상태를 확인하고 기존 송하인을 연결하세요.".into());
        }
        if new_id.is_empty()||new_id.trim()!=new_id||rows.iter().any(|r|r["id"].as_str()==Some(new_id)){
            return Err("송하인 ID를 확인하세요.".into());
        }
        let mut row=legacy;
        row["id"]=json!(new_id);
        row["legacyDefault"]=json!(true);
        rows.push(row);
    }
    let mut next=settings.clone();
    next["senderProfiles"]=json!(rows);
    project_legacy_sender(&mut next)?;
    Ok(next)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn old()->Value{json!({"senderName":"가상 사업자","senderAddress":"가상로 1 101호",
        "senderPostcode":"12345","senderPhone":"02-1234-5678","senderMobile":"",
        "senderProfiles":[],"businessProfiles":[{"id":"b1"},{"id":"b2","senderId":"different"}]})}
    #[test]
    fn import_reuses_original_fields_and_is_explicit(){
        let original=old();
        let next=prepare_legacy_sender_import(&original,None,"s1").unwrap();
        assert_eq!(original["senderProfiles"],json!([]));
        assert_eq!(next["businessProfiles"],original["businessProfiles"]);
        assert_eq!(next["senderProfiles"][0]["name"],original["senderName"]);
        assert_eq!(next["senderAddress"],original["senderAddress"]);
        assert!(prepare_legacy_sender_import(&next,None,"s2").is_err());
        let mut edited=next.clone();
        edited["senderProfiles"][0]["phone"]=json!("02-1111-2222");
        assert!(project_legacy_sender(&mut edited).unwrap());
        assert_eq!(edited["senderPhone"],"02-1111-2222");
        assert!(!project_legacy_sender(&mut edited).unwrap());
    }
    #[test]
    fn import_reuses_exact_profile_without_duplicate_or_reactivation(){
        let mut settings=old();
        settings["senderProfiles"]=json!([{"id":"s1","name":"가상 사업자","address":"가상로 1",
            "detailAddress":"101호","postcode":"12345","phone":"02 1234 5678","active":true}]);
        assert!(prepare_legacy_sender_import(&settings,None,"s2").is_err());
        let next=prepare_legacy_sender_import(&settings,Some("s1"),"").unwrap();
        assert_eq!(next["senderProfiles"].as_array().unwrap().len(),1);
        assert_eq!(next["senderAddress"],"가상로 1 101호");
        assert_eq!(next["businessProfiles"],settings["businessProfiles"]);
        settings["senderProfiles"][0]["active"]=json!(false);
        assert!(prepare_legacy_sender_import(&settings,None,"s2").is_err());
        assert!(prepare_legacy_sender_import(&settings,Some("s1"),"").is_err());
    }
    #[test]
    fn profile_resolution_never_borrows_unrelated_sender(){
        let mut settings=old();
        settings["senderProfiles"]=json!([{"id":"s1","name":"가상 사업자","address":"가상로 1",
            "detailAddress":"101호","phone":"02-1111-2222"},{"id":"s2","active":false}]);
        let state=json!({"settings":settings});
        assert_eq!(registered_sender(&state,"s1")["address"],"가상로 1 101호");
        for id in ["","s2","missing"]{assert_eq!(registered_sender(&state,id),json!({}));}
    }
}
