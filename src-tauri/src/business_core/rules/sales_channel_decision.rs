//! Reception attribution shared by the workflow and receipt boundary.
use serde_json::{json,Value};
use super::catalog_membership::registered_product;
#[path="sales_channel_platform.rs"]
mod platform;
use platform::sales_channel_platform_key;

fn field<'a>(value:&'a Value,key:&str)->&'a Value{value.get(key).unwrap_or(&Value::Null)}
fn str_field<'a>(value:&'a Value,key:&str)->&'a str{field(value,key).as_str().unwrap_or("")}
fn rows(value:&Value)->&[Value]{value.as_array().map(Vec::as_slice).unwrap_or(&[])}
fn flag(value:&Value,key:&str)->bool{field(value,key).as_bool()==Some(true)}
fn has_value(value:&Value)->bool{!value.is_null()}

/// A stored v2 row is never a legacy AUTO candidate, even when inactive.
pub(super) fn selected_current_channel<'a>(state:&'a Value,order:&Value)->Option<&'a Value>{
    let id=str_field(order,"salesChannelId");
    rows(&state["settings"]["salesChannels"]).iter().find(|c|
        !id.is_empty()&&str_field(c,"id")==id&&
        c["policy"]["version"].as_u64()==Some(super::sales_channel_policy::CURRENT_VERSION))
}

/// Resolve only the selected v2 draft policy. The existing attribution
/// decision owns identity validation; failed selections must not reprice
/// under unrelated legacy defaults.
pub(super) fn current_reception_policy(state:&Value,order:&Value,client:&Value)
    ->Result<Option<super::sales_channel_policy::CurrentSalesChannelPolicy>,String>{
    let Some(channel)=selected_current_channel(state,order)else{return Ok(None);};
    if reception_sales_channel_decision(state,order,client)["status"]!="MANUAL"{
        return Err("사용 중인 판매 경로와 연결 사업자를 확인하세요.".into());
    }
    match super::sales_channel_policy::read_channel_policy(channel)?{
        Some(super::sales_channel_policy::ChannelPolicy::Current(policy))=>Ok(Some(policy)),
        _=>Err("판매 경로 정책을 확인하세요.".into()),
    }
}

