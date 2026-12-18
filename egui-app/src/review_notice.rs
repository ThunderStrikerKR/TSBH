//! Shared presentation and button policy for reception review notices.
//! Native issue identity, severity, approval evidence and workflow gates remain authoritative.
use eframe::egui::Ui;
use serde_json::{json,Value};
use crate::theme::{ButtonRole,ReviewTone};

fn text<'a>(row:&'a Value,key:&str)->&'a str {
    row.get(key).and_then(Value::as_str).unwrap_or("")
}


/// Retain only the fields used by the existing target resolver, from the
/// exact catalog sent to native issue generation. Preserve row order and
/// eligibility flags; never retain prices, variants, histories or settings.
pub(crate) fn freight_target_catalog(state:&Value,order:&Value)->Value{
    let used:std::collections::HashSet<&str>=order["recipients"].as_array().into_iter().flatten()
        .flat_map(|recipient|recipient["items"].as_array().into_iter().flatten())
        .map(|item|text(item,"productId")).filter(|id|!id.is_empty()).collect();
    let products=state["products"].as_array().into_iter().flatten()
        .filter(|product|used.contains(text(product,"id")))
        .map(|product|json!({
            "id":product["id"],"name":product["name"],"shippingGroupId":product["shippingGroupId"],
            "shippingGroupIdsByDispatchLocation":product["shippingGroupIdsByDispatchLocation"],
            "deletedAt":product["deletedAt"],"active":product["active"],"supersededBy":product["supersededBy"]
        })).collect::<Vec<_>>();
    let groups_used:std::collections::HashSet<&str>=products.iter()
        .flat_map(|product|std::iter::once(text(product,"shippingGroupId")).chain(
            product["shippingGroupIdsByDispatchLocation"].as_object().into_iter().flat_map(|m|m.values().filter_map(Value::as_str))))
        .filter(|id|!id.is_empty()).collect();
    let groups=state["shipping"]["groups"].as_array().into_iter().flatten()
        .filter(|group|groups_used.contains(text(group,"id")))
        .map(|group|json!({"id":group["id"],"name":group["name"],"deletedAt":group["deletedAt"],"dispatchLocationId":group["dispatchLocationId"]}))
        .collect::<Vec<_>>();
    json!({"products":products,"shipping":{"groups":groups}})
}

pub(crate) fn freight_rate_targets(state:&Value,recipient:&Value,origins:&[&str],item_id:Option<&str>)->Vec<Value>{
    let Some(products)=state["products"].as_array() else{return Vec::new()};
    let Some(items)=recipient["items"].as_array() else{return Vec::new()};
    let mut targets=Vec::new();
    let mut seen=std::collections::HashSet::new();
    for item in items{
        if item_id.is_some_and(|id|text(item,"id")!=id) ||
            (!origins.is_empty()&&!origins.contains(&text(item,"origin"))){continue;}
        let pid=text(item,"productId");
        if pid.is_empty(){continue;}
        let Some(product)=products.iter().find(|p|text(p,"id")==pid&&
            p["deletedAt"].is_null()&&p["active"]!=false&&p["supersededBy"].is_null())else{continue};
        let origin=text(item,"origin");
        let scoped=bando_data_access::shipping_group_id_at(product,&state["shipping"],origin);
        // A missing legacy group id was historically suppressed instead of
        // offering an unrelated default freight edit.
        let stale_legacy=scoped.is_empty()&&matches!(origin,""|"FACTORY")&&
            !product["shippingGroupIdsByDispatchLocation"].get("FACTORY").is_some()&&
            !text(product,"shippingGroupId").is_empty()&&
            !state["shipping"]["groups"].as_array().into_iter().flatten().any(|g|text(g,"id")==text(product,"shippingGroupId"));
        if stale_legacy{continue;}
        let gid=scoped;
        let name=if gid.is_empty(){text(product,"name")}else{
            let Some(group)=state["shipping"]["groups"].as_array().and_then(|groups|
                groups.iter().find(|g|text(g,"id")==gid&&g["deletedAt"].is_null()))else{continue};
            text(group,"name")
        };
        if seen.insert((origin,!gid.is_empty(),if gid.is_empty(){pid}else{gid})){
            let mut target=json!({"productId":pid,"groupId":gid,"name":name});
            if !origin.is_empty(){target["origin"]=json!(origin);}
            targets.push(target);
        }
    }
    targets
}

pub(crate) fn show_freight_rate_actions(ui:&mut Ui,issue:&Value,enabled:bool)->Option<Value>{
    if text(issue,"kind")!="FREIGHT"||text(issue,"severity")=="INFO"{return None;}
    let targets=issue["freightRateTargets"].as_array()?;
    let mut clicked=None;
    for target in targets{
        let caption=if text(target,"groupId").is_empty(){"상품 운임 설정"}else{"그룹 운임 설정"};
        let name=text(target,"name");
        let label=if name.is_empty(){caption.to_owned()}else{format!("{caption} ({name})")};
        if crate::button::review_action(ui,&label,ButtonRole::Standard,enabled).clicked(){
            clicked=Some(target.clone());
        }
    }
    clicked
}

pub(crate) fn has_freight_rate_targets(issue:&Value)->bool{
    issue["freightRateTargets"].as_array().is_some_and(|targets|!targets.is_empty())
}

#[cfg(test)]
#[test]
fn freight_rate_targets_deduplicate_groups_and_respect_origin_and_identity(){
    let state=json!({"products":[
        {"id":"p1","name":"A","shippingGroupId":"g"},
        {"id":"p2","name":"B","shippingGroupId":"g"},
        {"id":"p3","name":"C"},
        {"id":"p4","name":"D","shippingGroupId":"missing"}
    ],"shipping":{"groups":[{"id":"g","name":"그룹"}]}});
    let recipient=json!({"items":[
        {"id":"i1","productId":"p1","origin":"FACTORY"},
        {"id":"i2","productId":"p2","origin":"FACTORY"},
        {"id":"i3","productId":"p3","origin":"STORE"},
        {"id":"i4","productId":"p4","origin":"FACTORY"}
    ]});
    let factory=freight_rate_targets(&state,&recipient,&["FACTORY"],None);
    assert_eq!(factory,vec![json!({"productId":"p1","groupId":"g","name":"그룹","origin":"FACTORY"})]);
    let store=freight_rate_targets(&state,&recipient,&["STORE"],None);
    assert_eq!(store,vec![json!({"productId":"p3","groupId":"","name":"C","origin":"STORE"})]);
    assert!(freight_rate_targets(&state,&recipient,&["FACTORY"],Some("i3")).is_empty());
}

