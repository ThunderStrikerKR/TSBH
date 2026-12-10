//! Native settings CAS service used by both Tauri and egui.
//! No UI-provided snapshot is accepted: every write reads the authoritative
//! business state and the shared v2 SQLite writer checks revision in its
//! transaction. Per-field CAS preserves unrelated settings edits.

use rusqlite::Connection;
use serde_json::{Map,Value};

/// Keep optional official evidence bound to the exact persisted address/postcode.
/// A manual change must not leave a previous address's postal code or evidence.
pub fn reconcile_sender_address_metadata(settings:&mut Value,changes:&Map<String,Value>,prior_address:&Value)->Result<(),String>{
    if !["senderAddress","senderPostcode","senderOfficialAddress"].iter().any(|key|changes.contains_key(*key)){
        return Ok(());
    }
    if changes.contains_key("senderAddress")&&settings["senderAddress"]!=*prior_address&&!changes.contains_key("senderPostcode"){
        settings["senderPostcode"]=Value::String(String::new());
    }
    let info=settings.get("senderOfficialAddress").filter(|v|!v.is_null());
    if let Some(info)=info{
        let code=settings["senderPostcode"].as_str().unwrap_or("");
        let address=settings["senderAddress"].as_str().unwrap_or("");
        let valid=info.is_object()&&!address.is_empty()&&code.len()==5&&code.bytes().all(|b|b.is_ascii_digit())&&
            info["verifiedAddress"].as_str()==Some(address)&&info["postcode"].as_str()==Some(code)&&
            ["roadAddress","verifiedAt"].iter().all(|key|
                info[*key].as_str().is_some_and(|v|!v.trim().is_empty()))&&
            ["roadAddressManagementNo","buildingManagementNo"].iter().any(|key|
                info[*key].as_str().is_some_and(|v|!v.trim().is_empty()));
        if !valid{
            if changes.get("senderOfficialAddress").is_some_and(|v|!v.is_null()){
                return Err("공식 주소 정보와 현재 주소 또는 우편번호가 일치하지 않습니다.".into());
            }
            settings.as_object_mut().ok_or("설정 데이터 오류")?.remove("senderOfficialAddress");
        }
    }
    Ok(())
}