/// Whole-reception attribution; payment accounts and supplier origins
/// are not evidence of the seller. Unresolved legacy drafts remain editable.
pub fn reception_sales_channel_decision(state:&Value,order:&Value,client:&Value)->Value{
    let retail=super::direct_shipment_policy::enabled(order);
    if (!retail&&!matches!(str_field(order,"orderType"),"AGENCY"|"DEALER")) || has_value(field(order,"confirmedAt"))
        ||flag(order,"pricesLocked"){return Value::Null;}
    use std::collections::{BTreeMap,BTreeSet,HashMap};
    let settings=field(state,"settings");
    // A state-free recognition preview is not an authoritative registry.
    if !settings.is_object(){return Value::Null;}
    let businesses=rows(field(settings,"businessProfiles")).iter()
        .filter(|b|field(b,"active")!=false)
        .map(|b|str_field(b,"id")).collect::<BTreeSet<_>>();
    let channels=rows(field(settings,"salesChannels"));
    let is_current=|channel:&Value|channel["policy"]["version"].as_u64()==
        Some(super::sales_channel_policy::CURRENT_VERSION);
    let auto=str_field(order,"salesChannelSelection")=="AUTO";
    let selected_id=str_field(order,"salesChannelId");
    let explicit_business=if auto{""}else{str_field(order,"businessId")};
    // The current contract is an explicit identity, not a product
    // eligibility rule. Never let a staged or invalid v2 row enter the
    // old platform/membership fallback. Activation remains blocked by
    // the authoritative settings transition until SC-09 is connected.
    if let Some(channel)=selected_current_channel(state,order){
        let business=str_field(channel,"businessId");
        let valid=!auto&&channel["active"]==true&&!business.is_empty()&&businesses.contains(business)&&
            (explicit_business.is_empty()||explicit_business==business)&&
            !sales_channel_platform_key(channel).is_empty()&&
            matches!(super::sales_channel_policy::read_channel_policy(channel),
                Ok(Some(super::sales_channel_policy::ChannelPolicy::Current(_))));
        return if valid{
            json!({"status":"MANUAL","salesChannelId":selected_id,"businessId":business,
                "candidates":[{"salesChannelId":selected_id,"businessId":business}],"missingProductIds":[]})
        }else{json!({"status":"INVALID_SELECTION","candidates":[],"missingProductIds":[]})};
    }
    let channels=channels.iter()
        .filter(|c|{
            if is_current(c){return false;}
            let platform=sales_channel_platform_key(c);
            if retail{!platform.is_empty()&&platform!="b2b"}else{platform=="b2b"}
        })
        .collect::<Vec<_>>();
    let eligible=channels.into_iter().filter(|c|field(c,"active")!=false
        &&!str_field(c,"id").is_empty()&&!str_field(c,"businessId").is_empty()
        &&businesses.contains(str_field(c,"businessId")))
        .map(|c|(str_field(c,"id"),str_field(c,"businessId")))
        .collect::<BTreeMap<_,_>>();
    let explicit_channel=if auto{""}else{selected_id};
    if retail{
        // Retail attribution is independent of product channel membership.
        // A choice identifies both the channel and its registered business.
        let candidates=eligible.iter().map(|(id,business)|
            json!({"salesChannelId":id,"businessId":business})).collect::<Vec<_>>();
        let mut result=json!({"status":if eligible.is_empty(){"NO_CHANNEL"}else{"AMBIGUOUS"},
            "candidates":candidates,"missingProductIds":[]});
        if eligible.is_empty(){return result;}
        let selected=if !explicit_channel.is_empty(){
            if let Some(business)=eligible.get(explicit_channel).filter(|business|
                explicit_business.is_empty()||**business==explicit_business){
                Some(("MANUAL",explicit_channel,*business))
            }else{
                result["status"]=json!("INVALID_SELECTION");return result;
            }
        }else if eligible.len()==1{
            eligible.iter().next().map(|(id,business)|("AUTO",*id,*business))
        }else{None};
        if let Some((status,id,business))=selected{
            result["status"]=json!(status);
            result["salesChannelId"]=json!(id);
            result["businessId"]=json!(business);
        }
        return result;
    }
    let mut used=BTreeSet::new();
    let mut incomplete=false;
    for recipient in rows(field(order,"recipients")){
        for item in rows(field(recipient,"items")){
            let id=str_field(item,"productId");
            if id.is_empty(){
                if !str_field(item,"name").trim().is_empty() || has_value(field(item,"variantId")){
                    incomplete=true;
                }
            }else{used.insert(id);}
        }
    }
    let products=rows(field(state,"products")).iter()
        .filter(|p|used.contains(str_field(p,"id"))&&registered_product(p))
        .map(|p|(str_field(p,"id"),p)).collect::<HashMap<_,_>>();
    let mut common=eligible.keys().copied().collect::<BTreeSet<_>>();
    let mut missing=Vec::new();
    for id in &used{
        let Some(product)=products.get(id)else{incomplete=true;continue;};
        let links=rows(field(product,"salesChannelIds")).iter()
            .filter_map(Value::as_str).filter(|id|eligible.contains_key(id))
            .collect::<BTreeSet<_>>();
        if links.is_empty(){missing.push(*id);}
        common.retain(|id|links.contains(id));
    }
    let candidate_rows=|ids:&BTreeSet<&str>|ids.iter().map(|id|
        json!({"salesChannelId":id,"businessId":eligible[*id]})).collect::<Vec<_>>();
    let status=if used.is_empty()||incomplete{"INCOMPLETE"}
        else if eligible.is_empty(){"NO_CHANNEL"}
        else if !missing.is_empty(){"UNREGISTERED"}
        else if common.is_empty(){"NO_COMMON_CHANNEL"}
        else{"AMBIGUOUS"};
    let mut decision=json!({"status":status,"candidates":candidate_rows(&common),"missingProductIds":missing});
    if status!="AMBIGUOUS"{return decision;}
    if !explicit_channel.is_empty(){
        if common.contains(explicit_channel) && (explicit_business.is_empty()
            ||eligible[explicit_channel]==explicit_business){
            decision["status"]=json!("MANUAL");
            decision["salesChannelId"]=json!(explicit_channel);
            decision["businessId"]=json!(eligible[explicit_channel]);
            // Resolved decisions have one canonical candidate even when
            // the first pass narrowed by an explicit business only.
            decision["candidates"]=json!([{"salesChannelId":explicit_channel,
                "businessId":eligible[explicit_channel]}]);
        }else{decision["status"]=json!("INVALID_SELECTION");}
        return decision;
    }
    if !explicit_business.is_empty(){
        common.retain(|id|eligible[*id]==explicit_business);
        if common.is_empty(){decision["status"]=json!("INVALID_SELECTION");return decision;}
    }else if common.len()>1{
        let preferred=str_field(client,"defaultBusinessId");
        let preferred_ids=common.iter().copied().filter(|id|eligible[*id]==preferred)
            .collect::<BTreeSet<_>>();
        if !preferred_ids.is_empty(){common=preferred_ids;}
    }
    decision["candidates"]=json!(candidate_rows(&common));
    if common.len()==1{
        if let Some(id)=common.iter().next().copied(){
            decision["status"]=json!(if explicit_business.is_empty(){"AUTO"}else{"MANUAL"});
            decision["salesChannelId"]=json!(id);
            decision["businessId"]=json!(eligible[id]);
        }
    }
    decision
}