#[cfg(test)]
#[test]
fn compact_freight_catalog_preserves_existing_target_resolution(){
    let state=json!({"products":[
        {"id":"p1","name":"A","shippingGroupId":"g","variants":[{"price":3000}]},
        {"id":"p2","name":"B","shippingGroupId":"g"},
        {"id":"p3","name":"C"},
        {"id":"p4","name":"D","active":false},
        {"id":"p5","name":"E","shippingGroupId":"deleted-group"},
        {"id":"p6","name":"F","supersededBy":"p3"},
        {"id":"p7","name":"G","deletedAt":"yesterday"},
        {"id":"unrelated","name":"unrelated"}
    ],"shipping":{"groups":[
        {"id":"g","name":"그룹","current":{"fees":{"1":3000}},"history":[{}]},
        {"id":"deleted-group","name":"삭제","deletedAt":"yesterday","dispatchLocationId":"STORE"},
        {"id":"unrelated-group","name":"무관"}
    ],"combinations":[{}]},"clients":[{}],"settings":{}});
    let recipient=json!({"items":[
        {"id":"i1","productId":"p1","origin":"FACTORY"},
        {"id":"i2","productId":"p2","origin":"FACTORY"},
        {"id":"i3","productId":"p3","origin":"STORE"},
        {"id":"i4","productId":"p4","origin":"STORE"},
        {"id":"i5","productId":"p5","origin":"STORE"},
        {"id":"i6","productId":"p6","origin":"STORE"},
        {"id":"i7","productId":"p7","origin":"FACTORY"}
    ]});
    let order=json!({"recipients":[recipient]});
    let recipient=&order["recipients"][0];
    let compact=freight_target_catalog(&state,&order);
    assert_eq!(compact["products"].as_array().unwrap().len(),7);
    assert_eq!(compact["shipping"]["groups"].as_array().unwrap().len(),2);
    assert!(compact.get("clients").is_none());
    assert!(compact["products"][0].get("variants").is_none());
    assert!(compact["shipping"]["groups"][0].get("history").is_none());
    for origins in [&[][..],&["FACTORY"][..],&["STORE"][..]]{
        for item in [None,Some("i1"),Some("i2"),Some("i3"),Some("i4"),Some("i5"),Some("i6"),Some("i7"),Some("missing")]{
            assert_eq!(freight_rate_targets(&compact,recipient,origins,item),
                freight_rate_targets(&state,recipient,origins,item));
        }
    }
    assert_eq!(freight_rate_targets(&compact,recipient,&[],None).len(),2);
}

pub(crate) const PRODUCT_ACTION:&str="상품 선택";
pub(crate) const FREIGHT_ACTION:&str="운임 입력";
pub(crate) const APPROVE_ACTION:&str="현재 정보 승인";
pub(crate) const INQUIRY_WAIT:&str="거래처 회신 대기";

pub(crate) fn input_action_caption(field:&str)->&'static str{
    match field{"name"=>"수취인명 수정","address"=>"배송주소 수정","phone"=>"전화번호 수정",
        "mobile"=>"휴대폰 번호 수정","unitPrice"=>"단가 입력","quantity"=>"수량 수정",_=>"입력 위치로 이동"}
}
// Only render actions with an existing, identifiable destination.
pub(crate) fn navigation_caption(issue:&Value,recognition:&Value)->Option<&'static str>{
    let kind=text(issue,"kind");
    let rid=text(issue,"recipientId");
    let row=recognition["recipients"].as_array().into_iter().flatten()
        .find(|row|!rid.is_empty()&&text(row,"id")==rid);
    let item=review_item_context(issue,recognition);
    let title=text(issue,"title");
    let label=match kind{
        "CLIENT"|"CLIENT_MATCH_CONFLICT"|"CLIENT_MATCH_ERROR" if rid.is_empty()=>"거래처 선택",
        "DOCUMENT_UNASSIGNED"|"ANALYSIS_INCOMPLETE"|"RECIPIENT" if rid.is_empty()=>"직접 분류",
        "NAME" if row.is_some()=>if title.contains("원문 연결"){"수취인명 수정"}else{"수취인명 입력"},
        "ADDRESS" if row.is_some()=>if row.is_some_and(|r|text(r,"address").trim().is_empty()){"배송주소 입력"}else{"배송주소 수정"},
        "CONTACT" if row.is_some()=>if row.is_some_and(|r|text(r,"phone").is_empty()&&text(r,"mobile").is_empty()){"연락처 입력"}
            else if text(issue,"linkKey").ends_with(":phone"){"전화번호 수정"}else{"휴대폰 번호 수정"},
        "CANDIDATE_name" if row.is_some()=>"수취인명 수정",
        "CANDIDATE_address" if row.is_some()=>"배송주소 수정",
        "CANDIDATE_phone" if row.is_some()=>"전화번호 수정",
        "CANDIDATE_mobile" if row.is_some()=>"휴대폰 번호 수정",
        "ITEM" if row.is_some()=>if issue["internalReviewFirst"]==true{"직접 분류"}else{"상품 추가"},
        "MODEL"|"MODEL_CHOICE"|"ALIAS_CONFLICT"|"CATEGORY_CONFLICT"|"MODEL_CONFIRM" if item.is_some()=>PRODUCT_ACTION,
        "OPTION" if item.is_some()=>"옵션 수정",
        "SALE_STATUS" if item.is_some()=>"상품 변경",
        "QUANTITY_LINK" if item.is_some()=>"수량 분류",
        "QUANTITY_MISSING" if item.is_some()=>if text(issue,"resolution")=="PROVISIONALLY_APPROVED"{"수량 수정"}else{"수량 입력"},
        "QUANTITY_INVALID" if item.is_some()=>"수량 수정",
        "PRICE" if item.is_some()=>"단가 입력",
        "APPLIED" if item.is_some()=>"적용 위치 확인",
        _=>return None,
    };
    Some(label)
}
pub(crate) fn alias_review_query(issue:&Value,recognition:&Value)->Option<String>{
    let kind=text(issue,"kind");
    if !matches!(kind,"ALIAS_CONFLICT"|"ALIAS_REGISTRATION_WARNING"){return None;}
    let (_,item)=review_item_context(issue,recognition)?;
    if kind=="ALIAS_REGISTRATION_WARNING"{
        return Some(text(item,"name").split('/').next().unwrap_or("").trim().to_owned());
    }
    let terms=item["reviewConflict"]["registrations"].as_array().into_iter().flatten()
        .map(|r|text(r,"term")).filter(|s|!s.is_empty()).collect::<std::collections::BTreeSet<_>>();
    // Multiple independent conflicting terms must not be hidden by
    // arbitrarily selecting the first. Show the existing full list.
    Some(if terms.len()==1{terms.into_iter().next().unwrap_or("").to_owned()}else{String::new()})
}
pub(crate) fn confirmed_input_field(issue:&Value)->Option<&'static str>{
    if text(issue,"severity")!="ACTION"{return None;}
    match text(issue,"kind"){
        "NAME"|"CANDIDATE_name"=>Some("name"),
        "ADDRESS"|"CANDIDATE_address"=>Some("address"),
        "CANDIDATE_phone"=>Some("phone"),
        "CANDIDATE_mobile"=>Some("mobile"),
        "CONTACT"=>Some(if text(issue,"linkKey").ends_with(":phone"){"phone"}else{"mobile"}),
        "PRICE"=>Some("unitPrice"),
        "QUANTITY_MISSING"|"QUANTITY_INVALID"|"QUANTITY_LINK"=>Some("quantity"),
        _=>None,
    }
}
pub(crate) fn confirmed_product_action(issue:&Value)->bool{
    text(issue,"severity")=="ACTION"&&(model_resolution_kind(text(issue,"kind"))||matches!(text(issue,"kind"),"OPTION"|"SALE_STATUS"))
}

// Normal stage waiting notices remain visible even when the order card
// already shows the next action. Only their presentation tone changes.
pub(crate) fn waiting_payment_amount(detail:&str)->bool{
    detail.rsplit_once(" 입금 청구 ").is_some_and(|(dealer,amount)|
        !dealer.trim().is_empty()&&amount.strip_suffix('원').is_some_and(|n|
            !n.is_empty()&&n.chars().any(|c|c.is_ascii_digit())&&
            n.chars().all(|c|c.is_ascii_digit()||c==',')))
}
pub(crate) fn routine_stage_notice(issue:&Value)->bool{
    if text(issue,"kind")!="STAGE_BLOCKER"||text(issue,"severity")!="ACTION"{return false;}
    let detail=text(issue,"detail").trim().trim_end_matches('.');
    let problem=detail.rsplit_once(": ").map(|(_,problem)|problem).unwrap_or(detail);
    matches!(problem,"운임 적용 필요"|"계좌 안내 완료 필요")||waiting_payment_amount(detail)
}
pub(crate) fn issue_tone(issue:&Value)->ReviewTone {
    if text(issue,"kind")=="SALES_DIRECTORY"||routine_stage_notice(issue){return ReviewTone::Info;}
    match (text(issue,"severity"),text(issue,"kind"),text(issue,"resolution")) {
        ("ERROR",_,_) | (_,"CLIENT_MATCH_ERROR",_) => ReviewTone::Error,
        ("INFO",_,"RESOLVED") => ReviewTone::Complete,
        ("INFO",_,_) => ReviewTone::Info,
        _ => ReviewTone::Action,
    }
}