pub fn sender_reference_counts(settings:&Value,id:&str)->[usize;3]{
    ["businessProfiles","salesChannels","dispatchLocations"].map(|key|
        settings[key].as_array().into_iter().flatten().filter(|row|row["senderId"].as_str()==Some(id)).count())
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
    let next=if official.is_object()&&official["verifiedAddress"]==settings["senderAddress"]&&official["postcode"]==settings["senderPostcode"]{official.clone()}else{Value::Null};
    if settings["senderOfficialAddress"]!=next{settings["senderOfficialAddress"]=next;changed=true;}
    Ok(changed)
}
/// The before-image is authoritative. An explicit order selection is not a
/// settings reference and must not be deleted or silently disabled by a master edit.
pub fn validate_sender_transition(before:&Value,after:&Value,orders:&Value)->Result<(),String>{
    if let Some(old)=legacy_sender(before){
        if legacy_sender(after).is_none_or(|row|row["id"]!=old["id"]){
            return Err("기존 기본 송하인 연결은 유지해야 합니다.".into());
        }
    }
    let Some(old_rows)=before["senderProfiles"].as_array()else{return Ok(());};
    let next=after["senderProfiles"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    for old in old_rows{
        let Some(id)=old["id"].as_str().filter(|id|!id.is_empty())else{continue;};
        let replacement=next.iter().find(|row|row["id"].as_str()==Some(id));
        let removed=replacement.is_none();
        let disabled=old["active"]!=false&&replacement.is_some_and(|row|row["active"]==false);
        if !removed&&!disabled{continue;}
        if sender_reference_counts(after,id).iter().any(|n|*n>0){
            return Err("사업자·판매 경로·출고지에서 사용하는 송하인은 삭제하거나 사용 중지할 수 없습니다.".into());
        }
        let explicit=|row:&Value|row["senderId"].as_str()==Some(id);
        if orders.as_array().into_iter().flatten().any(|order|explicit(order)||
            order["recipients"].as_array().into_iter().flatten().any(explicit)){
            return Err("기존 주문에 직접 지정된 송하인은 삭제하거나 사용 중지할 수 없습니다.".into());
        }
    }
    Ok(())
}

/// Independent business, sender and sales-channel registries. Existing settings
/// without these keys are valid; no legacy company identity is inferred.
pub fn validate_business_directory(settings:&Value)->Result<(),String>{
    for (key,label) in [("businessProfiles","사업자"),("senderProfiles","송하인"),("salesChannels","판매 경로"),("dispatchLocations","출고지")]{
        let Some(value)=settings.get(key) else{continue;};
        let rows=value.as_array().ok_or_else(||format!("{label} 목록 형식 오류"))?;
        let mut ids=std::collections::HashSet::new();
        for row in rows{
            let id=row["id"].as_str().filter(|v|!v.trim().is_empty())
                .ok_or_else(||format!("{label} ID 누락"))?;
            if !ids.insert(id){return Err(format!("{label} ID 중복"));}
            if row["name"].as_str().is_none_or(|v|v.trim().is_empty()){
                return Err(format!("{label} 이름을 입력하세요."));
            }
            if row.get("active").is_some_and(|v|!v.is_boolean()){
                return Err(format!("{label} 사용 상태 오류"));
            }
        }
    }
    let check=|row:&Value,key:&str,registry:&str,label:&str|->Result<(),String>{
        let Some(value)=row.get(key) else{return Ok(());};
        let id=value.as_str().ok_or_else(||format!("{label} 연결 형식 오류"))?;
        if !id.is_empty()&&!settings[registry].as_array().is_some_and(|rows|
            rows.iter().any(|r|r["id"].as_str()==Some(id))){
            return Err(format!("{label} 연결 대상이 등록되어 있지 않습니다."));
        }
        Ok(())
    };
    if let Some(locations)=settings.get("dispatchLocations").and_then(Value::as_array){
        for (id,mode) in [("STORE","DIRECT"),("FACTORY","REQUEST")]{
            if !locations.iter().any(|row|row["id"]==id&&row["mode"]==mode&&row["active"].as_bool()!=Some(false)){
                return Err("기존 출고 방식의 식별자는 유지해야 합니다.".into());
            }
        }
        for row in locations{
            // Existing combination keys use | as a separator.
            if row["id"].as_str().is_none_or(|id|id.contains('|')||id.trim()!=id){
                return Err("출고지 식별자 형식 오류".into());
            }
            if !matches!(row["mode"].as_str(),Some("DIRECT"|"REQUEST")){
                return Err("출고 방식을 선택하세요.".into());
            }
            check(row,"senderId","senderProfiles","출고지 송하인")?;
        }
    }
    check(settings,"defaultBusinessId","businessProfiles","기본 사업자")?;
    for key in ["businessProfiles","salesChannels"]{
        for row in settings[key].as_array().into_iter().flatten(){
            check(row,"accountId","accounts","입금 계좌")?;
            check(row,"senderId","senderProfiles","송하인")?;
            if key=="salesChannels"{check(row,"businessId","businessProfiles","사업자")?;}
        }
    }
    Ok(())
}

/// Apply the original Tauri settings_patch rules to an authoritative snapshot.
/// Also used for legacy Tauri snapshots so no second host-owned rule remains.
pub fn apply_settings_changes(
    mut state:Value,is_test:bool,changes:&Value,expected:&Value
)->Result<Value,String>{
    let changes=changes.as_object().ok_or("설정 변경 형식 오류")?;
    let expected=expected.as_object().ok_or("설정 기준값 형식 오류")?;
    if changes.is_empty(){return Ok(state);}
    if is_test && ["excelDirectory","factoryReplyDirectory","orderImageInboxDirectory"]
        .iter().any(|key|changes.contains_key(*key)){
        return Err("격리 작업공간의 Excel 보관 경로는 변경할 수 없습니다.".into());
    }
    let allowed=[
        "senderPostcode","senderOfficialAddress","excelDirectory","factoryReplyDirectory",
        "orderImageInboxDirectory","colorGuidanceGroups",
        "automaticMessageTemplates","provisionalProductNotices",
        "kakaoTitleMappings","kakaoTitleEnabled","panelRatios",
        "receptionVerticalRatio","operatorName","uiScale","accounts",
        "defaultAccountId","senderName","senderAddress","senderPhone",
        "senderMobile","rounding","brandAccounts","specialPolicy",
        "businessProfiles","senderProfiles","salesChannels","defaultBusinessId","dispatchLocations",
    ];
    for (field,updated) in changes{
        if !allowed.contains(&field.as_str()) || !expected.contains_key(field){
            return Err("허용되지 않은 설정 변경이거나 기준값이 누락되었습니다.".into());
        }
        let before=state["settings"].get(field.as_str()).unwrap_or(&Value::Null);
        if before!=&expected[field] && before!=updated{
            return Err(crate::terminology::settings_changed(field));
        }
    }
    if let Some(profiles)=changes.get("businessProfiles"){
        for key in ["BANDOSTAND","BANDOMALL"]{
            if let Some(old)=crate::legacy_account_business(&state["settings"],key){
                if !profiles.as_array().is_some_and(|rows|rows.iter().any(|row|
                    row["id"]==old["id"]&&row["legacyAccountKey"].as_str()==Some(key))){
                    return Err("기존 추천 계좌에 연결된 사업자는 유지해야 합니다.".into());
                }
            }
        }
    }
    let prior_sender_settings=changes.contains_key("senderProfiles").then(||state["settings"].clone());
    let prior_address=state["settings"].get("senderAddress").cloned().unwrap_or(Value::Null);
    let prior_notices=state["settings"].get("provisionalProductNotices").cloned().unwrap_or(Value::Null);
    {
        let settings=state["settings"].as_object_mut().ok_or("설정 데이터 오류")?;
        for (field,updated) in changes{
            if updated.is_null(){settings.remove(field);}
            else{settings.insert(field.clone(),updated.clone());}
        }
    }
    let projected=if ["businessProfiles","brandAccounts","defaultAccountId"].iter().any(|key|changes.contains_key(*key)){
        crate::project_legacy_accounts(&mut state["settings"])?
    }else{false};
    reconcile_sender_address_metadata(&mut state["settings"],changes,&prior_address)?;
    if let Some(before)=prior_sender_settings.as_ref(){
        validate_sender_transition(before,&state["settings"],&state["orders"])?;
    }
    if ["senderProfiles","senderName","senderAddress","senderPostcode","senderPhone","senderMobile","senderOfficialAddress"]
        .iter().any(|key|changes.contains_key(*key)){
        project_legacy_sender(&mut state["settings"])?;
    }
    if changes.contains_key("colorGuidanceGroups"){
        // Reuse the exact Rust SKU/model-family validator.
        crate::validate_native_model_groups(&state)?;
    }
    if changes.contains_key("automaticMessageTemplates"){
        crate::validate_message_templates(&state)?;
    }
    if changes.contains_key("provisionalProductNotices"){
        let before=serde_json::json!({"settings":{"provisionalProductNotices":prior_notices}});
        crate::validate_provisional_notice_transition(&before,&state)?;
    }
    if projected||["accounts","defaultAccountId","brandAccounts"]
        .iter().any(|key|changes.contains_key(*key)){
        crate::validation::validate_accounts(&state)?;
    }
    if ["accounts","businessProfiles","senderProfiles","salesChannels","defaultBusinessId","dispatchLocations"]
        .iter().any(|key|changes.contains_key(*key)){
        validate_business_directory(&state["settings"])?;
        if changes.contains_key("businessProfiles")||changes.contains_key("accounts"){
            for client in state["clients"].as_array().into_iter().flatten(){
                if client["deletedAt"].is_null(){
                    crate::validate_client_directory(&state["settings"],client)?;
                }
            }
        }
    }
    Ok(state)
}

/// Schema-v2 settings mutation, including per-field CAS and the shared SQLite
/// transaction. This performs no migrations, backups or path selection.
pub fn patch_settings_v2(
    conn:&mut Connection,is_test:bool,changes:&Value,expected:&Value
)->Result<Value,String>{
    let version:i64=conn.query_row(
        "SELECT version FROM core_schema WHERE key='business-core'",
        [],|row|row.get(0),
    ).map_err(|_|"운영 DB 스키마 버전 확인에 실패했습니다.".to_owned())?;
    if !crate::supported_relational_version(version){return Err("지원하지 않는 업무 DB 버전입니다.".into());}
    if changes.as_object().is_some_and(serde_json::Map::is_empty){
        return crate::read_v2_snapshot(conn);
    }
    crate::storage::update_v2_entity_if_changed(conn,true,|before|{
        let next=apply_settings_changes(before.clone(),is_test,changes,expected)?;
        Ok((next!=*before).then_some(next))
    })
}


// Account transfer only changes registry references, never order or payment history.
pub fn account_identity(account:&Value)->Option<(String,String)>{
    let bank=account["bank"].as_str()?.chars().filter(|c|!c.is_whitespace()).collect::<String>().to_lowercase();
    let canonical=match bank.as_str(){
        "kb국민은행"|"kb국민"|"국민은행"|"국민"=>"국민은행",
        "신한은행"|"신한"=>"신한은행",
        "우리은행"|"우리"=>"우리은행",
        "하나은행"|"하나"|"keb하나은행"|"keb하나"=>"하나은행",
        "nh농협은행"|"nh농협"|"농협은행"=>"농협은행",
        "ibk기업은행"|"ibk기업"|"기업은행"|"기업"=>"기업은행",
        "sc제일은행"|"sc제일"|"제일은행"=>"sc제일은행",
        "카카오뱅크"|"카카오은행"=>"카카오뱅크",
        "케이뱅크"|"k뱅크"=>"케이뱅크",
        "토스뱅크"=>"토스뱅크",
        _=>bank.as_str(),
    };
    let number=account["number"].as_str()?.chars().filter(|c|!c.is_whitespace()&&*c!='-').collect::<String>();
    if canonical.is_empty()||number.is_empty()||!number.bytes().all(|b|b.is_ascii_digit()){return None;}
    Some((canonical.to_owned(),number))
}
fn account_references(state:&Value,id:&str)->[usize;4]{
    let settings=&state["settings"];
    let count=|key:&str|settings[key].as_array().into_iter().flatten()
        .filter(|r|r["accountId"].as_str()==Some(id)).count();
    let clients=state["clients"].as_array().into_iter().flatten().filter(|r|
        r["deletedAt"].is_null()&&(r["preferredAccountId"].as_str()==Some(id)||
            r["businessAccountIds"].as_object().is_some_and(|m|m.values().any(|v|v.as_str()==Some(id))))).count();
    let legacy=crate::unresolved_legacy_account_count(settings,id);
    [count("businessProfiles"),count("salesChannels"),clients,legacy]
}
pub fn preview_account_transfer(state:&Value,revision:u64,source:&str)->Result<Value,String>{
    if state["revision"].as_u64()!=Some(revision){return Err("설정이 변경되었습니다. 다시 불러온 후 이관하세요.".into());}
    let accounts=state["settings"]["accounts"].as_array().ok_or("입금 계좌 목록 오류")?;
    if source.is_empty()||!accounts.iter().any(|a|a["id"].as_str()==Some(source)){
        return Err("선택한 계좌를 확인하세요.".into());
    }
    let counts=account_references(state,source);
    if counts.iter().all(|n|*n==0){return Err("이관할 계좌 연결이 없습니다.".into());}
    Ok(serde_json::json!({"revision":revision,"counts":counts}))
}
pub fn apply_account_transfer(state:&Value,is_test:bool,request:&Value)->Result<Value,String>{
    let revision=request["revision"].as_u64().ok_or("이관 기준 revision 누락")?;
    let source=request["sourceId"].as_str().ok_or("선택한 계좌 누락")?;
    let preview=preview_account_transfer(state,revision,source)?;
    if preview["counts"]!=request["counts"]{return Err("이관 대상이 변경되었습니다. 다시 확인하세요.".into());}
    let selected:Vec<bool>=serde_json::from_value(request["selected"].clone()).map_err(|_|"이관 대상 선택 오류")?;
    let counts:Vec<usize>=serde_json::from_value(preview["counts"].clone()).map_err(|_|"이관 대상 수 오류")?;
    if selected.len()!=4||!selected.iter().any(|v|*v)||selected.iter().zip(&counts).any(|(s,n)|*s&&*n==0){
        return Err("이관할 대상을 선택하세요.".into());
    }
    let original=&state["settings"];
    let accounts=original["accounts"].as_array().ok_or("입금 계좌 목록 오류")?;
    let source_row=accounts.iter().find(|a|a["id"].as_str()==Some(source)).ok_or("선택한 계좌 누락")?;
    let mut settings=original.clone();
    let target=if let Some(id)=request["existingId"].as_str(){
        if !request["newAccount"].is_null(){return Err("이관 대상 계좌 지정 오류".into());}
        let row=accounts.iter().find(|a|a["id"].as_str()==Some(id)).ok_or("이관 대상 계좌가 등록되어 있지 않습니다.")?;
        if id==source||account_identity(row).is_some_and(|key|Some(key)==account_identity(source_row)){
            return Err("선택한 계좌와 동일한 계좌로 이관할 수 없습니다.".into());
        }
        if account_identity(row).is_none()||row["holder"].as_str().is_none_or(|s|s.trim().is_empty()){
            return Err("이관 대상 계좌 정보를 확인하세요.".into());
        }
        id.to_owned()
    }else{
        let row=&request["newAccount"];
        let id=row["id"].as_str().filter(|s|!s.is_empty()).ok_or("신규 계좌 ID 누락")?;
        let identity=account_identity(row).ok_or("은행명과 계좌번호를 확인하세요.")?;
        let holder=row["holder"].as_str().filter(|s|!s.trim().is_empty()).ok_or("예금주를 입력하세요.")?;
        if accounts.iter().any(|a|a["id"].as_str()==Some(id)||account_identity(a).as_ref()==Some(&identity)){
            return Err("이미 등록된 계좌입니다. 등록된 계좌를 사용하세요.".into());
        }
        settings["accounts"].as_array_mut().ok_or("계좌 목록 오류")?.push(serde_json::json!({
            "id":id,"bank":row["bank"],"number":row["number"],"holder":holder
        }));
        id.to_owned()
    };
    let mut next=state.clone();
    for (i,key) in ["businessProfiles","salesChannels"].into_iter().enumerate(){
        if selected[i]{
            for row in settings[key].as_array_mut().into_iter().flatten(){
                if row["accountId"].as_str()==Some(source){row["accountId"]=serde_json::json!(target);}
            }
        }
    }
    if selected[2]{
        for row in next["clients"].as_array_mut().into_iter().flatten(){
            if !row["deletedAt"].is_null(){continue;}
            if row["preferredAccountId"].as_str()==Some(source){row["preferredAccountId"]=serde_json::json!(target);}
            if let Some(map)=row["businessAccountIds"].as_object_mut(){
                for value in map.values_mut(){
                    if value.as_str()==Some(source){*value=serde_json::json!(target);}
                }
            }
        }
    }
    if selected[3]{
        if settings["defaultAccountId"].as_str()==Some(source){settings["defaultAccountId"]=serde_json::json!(target);}
        for key in ["BANDOSTAND","BANDOMALL"]{
            if crate::legacy_account_business(&settings,key).is_none()&&settings["brandAccounts"][key].as_str()==Some(source){
                settings["brandAccounts"][key]=serde_json::json!(target);
            }
        }
    }
    let mut changes=Map::new();let mut expected=Map::new();
    for key in ["accounts","businessProfiles","salesChannels","defaultAccountId","brandAccounts"]{
        if settings[key]!=original[key]{changes.insert(key.into(),settings[key].clone());expected.insert(key.into(),original[key].clone());}
    }
    let next=apply_settings_changes(next,is_test,&Value::Object(changes),&Value::Object(expected))?;
    crate::validation::validate_accounts(&next)?;
    for client in next["clients"].as_array().into_iter().flatten().filter(|c|c["deletedAt"].is_null()){
        crate::validate_client_directory(&next["settings"],client)?;
    }
    Ok(next)
}
pub fn transfer_account_v2(conn:&mut Connection,is_test:bool,request:&Value)->Result<Value,String>{
    crate::storage::update_v2_entity_with_color_policy(conn,true,false,|before|{
        let next=apply_account_transfer(before,is_test,request)?;
        Ok((next!=*before).then_some(next))
    })
}