#[cfg(test)]
mod current_channel_tests{
    use super::*;
    #[test]
    fn explicit_current_identity_is_independent_of_platform_and_product_membership(){
        // Synthetic activation exercises identity only; settings still
        // disallows actual v2 activation until the execution consumers exist.
        let mut state=json!({"settings":{"businessProfiles":[{"id":"b","active":true}],
            "salesChannels":[{"id":"chosen","businessId":"b","platform":"오프라인","active":true,
                "policy":{"version":2,"transactionType":"B2B","fulfillmentMethod":"PICKUP",
                    "pricing":"CLIENT_TIER","sender":null,"freight":null,"vat":{"enabled":false,"rateBps":1000}}}]},
            "products":[{"id":"p1","salesChannelIds":["other"]},{"id":"p2","salesChannelIds":[]}]});
        let mut order=json!({"orderType":"AGENCY","salesChannelId":"chosen","recipients":[{"items":[
            {"productId":"p1"},{"productId":"p2"},{"name":"미등록 상품"}]}]});
        let client=json!({"defaultBusinessId":"other"});
        let decision=reception_sales_channel_decision(&state,&order,&client);
        assert_eq!(decision["status"],"MANUAL");
        assert_eq!(decision["salesChannelId"],"chosen");
        assert_eq!(decision["businessId"],"b");
        order["businessId"]=json!("other");
        assert_eq!(reception_sales_channel_decision(&state,&order,&client)["status"],"INVALID_SELECTION");
        order.as_object_mut().unwrap().remove("businessId");
        order["salesChannelSelection"]=json!("AUTO");
        assert_eq!(reception_sales_channel_decision(&state,&order,&client)["status"],"INVALID_SELECTION");
        order.as_object_mut().unwrap().remove("salesChannelSelection");
        state["settings"]["salesChannels"][0]["active"]=json!(false);
        assert_eq!(reception_sales_channel_decision(&state,&order,&client)["status"],"INVALID_SELECTION");
        state["settings"]["salesChannels"][0]["active"]=json!(true);
        state["settings"]["salesChannels"][0]["policy"]["fulfillmentMethod"]=json!("UNKNOWN");
        assert_eq!(reception_sales_channel_decision(&state,&order,&client)["status"],"INVALID_SELECTION");
        order.as_object_mut().unwrap().remove("salesChannelId");
        assert_ne!(reception_sales_channel_decision(&state,&order,&client)["status"],"AUTO");
    }
}
