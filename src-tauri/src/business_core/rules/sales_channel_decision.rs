//! Pure B2B attribution shared by the workflow and receipt boundary.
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
    let channels=rows(field(settings,"salesChannels")).iter()
        .filter(|c|{
            let platform=sales_channel_platform_key(c);
            if retail{!platform.is_empty()&&platform!="b2b"}else{platform=="b2b"}
        })
        .collect::<Vec<_>>();
    let eligible=channels.into_iter().filter(|c|field(c,"active")!=false
        &&!str_field(c,"id").is_empty()&&!str_field(c,"businessId").is_empty()
        &&businesses.contains(str_field(c,"businessId")))
        .map(|c|(str_field(c,"id"),str_field(c,"businessId")))
        .collect::<BTreeMap<_,_>>();
    let auto=str_field(order,"salesChannelSelection")=="AUTO";
    let explicit_channel=if auto{""}else{str_field(order,"salesChannelId")};
    let explicit_business=if auto{""}else{str_field(order,"businessId")};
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