/// Stable visual partition only. Severity/evidence retain their native meaning,
/// including blue advisory exceptions which can still offer controls.
pub(crate) fn review_sort_key(issue:&Value)->bool{
    matches!(issue_tone(issue),ReviewTone::Info|ReviewTone::Complete)
}

/// Shared reception/workflow guidance. The existing direct input remains
/// available for a one-off amount; registered prices/rates are reusable.
pub(crate) fn pricing_registration_hint(kind:&str)->Option<&'static str>{
    match kind{
        "PRICE"=>Some("상품 관리에서 상품 및 옵션의 거래처 등급별 판매가를 등록하세요. 이번 주문만 변경하려면 단가를 직접 입력하세요."),
        "FREIGHT"=>Some("운임 관리에서 배송 그룹 및 수량별 운임을 확인 및 등록하세요. 이번 주문만 변경하려면 운임을 직접 입력하세요."),
        _=>None
    }
}

pub(crate) fn model_resolution_kind(kind:&str)->bool{
    matches!(kind,"MODEL"|"MODEL_CHOICE"|"ALIAS_CONFLICT"|"CATEGORY_CONFLICT"|"MODEL_CONFIRM")
}
pub(crate) const MODEL_RESOLUTION_GUIDANCE:&str=
    "품목 클릭 → 상품 변경 → 선택 → 적용 → 초안에 적용";

pub(crate) fn validation_approval_request(issue:&Value)->Value{
    json!({"issueId":issue["issueId"],"approvalBasis":issue["approvalBasis"]})
}
pub(crate) fn show_validation_approval_action(ui:&mut Ui,issue:&Value,enabled:bool)->Option<bool>{
    let cancel=issue["canCancelCurrent"]==true;
    if !cancel && issue["canApproveCurrent"]!=true{return None;}
    let caption=if cancel{"승인 취소"}else{match text(issue,"kind"){
        "DOCUMENT_UNASSIGNED"=>"주문 정보 아님","ANALYSIS_INCOMPLETE"=>"검토 완료",
        "ADDRESS"|"CANDIDATE_address"=>"현재 주소 승인",
        "CONTACT"|"CANDIDATE_phone"|"CANDIDATE_mobile"=>"현재 번호 승인",
        "CANDIDATE_name"=>"현재 이름 승인","OPTION"=>"현재 옵션 승인",
        "SALE_STATUS"|"ALIAS_CONFLICT"|"CATEGORY_CONFLICT"|"MODEL_CONFIRM"=>"현재 상품 승인",
        "QUANTITY_LINK"|"QUANTITY_MISSING"=>"현재 수량 승인",
        _=>APPROVE_ACTION,
    }};
    crate::button::review_action(ui,caption,ButtonRole::Standard,enabled).clicked().then_some(cancel)
}
pub(crate) fn inquiry_request(issue:&Value)->Value{
    json!({"issueId":issue["issueId"],"inquiryBasis":issue["inquiryBasis"]})
}
pub(crate) fn show_inquiry_action(ui:&mut Ui,issue:&Value,enabled:bool)->Option<bool>{
    let cancel=issue["canCancelInquiry"]==true;
    if !cancel && issue["canRequestInquiry"]!=true{return None;}
    let caption=if cancel{"문의 취소"}else if text(issue,"kind")=="SALE_STATUS"{
        match text(&issue["inquiryBasis"],"evidence"){"판매중지"=>"판매중지 안내","품절"=>"품절 안내",_=>"거래처에 문의"}
    }else{"거래처에 문의"};
    crate::button::review_action(ui,caption,ButtonRole::Standard,enabled).clicked().then_some(cancel)
}
pub(crate) const INQUIRY_GUIDANCE:&str="복사용 자동 메시지를 전달하고 회신 내용을 입력하세요.";
// Presentation only: retain native issue identity, approval and routing.
pub(crate) fn review_item_context<'a>(issue:&Value,recognition:&'a Value)->Option<(&'a Value,&'a Value)>{
    let rid=text(issue,"recipientId");
    let iid=text(issue,"itemId");
    if rid.is_empty()||iid.is_empty(){return None;}
    let row=recognition.get("recipients")?.as_array()?.iter()
        .find(|r|text(r,"id")==rid)?;
    let item=row.get("items")?.as_array()?.iter().find(|i|text(i,"id")==iid)?;
    Some((row,item))
}
pub(crate) fn unidentified_product_caption(issue:&Value,recognition:&Value)->Option<String>{
    if text(issue,"kind")!="MODEL"||text(issue,"severity")=="INFO"||
        text(issue,"title")=="등록된 상품과 옵션을 확인하세요"{return None;}
    let (row,item)=review_item_context(issue,recognition)?;
    let who=text(row,"name").trim();
    let product=text(item,"name").trim();
    let raw=text(item,"raw").trim();
    let product=if product.is_empty(){raw}else{product};
    if product.is_empty(){return None;}
    Some(format!("{} \"{product}\" 제품 선택 필요",if who.is_empty(){"수취인"}else{who}))
}
// Korean particles follow the displayed source/model, not its quotation mark.
pub(crate) fn final_consonant(value:&str)->Option<u32>{
    let c=value.trim().chars().last()?;
    let n=c as u32;
    if (0xac00..=0xd7a3).contains(&n){return Some((n-0xac00)%28);}
    match c {
        '0'=>Some(21),'1'|'7'|'8'=>Some(8),'3'=>Some(16),'6'=>Some(1),
        '2'|'4'|'5'|'9'=>Some(0),_=>None,
    }
}
pub(crate) fn inherited_message_groups(issues:&[Value],indices:&[usize],recognition:&Value)
    ->Vec<(String,Vec<usize>)>{
    let mut groups:Vec<(Option<(String,String)>,Vec<usize>)>=Vec::new();
    for &index in indices {
        let issue=&issues[index];
        let key=review_item_context(issue,recognition).and_then(|(_,item)|{
            let term=text(&item["match"],"term").trim();
            let model=text(item,"name").split('/').next().unwrap_or("").trim();
            if term.is_empty()||model.is_empty(){None}
            else{Some((term.to_owned(),model.to_owned()))}
        });
        if let Some((_,members))=groups.iter_mut().find(|(k,_)|*k==key){
            members.push(index);
        }else{groups.push((key,vec![index]));}
    }
    groups.into_iter().map(|(key,members)|{
        let deliveries=members.iter().map(|&i|text(&issues[i],"recipientId"))
            .filter(|id|!id.is_empty()).collect::<std::collections::HashSet<_>>().len();
        let caption=match key{
            Some((term,model))=>{
                let object=if final_consonant(&term).unwrap_or(0)==0{"를"}else{"을"};
                let direction=if matches!(final_consonant(&model),None|Some(0|8)){"로"}else{"으로"};
                format!("'{term}'{object} {model}{direction} 잠정 적용 (배송 {deliveries}건)")
            },
            None=>format!("공통 상품 자동 적용 / {}개 항목",members.len()),
        };
        (caption,members)
    }).collect()
}
// Display labels are independent of the native validation messages used for
// failure matching, approval evidence and stage gates.
pub(crate) fn review_caption<'a>(issue:&'a Value,recognition:&Value)->std::borrow::Cow<'a,str>{
    let kind=text(issue,"kind");
    let original=text(issue,"title");
    if issue["internalReviewFirst"]==true{
        return std::borrow::Cow::Borrowed(original);
    }
    if kind=="APPLIED" && matches!(original,"거래처 별칭 적용"|"공통 별칭 적용"){
        if let Some((_,item))=review_item_context(issue,recognition){
            let term=text(&item["match"],"term").trim();
            let model=text(item,"name").split('/').next().unwrap_or("").trim();
            if !term.is_empty()&&!model.is_empty(){
                let object=if final_consonant(term).unwrap_or(0)==0{"를"}else{"을"};
                let direction=if matches!(final_consonant(model),None|Some(0|8)){"로"}else{"으로"};
                return std::borrow::Cow::Owned(format!("'{term}'{object} {model}{direction} 적용 ({original})"));
            }
        }
    }
    let label=match kind{
        "CLIENT"=>"거래처 선택 필요",
        "CLIENT_MATCH_CONFLICT"=>"거래처 정보 불일치",
        "CLIENT_MATCH_ERROR"=>"거래처 자동선택 실패",
        "RECIPIENT" if original=="발주서 인식 불가: 수동 분류를 진행하세요"=>original,
        "RECIPIENT"=>"수취인 정보 없음",
        "NAME"=>"수취인명 누락",
        "ADDRESS"=>{
            let address=recognition.get("recipients").and_then(Value::as_array)
                .and_then(|rows|rows.iter().find(|row|text(row,"id")==text(issue,"recipientId")))
                .map(|row|text(row,"address").trim());
            if address==Some(""){"배송주소 누락"}else{"기본주소 확인 필요"}
        },
        "CONTACT" if original=="연락처가 없습니다"=>"연락처 누락",
        "CANDIDATE_name"=>"수취인명 후보 선택 필요",
        "CANDIDATE_address"=>"배송주소 후보 선택 필요",
        "CANDIDATE_phone"=>"전화번호 후보 선택 필요",
        "CANDIDATE_mobile"=>"휴대폰 번호 후보 선택 필요",
        "ITEM"=>"상품 정보 누락",
        "MODEL" if original=="등록된 상품과 옵션을 확인하세요"=>"상품 및 옵션 연결 오류",
        "MODEL_CHOICE"=>"상품 모델 선택 필요",
        "ALIAS_CONFLICT"=>"상품 별칭 충돌",
        "CATEGORY_CONFLICT"=>"상품 종류와 모델 불일치",
        "QUANTITY_LINK"=>"수량 연결 확인 필요",
        "OPTION"=>"상품 옵션 확인 필요",
        "MODEL_CONFIRM"=>"추천 상품 확인 필요",
        "ORIGIN"=>"출고지 미확정",
        "ACCOUNT"=>"입금 계좌 확인 필요",
        "NOTICE"=>"금액 및 계좌 재안내 필요",
        "QUANTITY_MISSING" if text(issue,"resolution")=="PROVISIONALLY_APPROVED"=>"수량 잠정 처리 완료",
        "QUANTITY_MISSING"=>"수량 미기재",
        "QUANTITY_INVALID"=>"수량 오류",
        "PRICE"=>"판매가 미등록",
        "FREIGHT"=>"운임 미확정",
        _=>original,
    };
    std::borrow::Cow::Borrowed(label)
}
pub(crate) fn review_instruction(kind:&str)->Option<&'static str>{
    match kind{
        "CLIENT"|"CLIENT_MATCH_CONFLICT"|"CLIENT_MATCH_ERROR"=>Some("적용할 거래처를 선택하세요."),
        "RECIPIENT"=>Some("수취인과 상품을 추가하세요."),
        "DOCUMENT_UNASSIGNED"=>Some("수동 분류에서 해당 원문을 대응하는 입력칸에 연결하거나 주문 정보 아님으로 승인하세요."),
        "ANALYSIS_INCOMPLETE"=>Some("수동 분류로 원문 전체를 검토하고 미귀속 재료를 처리한 뒤 검토 완료를 선택하세요."),
        "NAME"=>Some("수취인명을 입력하세요."),
        "ADDRESS"=>Some("주소를 확인하고 수정하세요. 현재 주소가 정확하면 승인할 수 있습니다."),
        "CONTACT"=>Some("연락처를 확인하고 입력 또는 수정하세요."),
        "QUANTITY_MISSING"=>Some("상품 수량을 확인하고 입력하세요."),
        "QUANTITY_INVALID"=>Some("1개 이상의 올바른 수량을 입력하세요."),
        "CANDIDATE_name"|"CANDIDATE_address"|"CANDIDATE_phone"|"CANDIDATE_mobile"=>
            Some("올바른 후보를 적용하거나 입력 위치에서 직접 수정하세요."),
        "ITEM"=>Some("배송할 상품과 수량을 추가하세요."),
        "MODEL"|"MODEL_CHOICE"=>Some("발주원문에 맞는 상품 모델을 선택하세요."),
        "ALIAS_CONFLICT"=>Some("서로 다른 상품으로 연결된 별칭입니다. 발주서에 맞는 상품을 선택하세요."),
        "CATEGORY_CONFLICT"=>Some("발주서의 상품 종류와 인식된 모델이 다릅니다. 발주서에 맞는 상품을 선택하세요."),
        "QUANTITY_LINK"=>Some("원문의 수량이 어느 상품에 해당하는지 확인하고 연결하세요."),
        "OPTION"=>Some("색상과 옵션을 확인하고 발주서에 맞게 수정하세요."),
        "MODEL_CONFIRM"=>Some("추천 상품이 발주서와 일치하는지 확인하세요."),
        "SALE_STATUS"=>Some("상품 관리에서 판매 상태를 확인하세요."),
        "ORIGIN"=>Some("품목의 출고지를 지정하세요."),
        "ACCOUNT"=>Some("사용할 입금 계좌를 등록하거나 선택하세요."),
        "NOTICE"=>Some("변경된 금액과 계좌를 확인하고 복사용 메시지로 다시 안내하세요."),
        _=>None
    }
}
// UI-only message projection. The native issue remains the source of all
// decisions, approvals, routing and stage blockers; never synthesize an issue.
pub(crate) fn review_card_message(issue:&Value,recognition:&Value)->Option<(String,Vec<String>)>{
    let kind=text(issue,"kind");
    let title=text(issue,"title");
    let detail=text(issue,"detail");
    let rid=text(issue,"recipientId");
    let row=recognition["recipients"].as_array().into_iter().flatten()
        .find(|r|!rid.is_empty()&&text(r,"id")==rid);
    let item=review_item_context(issue,recognition).map(|(_,item)|item);
    let name=row.map(|r|text(r,"name")).filter(|s|!s.trim().is_empty());
    let owner=name.map(|s|format!("{s}님의")).unwrap_or_else(||"해당 배송 건의".into());
    let product=item.map(|i|text(i,"name").split('/').next().unwrap_or("").trim())
        .filter(|s|!s.is_empty());
    let raw=item.map(|i|text(i,"raw").trim()).filter(|s|!s.is_empty());
    let term=item.map(|i|text(&i["match"],"term").trim()).filter(|s|!s.is_empty()).or(raw);
    let quoted=|s:&str|format!("'{s}'{}",if final_consonant(s).unwrap_or(0)==0{"를"}else{"을"});
    let item_subject=product.or(raw).map(|s|format!("{owner} 주문 상품 '{s}'"))
        .unwrap_or_else(||format!("{owner} 주문 상품"));
    let card=|t:&str,d:String|Some((t.to_owned(),if d.is_empty(){vec![]}else{vec![d]}));
    if matches!(kind,"SALES_DIRECTORY"|"DISPATCH_SPLIT"){return card(title,detail.to_owned());}
    if text(issue,"resolution")=="USER_APPROVED"{
        return if kind=="DOCUMENT_UNASSIGNED"{
            let raw=detail.strip_prefix("주문 정보 아님 — ").unwrap_or(detail);
            card("주문 정보 제외 완료",format!("{} 주문 정보가 아닌 것으로 확인하여 분류 대상에서 제외했습니다.",quoted(raw)))
        }else if kind=="ANALYSIS_INCOMPLETE"{
            card("발주서 검토 완료","발주서 전체 검토를 완료했습니다.".into())
        }else if kind=="NOTICE"{
            card("금액 및 계좌 재안내 승인 완료","변경된 금액 또는 계좌의 재안내 여부를 승인했습니다.".into())
        }else{
            let caption=detail.strip_suffix(" 사용자 승인").map(|v|format!("{v} 승인 완료"))
                .unwrap_or_else(||detail.to_owned());
            card(&caption,String::new())
        };
    }
    if kind=="DOCUMENT_UNASSIGNED"{
        let field=title.strip_prefix("연결되지 않은 ").unwrap_or("");
        if field.is_empty()||detail.is_empty(){return None;}
        let direction=if matches!(final_consonant(field),None|Some(0|8)){"로"}else{"으로"};
        return card(&format!("{field} 분류 필요"),
            format!("{} {field}{direction} 인식했으나 분류하지 못했습니다.",quoted(detail)));
    }
    if kind=="ANALYSIS_INCOMPLETE"{
        return card("발주서 검토 필요","발주서 전체 검토가 완료되지 않았습니다. 누락된 배송 정보나 상품이 있을 수 있습니다.".into());
    }
    if issue["internalReviewFirst"]==true{
        let field=match kind{"NAME"=>"수취인명","ADDRESS"=>"배송주소","CONTACT"=>"연락처","ITEM"=>"상품",_=>""};
        if !field.is_empty(){
            return card(&format!("{field} 분류 필요"),
                format!("{field}으로 추정되는 정보를 {owner} 정보로 분류하지 못했습니다.").replace("배송주소으로","배송주소로").replace("연락처으로","연락처로"));
        }
    }
    if kind=="CLIENT_MATCH_EVIDENCE"{
        let selected=title.strip_prefix("거래처 자동선택 (").and_then(|v|v.strip_suffix(')'));
        return card("거래처 자동 적용",selected.map(|s|format!("{} 거래처로 확인하여 적용했습니다.",quoted(s)))
            .unwrap_or_default());
    }
    if kind=="APPLIED"{
        let caption=match title{"거래처 별칭 적용"=>"거래처별 별칭 자동 적용","공통 별칭 적용"=>"공통 별칭 자동 적용",_=>"공통 상품 자동 적용"};
        let description=match (term,product){
            (Some(t),Some(p)) if title!="공통 상품 자동 적용"=>
                format!("{} {}으로 확인하여 '{p}' 상품을 적용했습니다.",quoted(t),
                    if title=="거래처 별칭 적용"{"거래처별 별칭"}else{"공통 별칭"}),
            (_,Some(p))=>format!("{owner} 주문 상품에 '{p}' 상품을 적용했습니다."),
            _=>detail.to_owned(),
        };
        return card(caption,description);
    }
    if kind=="ALIAS_REGISTRATION_WARNING"{
        return card(title,String::new());
    }
    match kind{
        "CLIENT"=>card("거래처 미확정","적용할 거래처가 확정되지 않았습니다.".into()),
        "CLIENT_MATCH_CONFLICT"|"CLIENT_MATCH_ERROR"=>{
            let (caption,description)=if kind=="CLIENT_MATCH_CONFLICT"{
                ("거래처 정보 불일치","서로 다른 거래처 정보가 확인되어 거래처를 확정하지 못했습니다.")
            }else{("거래처 자동선택 실패","거래처를 자동으로 선택하는 중 오류가 발생했습니다.")};
            let mut lines=vec![description.to_owned()];
            if !detail.is_empty()&&detail!=title{lines.push(detail.to_owned());}
            Some((caption.into(),lines))
        },
        "RECIPIENT"=>card("수취인 정보 없음","등록된 수취인 정보가 없습니다.".into()),
        "NAME"=>card("수취인명 누락","수취인명이 입력되어 있지 않습니다.".into()),
        "ADDRESS"=>{
            let address=row.map(|r|text(r,"address").trim());
            if address==Some(""){
                card("배송주소 누락",format!("{owner} 기본주소가 없습니다. 주소 검색에서 입력해 주세요."))
            }else{
                let reason=if title.is_empty()||title=="상세 배송주소가 부족합니다"{
                    "기본주소를 확인하지 못했습니다."
                }else{title};
                let mut lines=vec![reason.to_owned()];
                if let Some(a)=address.filter(|s|!s.is_empty()){lines.push(format!("현재 기본주소: {a}"));}
                lines.push("주소 검색에서 기본주소를 다시 확인해 주세요.".into());
                Some(("기본주소 확인 필요".into(),lines))
            }
        },
        "CONTACT"=>{
            let (caption,description)=if title=="연락처가 없습니다"{
                ("연락처 누락",format!("{owner} 연락처가 입력되어 있지 않습니다."))
            }else if title=="휴대폰 번호가 없습니다."{
                ("휴대폰 번호 누락",format!("{owner} 휴대폰 번호를 확인하지 못했습니다."))
            }else if title=="전화번호가 없습니다."{
                ("전화번호 누락",format!("{owner} 전화번호를 확인하지 못했습니다."))
            }else if title.starts_with("휴대폰 번호가 ")&&title.contains("자리입니다"){
                ("휴대폰 번호 확인 필요",format!("{owner} {title}"))
            }else if title.starts_with("휴대폰 번호의"){
                ("휴대폰 번호 확인 필요",format!("{owner} 휴대폰 번호가 올바른 형식과 일치하지 않습니다."))
            }else if title.starts_with("일반전화 번호의"){
                ("전화번호 확인 필요",format!("{owner} 전화번호가 일반전화 번호 형식 또는 자릿수 기준과 일치하지 않습니다."))
            }else{return None;};
            card(caption,description)
        },
        "CANDIDATE_name"=>card("수취인명 선택 필요","두 개 이상의 수취인명을 인식했으나 어느 이름이 맞는지 판단하지 못했습니다.".into()),
        "CANDIDATE_address"=>card("배송주소 선택 필요",format!("{owner} 배송주소를 두 곳 이상 인식했으나 어느 주소가 맞는지 판단하지 못했습니다.")),
        "CANDIDATE_phone"=>card("전화번호 선택 필요",format!("{owner} 전화번호를 두 개 이상 인식했으나 어느 번호가 맞는지 판단하지 못했습니다.")),
        "CANDIDATE_mobile"=>card("휴대폰 번호 선택 필요",format!("{owner} 휴대폰 번호를 두 개 이상 인식했으나 어느 번호가 맞는지 판단하지 못했습니다.")),
        "ITEM"=>card("상품 정보 누락",format!("{owner} 발송 상품이 등록되어 있지 않습니다.")),
        "MODEL"=>{
            if title=="등록된 상품과 옵션을 확인하세요"{
                return card("상품 및 옵션 연결 오류",format!("{item_subject}의 등록정보 또는 옵션을 확인할 수 없습니다."));
            }
            card("상품 확인 필요",raw.or(term).map(|s|
                format!("{owner} 주문에서 {} 상품명으로 인식했으나 상품을 확정하지 못했습니다.",quoted(s)))
                .unwrap_or_else(||format!("{owner} 주문 상품을 확정하지 못했습니다.")))
        },
        "MODEL_CHOICE"=>card("상품 모델 선택 필요",raw.or(term).map(|s|
            format!("{owner} 주문에서 {} 인식했으나 정확한 상품 모델을 확정하지 못했습니다.",quoted(s)))
            .unwrap_or_else(||format!("{owner} 상품 모델을 확정하지 못했습니다."))),
        "ALIAS_CONFLICT"=>{
            let proof=item.map(|i|&i["reviewConflict"]).unwrap_or(&Value::Null);
            let registrations=proof["registrations"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            let models=proof["models"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            let common_term=registrations.first().map(|r|text(r,"term")).filter(|t|!t.is_empty()&&
                registrations.iter().all(|r|text(r,"term")==*t));
            let mut lines=vec![if models.is_empty()&&registrations.len()>1&&common_term.is_some(){
                format!("{} 상품 별칭으로 인식했으나 여러 곳에서 중복 등록되어 상품을 확정하지 못했습니다.",quoted(common_term.unwrap_or("")))
            }else if !models.is_empty(){
                format!("{} 등록 모델명과 상품 별칭이 서로 다른 상품을 가리켜 상품을 확정하지 못했습니다.",term.map(quoted).unwrap_or_else(||"발주원문에서".into()))
            }else if !registrations.is_empty(){
                "서로 다른 상품의 별칭이 함께 인식되어 상품을 확정하지 못했습니다.".into()
            }else{
                term.map(|s|format!("{} 인식했으나 상품 연결 정보가 충돌하여 상품을 확정하지 못했습니다.",quoted(s)))
                    .unwrap_or_else(||"상품 연결 정보가 충돌하여 상품을 확정하지 못했습니다.".into())
            }];
            if !registrations.is_empty()||!models.is_empty(){
                lines.push(if models.is_empty(){"충돌한 별칭 등록정보".into()}else{"충돌한 등록정보".into()});
                for model in models.iter().filter_map(Value::as_str){lines.push(format!("등록 모델명 : {model}"));}
                for r in registrations{
                    let scope=text(r,"scope");let product=text(r,"product");let alias=text(r,"term");
                    if scope.is_empty()||product.is_empty(){continue;}
                    lines.push(if common_term.is_some(){format!("{scope} : {product}")}
                        else{format!("{scope} ({alias}) : {product}")});
                }
            }else if let Some(i)=item{
                let reason=text(i,"recognitionReason");
                if !reason.is_empty(){lines.push(reason.into());}
                let mut names=i["productCandidates"].as_array().into_iter().flatten()
                    .map(|c|text(c,"label")).filter(|s|!s.is_empty()).collect::<Vec<_>>();
                names.sort_unstable();names.dedup();
                if !names.is_empty(){lines.push(format!("충돌 상품 후보 : {}",names.join(", ")));}
            }
            Some(("상품 별칭 등록 충돌".into(),lines))
        },
        "CATEGORY_CONFLICT"=>{
            let mut lines=vec![raw.or(term).map(|s|format!("{} 상품으로 인식했으나 상품 종류와 모델의 등록정보가 일치하지 않습니다.",quoted(s)))
                .unwrap_or_else(||"발주서에서 인식한 상품 종류와 등록 모델이 일치하지 않습니다.".into())];
            if let Some(i)=item{
                let proof=&i["reviewConflict"];
                let labels=|key:&str|proof[key].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
                let declared=labels("declared");let registered=labels("registered");let model=text(proof,"product");
                if !declared.is_empty(){lines.push(format!("발주서 상품 종류 : {declared}"));}
                if !registered.is_empty(){lines.push(format!("등록 상품 종류 : {registered}"));}
                if !model.is_empty(){lines.push(format!("등록 모델명 : {model}"));}
                if declared.is_empty()||registered.is_empty(){
                    let reason=text(i,"recognitionReason");
                    if !reason.is_empty(){lines.push(reason.into());}
                }
            }
            Some(("상품 종류와 모델 불일치".into(),lines))
        },
        "OPTION"=>{
            let mut lines=vec![format!("{item_subject}의 정확한 색상 또는 옵션을 확정하지 못했습니다.")];
            if let Some(i)=item{
                for reason in i["issues"].as_array().into_iter().flatten().filter_map(Value::as_str)
                    .filter(|s|s.contains("색상")||s.contains("옵션")){
                    if !lines.iter().any(|s|s==reason){lines.push(reason.into());}
                }
            }
            Some(("상품 옵션 확인 필요".into(),lines))
        },
        "MODEL_CONFIRM"=>card("추천 상품 확인 필요",format!("{item_subject}을 추천했습니다.")),
        "QUANTITY_LINK"=>card("상품 수량 분류 필요",format!("{owner} 발주서에 기재된 수량이 어느 상품에 해당하는지 판단하지 못했습니다.")),
        "QUANTITY_MISSING" if text(issue,"resolution")=="PROVISIONALLY_APPROVED"=>
            card("상품 수량 잠정 적용",format!("{item_subject}의 수량을 1개로 잠정 적용했습니다.")),
        "QUANTITY_MISSING"=>card("상품 수량 누락",format!("{item_subject}의 수량을 확정하지 못했습니다.")),
        "QUANTITY_INVALID"=>card("상품 수량 오류",format!("{item_subject}의 수량이 올바르지 않습니다. 주문 수량은 1개 이상이어야 합니다.")),
        "PRICE"=>card("상품 단가 미등록",format!("{item_subject}에 적용할 판매가를 확인하지 못했습니다.")),
        "SALE_STATUS"=>{
            if let Some((model,status))=title.strip_suffix(" — 판매 상태 확인 필요").and_then(|s|s.rsplit_once(" / ")){
                return card(&format!("{status} 상품"),format!("{owner} 주문 상품 '{model}'의 판매 상태가 '{status}'로 등록되어 있습니다."));
            }
            if let Some(model)=title.strip_suffix(" — 상품 연결 확인 필요"){
                return card("상품 등록정보 확인 필요",format!("{owner} 주문 상품 '{model}'의 등록정보를 확인하지 못했습니다."));
            }
            None
        },
        "ORIGIN"=>card("출고지 미확정",format!("{owner} 주문 상품 중 출고지가 지정되지 않은 상품이 있습니다.")),
        "FREIGHT"=>card("운임 미확정",format!("{owner} 배송 운임을 확정하지 못했습니다.")),
        "ACCOUNT"=>card("입금 계좌 확인 필요","안내할 입금 계좌가 등록되지 않았거나 계좌 정보가 부족합니다.".into()),
        "NOTICE"=>card("금액 및 계좌 재안내 필요","이전에 안내한 청구 금액 또는 입금 계좌 정보가 변경되었습니다.".into()),
        "CHARGE_CALCULATION"=>{
            let label=workflow_review_text(issue,detail,recognition);
            let mut parts=label.splitn(2,'\n');
            let caption=parts.next().unwrap_or("청구액 계산 불가").to_owned();
            let mut lines=vec!["청구 금액을 계산하지 못했습니다. 상품 단가, 수량, 운임 및 부가세를 확인해 주세요.".into()];
            if let Some(targets)=parts.next(){if !targets.is_empty(){lines.push(targets.into());}}
            Some((caption,lines))
        },
        "STAGE_BLOCKER"=>{
            let trimmed=detail.trim().trim_end_matches('.');
            let (who,problem)=trimmed.rsplit_once(": ").unwrap_or(("",trimmed));
            if waiting_payment_amount(trimmed){
                return card("입금 확인 필요",format!("{trimmed} — 아직 입금 확인되지 않은 금액입니다."));
            }
            if trimmed.ends_with(" 입금 청구액 확인 필요")||problem=="입금 청구액 확인 필요"{
                return card("입금 청구액 확인 필요",format!("{trimmed} — 청구 금액과 기존 입금 내역을 확인해 주세요."));
            }
            let subject=if who.is_empty(){"해당 배송 건".to_owned()}else{format!("{who}님 배송 건")};
            match problem{
                "운임 적용 필요"=>card("운임 적용 필요",format!("{subject}의 운임 적용 단계가 완료되지 않았습니다.")),
                "계좌 안내 완료 필요"=>card("계좌 안내 필요",format!("{subject}의 입금 계좌 안내 단계가 완료되지 않았습니다.")),
                "청구액 미확정"=>card("청구액 미확정",format!("{subject}의 청구액을 확정하지 못했습니다.")),
                "입금 부족"|"입금액이 부족합니다"=>card("입금 부족",format!("{subject}의 입금액이 청구액보다 부족합니다.")),
                "퀵 배송 운임을 직접 입력하세요"=>card("퀵 배송 운임 미입력",format!("{subject}의 퀵 배송 운임이 입력되지 않았습니다.")),
                "판매금액 / 운임 미확정"=>card("판매금액 및 운임 미확정",format!("{subject}의 판매금액 또는 운임을 확정하지 못했습니다.")),
                _=>None,
            }
        },
        _=>None,
    }
}

// Shared UI projection for confirmed orders. Never change the native issue
// object or its original detail used by error deduplication.
pub(crate) fn workflow_review_text(issue:&Value,label:&str,recognition:&Value)->String{
    if text(issue,"kind")=="CHARGE_CALCULATION"{
        let targets=issue["calculationTargets"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        if targets.is_empty(){
            return format!("청구액 계산 불가\n{label}");
        }
        let names=targets.iter().map(|target|{
            let name=text(target,"name");
            if name.is_empty(){"수취인 미지정"}else{name}
        }).collect::<Vec<_>>().join(", ");
        return format!("청구액 계산 불가 (배송 {}건)\n{names}",targets.len());
    }
    if text(issue,"resolution")=="USER_APPROVED"||text(issue,"severity")=="INFO"{
        return label.to_owned();
    }
    if let Some(caption)=unidentified_product_caption(issue,recognition){return caption;}
    let old=text(issue,"title");
    let caption=review_caption(issue,recognition);
    if old.is_empty(){return label.to_owned();}
    if label==old{return caption.into_owned();}
    if let Some(prefix)=label.strip_suffix(old){
        if prefix.ends_with(" / ")||prefix.ends_with(": "){
            return format!("{prefix}{caption}");
        }
    }
    // Item details often contain recipient/product only, not the actual
    // issue title. Keep the evidence and make the reason visible as well.
    if !text(issue,"itemId").is_empty()&&!old.is_empty()&&!label.contains(caption.as_ref()){
        return format!("{label} — {caption}");
    }
    label.to_owned()
}
pub(crate) fn issue_instruction(issue:&Value)->Option<&'static str>{
    if text(issue,"severity")=="INFO"{return None;}
    let kind=text(issue,"kind");
    if kind=="CHARGE_CALCULATION"{
        return Some("해당 배송 건의 상품 단가, 수량, 운임 및 부가세를 확인하세요. 입금 확인 단계에서는 기존 입금 내역도 확인하세요.");
    }
    if kind=="STAGE_BLOCKER"{
        let detail=text(issue,"detail").trim().trim_end_matches('.');
        let problem=detail.rsplit_once(": ").map(|(_,problem)|problem).unwrap_or(detail);
        // The native stage engine aggregates the outstanding balance by
        // dealer, not recipient. Preserve the exact dealer and amount.
        if detail.ends_with(" 입금 청구액 확인 필요")||problem=="입금 청구액 확인 필요"{
            return Some("청구 금액과 기존 입금 내역을 확인한 뒤 입금 확인 단계를 진행하세요.");
        }
        if waiting_payment_amount(detail){
            return Some("거래처의 미입금 금액입니다. 입금액을 확인한 뒤 입금 확인 단계를 진행하세요.");
        }
        return match problem{
            "청구액 미확정"=>Some("품목 단가, 수량 및 운임을 확인하여 청구액을 확정하세요."),
            "운임 적용 필요"=>Some("배송 운임을 확인하고 운임 적용 단계를 완료하세요."),
            "계좌 안내 완료 필요"=>Some("입금 계좌와 청구액을 확인하고 계좌 안내 단계를 완료하세요."),
            "입금 부족"|"입금액이 부족합니다"=>Some("청구액과 입금액을 대조하고 부족한 금액의 입금을 확인하세요."),
            _=>None,
        };
    }
    if kind=="ADDRESS"&&issue["canApproveCurrent"]!=true{
        return Some("배송주소를 확인하고 입력 또는 수정하세요.");
    }
    if kind=="SALE_STATUS"&&issue["canApproveCurrent"]==true{
        return Some("상품 관리에서 판매 상태를 확인하세요. 현재 상품을 사용해도 된다면 현재 정보 승인으로 처리하세요.");
    }
    review_instruction(kind)
}

// Workflow presentation projection; no mutations or second business engine.
use crate::workflow_board::{GroupRow,ShipmentRow,workflow_issue_label};
use std::collections::HashSet;
fn rows(value:&Value)->&[Value]{value.as_array().map(Vec::as_slice).unwrap_or(&[])}
fn field<'a>(value:&'a Value,key:&str)->&'a Value{value.get(key).unwrap_or(&Value::Null)}

// Presentation-only grouping of the two native calculation-failure labels.
fn calculation_failure_label(label:&str)->bool{
    let label=label.trim().trim_end_matches('.');
    label=="청구액 미확정"||label.ends_with(": 청구액 미확정")||
        label=="입금 청구액 확인 필요"||label.ends_with(" 입금 청구액 확인 필요")
}
fn calculation_failure_is_covered(native:&Value,shipments:&[ShipmentRow],issues:&[Value])->bool{
    // Only suppress the generic card if every missing native total is
    // explained by a concrete actionable issue on that exact delivery.
    // Missing projection data, VAT/overflow failures and unknown causes
    // must keep the generic calculation card.
    if shipments.is_empty(){return false;}
    let mut missing=false;
    for ship in shipments{
        let Some(projected)=rows(field(native,"shipments")).iter()
            .find(|p|text(p,"shipmentId")==ship.id)else{return false;};
        let totals=field(projected,"totals");
        if field(totals,"total").as_i64().is_some(){continue;}
        if totals.get("total")!=Some(&Value::Null){return false;}
        missing=true;
        let subtotal_missing=totals.get("subtotal")==Some(&Value::Null);
        let shipping_missing=totals.get("shipping")==Some(&Value::Null);
        if !subtotal_missing&&!shipping_missing{return false;}
        let has=|kinds:&[&str]|issues.iter().any(|i|
            text(i,"severity")=="ACTION"&&text(i,"orderId")==ship.order_id&&
            text(i,"recipientId")==ship.recipient_id&&kinds.contains(&text(i,"kind")));
        if subtotal_missing&&!has(&["PRICE","ITEM","MODEL","MODEL_CHOICE","QUANTITY_INVALID","QUANTITY_MISSING","QUANTITY_LINK","ALIAS_CONFLICT","CATEGORY_CONFLICT"]){return false;}
        if shipping_missing&&!has(&["FREIGHT","ORIGIN"]){return false;}
        if totals.get("subtotal").is_none()||totals.get("shipping").is_none(){return false;}
    }
    missing
}
/// Keep native issue identity, severity and recipient routing. Stage blockers
/// are a second projection of the same validation, not additional cards.
pub(crate) fn workflow_review_entries(native:&Value,shipments:&[ShipmentRow])->Vec<Value>{
    let mut issues:Vec<Value>=Vec::new();
    let mut represented=HashSet::new();
    let mut ids=HashSet::new();
    for issue in rows(field(native,"issues")){
        let Some(label)=workflow_issue_label(issue) else{continue};
        let id=text(issue,"issueId");
        if !id.is_empty()&&!ids.insert(id.to_owned()){continue;}
        represented.insert(review_message_key(&label));
        let title=text(issue,"title");
        if !title.is_empty()&&text(issue,"severity")=="ACTION"{
            let rid=text(issue,"recipientId");
            let recipient=if rid.is_empty(){shipments.first()}else{
                shipments.iter().find(|s|s.recipient_id==rid &&
                    (text(issue,"orderId").is_empty()||s.order_id==text(issue,"orderId")))
            };
            if let Some(s)=recipient{
                let name=if s.recipient_name.is_empty(){"수취인"}else{&s.recipient_name};
                // A bare name is not an identity. Keep the original structured
                // cards, and only match recipient-scoped string aliases if
                // the name maps to exactly one recipient in this group.
                if rid.is_empty()||shipments.iter().filter(|row|
                    row.recipient_name==s.recipient_name).all(|row|
                    row.order_id==s.order_id&&row.recipient_id==s.recipient_id){
                    represented.insert(review_message_key(&format!("{name}: {title}")));
                }
            }
        }
        issues.push(issue.clone());
    }
    let mut calculation=Vec::new();
    for label in rows(field(native,"nextStageBlockers")).iter().filter_map(workflow_issue_label){
        if represented.insert(review_message_key(&label)){
            if calculation_failure_label(&label){calculation.push(label);}
            else{issues.push(json!({"detail":label,"severity":"ACTION","kind":"STAGE_BLOCKER"}));}
        }
    }
    if !calculation.is_empty(){
        if calculation_failure_is_covered(native,shipments,&issues){
            // Preserve aliases for extra-message deduplication without
            // altering native blockers or creating a second visible card.
            if let Some(issue)=issues.iter_mut().find(|i|text(i,"severity")=="ACTION"&&
                ["PRICE","ITEM","MODEL","MODEL_CHOICE","QUANTITY_INVALID","QUANTITY_MISSING",
                 "QUANTITY_LINK","ALIAS_CONFLICT","CATEGORY_CONFLICT","FREIGHT","ORIGIN"]
                .contains(&text(i,"kind"))){
                issue["reviewCoveredMessages"]=json!(calculation);
            }
        }else{
            let projected=rows(field(native,"shipments"));
            let targets=shipments.iter().filter(|ship|projected.iter().any(|p|
                text(p,"shipmentId")==ship.id&&field(field(p,"totals"),"total").is_null()))
                .map(|ship|json!({"shipmentId":ship.id,"orderId":ship.order_id,
                    "recipientId":ship.recipient_id,"name":ship.recipient_name})).collect::<Vec<_>>();
            issues.push(json!({"detail":calculation[0],"title":"청구액 계산 불가",
                "severity":"ACTION","kind":"CHARGE_CALCULATION",
                "reviewCoveredMessages":calculation,"calculationTargets":targets}));
        }
    }
    issues
}

/// Presentation-only equality for the native detail and legacy blocker
/// wording. Keep the recipient prefix; different recipients are not duplicates.
fn review_message_key(message:&str)->String{
    message.trim().trim_end_matches('.').trim_end()
        .replace(" / ",": ")
}
/// The structured issue card owns its action and severity. Additional string
/// errors from mutations and automatic message generation must not repeat it.
/// Do not alter stored errors, refresh admission or native validation.
pub(crate) fn workflow_review_extra_messages(group:&GroupRow,workflow_error:Option<&str>)->Vec<String>{
    let mut represented=HashSet::new();
    for issue in &group.issues{
        for label in rows(field(issue,"reviewCoveredMessages")).iter().filter_map(Value::as_str){
            represented.insert(review_message_key(label));
        }
        if let Some(label)=workflow_issue_label(issue){
            represented.insert(review_message_key(&label));
        }
        let title=text(issue,"title");
        if title.is_empty(){continue;}
        if text(issue,"recipientId").is_empty(){
            represented.insert(review_message_key(title));
            // Native stage messages prefix group-wide actions with its first
            // shipment name. Match that exact projection, not arbitrary names.
            if let Some(ship)=group.shipments.first(){
                let name=if ship.recipient_name.is_empty(){"수취인"}else{&ship.recipient_name};
                represented.insert(review_message_key(&format!("{name}: {title}")));
            }
            continue;
        }
        if let Some(ship)=group.shipments.iter().find(|s|
            s.recipient_id==text(issue,"recipientId") &&
            (text(issue,"orderId").is_empty() || s.order_id==text(issue,"orderId"))
        ){
            let name=if ship.recipient_name.is_empty(){"수취인"}else{&ship.recipient_name};
            represented.insert(review_message_key(&format!("{name}: {title}")));
        }
    }
    let mut extra=Vec::new();
    for raw in [workflow_error,group.automatic_error.as_deref()].into_iter().flatten(){
        let remaining=raw.lines().filter(|line|!line.trim().is_empty())
            .filter(|line|represented.insert(review_message_key(line)))
            .collect::<Vec<_>>();
        if !remaining.is_empty(){extra.push(remaining.join("\n"));}
    }
    extra
}


#[cfg(test)]
mod shared_review_notice_policy_tests{
    use super::*;
    #[test]
    fn address_card_preserves_the_rule_reason_and_next_step(){
        let recognition=json!({"recipients":[{"id":"r","address":"경기 가상시 가상로 32"}]});
        let reason="기본주소 형식은 맞지만 이전 분석에서 주소를 확인하지 못했습니다.";
        let issue=json!({"kind":"ADDRESS","recipientId":"r","title":reason});
        let (caption,lines)=review_card_message(&issue,&recognition).unwrap();
        assert_eq!(caption,"기본주소 확인 필요");
        assert_eq!(lines[0],reason);
        assert!(lines[1].contains("가상로 32"));
        assert!(lines[2].contains("주소 검색"));
        assert!(!lines.iter().any(|line|line.contains("상세주소")));
    }
    #[test]
    fn confirmed_and_reception_use_same_money_and_input_captions(){
        let recognition=json!({"recipients":[{"id":"r","name":"","address":"",
            "items":[{"id":"i"}]}]});
        for (kind,field,caption,edit_caption) in [
            ("PRICE","unitPrice","단가 입력","단가 입력"),
            ("QUANTITY_MISSING","quantity","수량 입력","수량 수정"),
            ("ADDRESS","address","배송주소 입력","배송주소 수정"),
            ("NAME","name","수취인명 입력","수취인명 수정")]{
            let issue=json!({"kind":kind,"severity":"ACTION","recipientId":"r",
                "itemId":if matches!(kind,"PRICE"|"QUANTITY_MISSING"){"i"}else{""}});
            assert_eq!(confirmed_input_field(&issue),Some(field));
            assert_eq!(navigation_caption(&issue,&recognition),Some(caption));
            assert_eq!(input_action_caption(field),edit_caption);
        }
        // Freight editing is routed by the confirmed shipment's dedicated
        // freight controls, not a generic reception navigation action.
        assert_eq!(navigation_caption(&json!({"kind":"FREIGHT","recipientId":"r"}),&recognition),None);
        assert_eq!(FREIGHT_ACTION,"운임 입력");
        assert_eq!(navigation_caption(&json!({"kind":"CLIENT_MATCH_ERROR"}),&recognition),Some("거래처 선택"));
        assert!(confirmed_input_field(&json!({"kind":"PRICE","severity":"INFO"})).is_none());
        assert!(!confirmed_product_action(&json!({"kind":"MODEL","severity":"INFO"})));
        assert!(confirmed_product_action(&json!({"kind":"MODEL","severity":"ACTION"})));
        assert!(!confirmed_product_action(&json!({"kind":"CHARGE_CALCULATION","severity":"ACTION"})));
    }
}
