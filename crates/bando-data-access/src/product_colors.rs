//! One-time migration of the legacy "색상 미표기" catalog placeholder.
//! It is not a sellable option or a real color. Preserve all product,
//! variant, order, price and historical identifiers. Only current product
//! color fields are normalized; archived order and audit evidence is immutable.
use rusqlite::Connection;
use serde_json::{json,Value};
use std::path::Path;

#[cfg(test)]
const LEGACY:&str="색상 미표기";
const NO_COLOR:&str="";
fn placeholder(value:&Value)->bool {
    matches!(value.as_str().map(str::trim),Some("단일"|"색상 미표기"|"색상미표기"))
}

// Clear only obsolete color values. Option text and actual recorded colors
// are independent evidence and must not be used to invent a replacement.
fn normalize_product(product:&mut Value)->usize{
    let mut changed=0;
    if placeholder(&product["defaultColor"]){
        product["defaultColor"]=json!(NO_COLOR);
        changed+=1;
    }
    if let Some(variants)=product.get_mut("variants").and_then(Value::as_array_mut){
        for variant in variants{
            if placeholder(&variant["color"]){
                variant["color"]=json!(NO_COLOR);
                changed+=1;
            }
        }
    }
    changed
}
/// Read-only guard for a transaction whose core tables must remain unchanged.
pub(crate) fn needs_normalization(state:&Value)->Result<bool,String>{
    let products=state["products"].as_array().ok_or("상품 색상 정리 대상 목록이 없습니다.")?;
    Ok(products.iter().any(|p|placeholder(&p["defaultColor"]) ||
        p["variants"].as_array().is_some_and(|vs|
            vs.iter().any(|v|placeholder(&v["color"])))))
}

pub fn normalize_products(state:&mut Value)->Result<usize,String>{
    let products=state.get_mut("products").and_then(Value::as_array_mut)
        .ok_or("상품 색상 정리 대상 목록이 없습니다.")?;
    Ok(products.iter_mut().map(normalize_product).sum())
}

// Reviewed corrections to the original official collection. This is a finite
// data migration, not a generic substring rule for future/custom products.
// (product ID, variant ID, site option ID, color, before, after, required name)
const OPTION_CORRECTIONS:&[(&str,&str,&str,&str,&str,&str,&str)]=&[
    ("sku:bando-site-351:bando-351-P00000NN000B","bando-351-P00000NN000B","P00000NN000B","클리어","BD707A (클리어)","","BD 707A / 클리어 / 아크릴 보면대"),
    ("sku:bando-site-351:bando-351-P00000NN000C","bando-351-P00000NN000C","P00000NN000C","프로스트","BD707A1(프로스트)","","BD 707A1 / 프로스트 / 아크릴 보면대"),
    ("sku:bando-site-348:bando-348-P00000NK000B","bando-348-P00000NK000B","P00000NK000B","클리어","BD777A(클리어)","","BD 777A / 클리어 / 아크릴 보면대"),
    ("sku:bando-site-348:bando-348-P00000NK000C","bando-348-P00000NK000C","P00000NK000C","프로스트","BD777A1(프로스트)","","BD 777A1 / 프로스트 / 아크릴 보면대"),
    ("sku:bando-site-347:bando-347-P00000NJ000B","bando-347-P00000NJ000B","P00000NJ000B","클리어","BD705A (클리어)","","BD 705A / 클리어 / 아크릴 보면대"),
    ("sku:bando-site-347:bando-347-P00000NJ000C","bando-347-P00000NJ000C","P00000NJ000C","프로스트","BD705A1(프로스트)","","BD 705A1 / 프로스트 / 아크릴 보면대"),
    ("sku:bando-site-346:bando-346-P00000NI000B","bando-346-P00000NI000B","P00000NI000B","투명","BD MusicTrayA4 투명아크릴","","BD MusicTrayA4 / 투명 / 아크릴 뮤직트레이"),
    ("sku:bando-site-346:bando-346-P00000NI000C","bando-346-P00000NI000C","P00000NI000C","불투명","BD MusicTrayA9 불투명아크릴","","BD MusicTrayA9 / 불투명 / 아크릴 뮤직트레이"),
    ("sku:bando-site-343:bando-343-P00000NF000B","bando-343-P00000NF000B","P00000NF000B","Black","BD708A5 Black","","BD 708A5 / 블랙 / 불투명 아크릴 악보대"),
    ("sku:bando-site-343:bando-343-P00000NF000C","bando-343-P00000NF000C","P00000NF000C","White","BD708A6 White","","BD 708A6 / 화이트 / 불투명 아크릴 악보대"),
    ("sku:bando-site-343:bando-343-P00000NF000D","bando-343-P00000NF000D","P00000NF000D","Brown","BD708A7 Brown","","BD 708A7 / 브라운 / 불투명 아크릴 악보대"),
    ("sku:bando-site-343:bando-343-P00000NF000E","bando-343-P00000NF000E","P00000NF000E","Gray","BD708A8 Gray","","BD 708A8 / 그레이 / 불투명 아크릴 악보대"),
    ("sku:bando-site-342:bando-342-P00000NE000B","bando-342-P00000NE000B","P00000NE000B","Black","BD708A Black","","BD 708A / 블랙 / 투명 아크릴 보면대"),
    ("sku:bando-site-342:bando-342-P00000NE000C","bando-342-P00000NE000C","P00000NE000C","White","BD708A1 White","","BD 708A1 / 화이트 / 투명 아크릴 보면대"),
    ("sku:bando-site-342:bando-342-P00000NE000D","bando-342-P00000NE000D","P00000NE000D","Brown","BD708A2 Brown","","BD 708A2 / 브라운 / 투명 아크릴 보면대"),
    ("sku:bando-site-342:bando-342-P00000NE000E","bando-342-P00000NE000E","P00000NE000E","Gray","BD708A3 Gray","","BD 708A3 / 그레이 / 투명 아크릴 보면대"),
    ("sku:bando-site-266:bando-266-P00000KF000B","bando-266-P00000KF000B","P00000KF000B","Chrome","크롬","",""),
    ("sku:bando-site-266:bando-266-P00000KF000C","bando-266-P00000KF000C","P00000KF000C","Black","블랙","",""),
    ("sku:bando-site-237:bando-237-P00000JC000H","bando-237-P00000JC000H","P00000JC000H","다크 그린","다크 그린","",""),
    ("sku:bando-site-237:bando-237-P00000JC000I","bando-237-P00000JC000I","P00000JC000I","와인","와인","",""),
    ("sku:bando-site-237:bando-237-P00000JC000J","bando-237-P00000JC000J","P00000JC000J","Gray","그레이","",""),
    ("sku:bando-site-76:bando-76-P00000CX000B","bando-76-P00000CX000B","P00000CX000B","Chrome","Chrome","",""),
    ("sku:bando-site-76:bando-76-P00000CX000C","bando-76-P00000CX000C","P00000CX000C","Black","Black","",""),
    ("sku:bando-site-75:bando-75-P00000CW000C","bando-75-P00000CW000C","P00000CW000C","Chrome","25cm 크롬","25cm",""),
    ("sku:bando-site-75:bando-75-P00000CW000D","bando-75-P00000CW000D","P00000CW000D","Chrome","35cm크롬","35cm",""),
    ("sku:bando-site-75:bando-75-P00000CW000E","bando-75-P00000CW000E","P00000CW000E","Chrome","43cm 크롬","43cm",""),
    ("sku:bando-site-75:bando-75-P00000CW000F","bando-75-P00000CW000F","P00000CW000F","Chrome","60cm 크롬","60cm",""),
    ("sku:bando-site-75:bando-75-P00000CW000G","bando-75-P00000CW000G","P00000CW000G","Black","35cm 검정","35cm",""),
    ("sku:bando-site-75:bando-75-P00000CW000H","bando-75-P00000CW000H","P00000CW000H","Black","43cm 검정","43cm",""),
    ("sku:bando-site-75:bando-75-P00000CW000I","bando-75-P00000CW000I","P00000CW000I","Black","60cm 검정","60cm",""),
    ("sku:bando-site-299:bando-299-P00000LM000A","bando-299-P00000LM000A","P00000LM000A","Black","블랙","",""),
    ("sku:bando-site-299:bando-299-P00000LM000B","bando-299-P00000LM000B","P00000LM000B","Silver","실버","",""),
    ("sku:bando-site-217:bando-217-P00000II000C","bando-217-P00000II000C","P00000II000C","Chrome","25cm 크롬","25cm",""),
    ("sku:bando-site-217:bando-217-P00000II000D","bando-217-P00000II000D","P00000II000D","Chrome","35cm 크롬","35cm",""),
    ("sku:bando-site-217:bando-217-P00000II000E","bando-217-P00000II000E","P00000II000E","Chrome","43cm 크롬","43cm",""),
    ("sku:bando-site-217:bando-217-P00000II000F","bando-217-P00000II000F","P00000II000F","Chrome","60cm 크롬","60cm",""),
    ("sku:bando-site-217:bando-217-P00000II000G","bando-217-P00000II000G","P00000II000G","Black","35cm 검정","35cm",""),
    ("sku:bando-site-217:bando-217-P00000II000H","bando-217-P00000II000H","P00000II000H","Black","43cm 검정","43cm",""),
    ("sku:bando-site-217:bando-217-P00000II000I","bando-217-P00000II000I","P00000II000I","Black","60cm 검정","60cm",""),
    ("sku:bando-site-244:bando-244-P00000JJ000B","bando-244-P00000JJ000B","P00000JJ000B","Chrome","크롬 25cm 2개","25cm 2개",""),
    ("sku:bando-site-244:bando-244-P00000JJ000C","bando-244-P00000JJ000C","P00000JJ000C","Chrome","크롬 35cm 2개","35cm 2개",""),
    ("sku:bando-site-244:bando-244-P00000JJ000D","bando-244-P00000JJ000D","P00000JJ000D","Black","블랙 35cm 2개","35cm 2개",""),
    ("sku:bando-site-244:bando-244-P00000JJ000E","bando-244-P00000JJ000E","P00000JJ000E","Chrome","크롬 43cm 2개","43cm 2개",""),
    ("sku:bando-site-244:bando-244-P00000JJ000F","bando-244-P00000JJ000F","P00000JJ000F","Black","블랙 43cm 2개","43cm 2개",""),
    ("sku:bando-site-244:bando-244-P00000JJ000G","bando-244-P00000JJ000G","P00000JJ000G","Chrome","크롬 60cm 2개","60cm 2개",""),
    ("sku:bando-site-244:bando-244-P00000JJ000H","bando-244-P00000JJ000H","P00000JJ000H","Black","블랙 60cm 2개","60cm 2개",""),
];

fn normalize_collected_option(product:&mut Value)->usize{
    if !crate::registered_product(product) || product["saleUnit"]!=json!(true) ||
        product["colorStatus"].as_str()==Some("NOT_REQUIRED"){return 0;}
    let Some((_,vid,site,color,before,after,name))=OPTION_CORRECTIONS.iter()
        .find(|entry|product["id"].as_str()==Some(entry.0)) else{return 0;};
    // Model/material descriptions may only be removed when the reviewed
    // product name still carries that information. Never guess user edits.
    if !name.is_empty() && product["name"].as_str()!=Some(*name){return 0;}
    if product["defaultColor"].as_str()!=Some(*color){return 0;}
    let Some(variants)=product["variants"].as_array_mut() else{return 0;};
    if variants.len()!=1{return 0;}
    let variant=&mut variants[0];
    if variant["id"].as_str()!=Some(*vid) ||
        variant["siteOptionId"].as_str()!=Some(*site) ||
        variant["source"].as_str()!=Some("OFFICIAL") ||
        variant["color"].as_str()!=Some(*color) ||
        variant["option"].as_str()!=Some(*before){return 0;}
    variant["option"]=json!(after);
    1
}

/// Explicit, backed-up catalog maintenance only. Ordinary business writes
/// retain the narrower legacy-color normalization contract.
pub fn normalize_catalog_attributes(state:&mut Value)->Result<usize,String>{
    let colors=normalize_products(state)?;
    let products=state["products"].as_array_mut().ok_or("상품 옵션 정리 대상 목록이 없습니다.")?;
    Ok(colors+products.iter_mut().map(normalize_collected_option).sum::<usize>())
}

fn migrate_inner(conn:&mut Connection,backup_base:Option<&Path>)->Result<usize,String>{
    let version:i64=conn.query_row(
        "SELECT version FROM core_schema WHERE key='business-core'",
        [],|row|row.get(0),
    ).map_err(|e|e.to_string())?;
    if !crate::supported_relational_version(version){return Err("지원하지 않는 운영 DB 버전입니다.".into());}
    let mut state=crate::read_v2_snapshot(conn)?;
    let revision=state["revision"].as_u64().ok_or("상품 색상 정리 DB revision 오류")?;
    let changed=normalize_catalog_attributes(&mut state)?;
    if changed==0{return Ok(0);}
    // Full verified before-image, transaction/CAS and relational index update
    // use the existing shared business writer. No orders are modified.
    if let Some(base)=backup_base{
        crate::backup_service::manual_backup(conn,base)?;
    }
    crate::write_v2_snapshot(conn,state,revision,false)?;
    Ok(changed)
}
pub fn migrate_v2(conn:&mut Connection,base:&Path)->Result<usize,String>{
    migrate_inner(conn,Some(base))
}
pub(crate) fn migrate_v2_with_verified_restore_backup(conn:&mut Connection)
    ->Result<usize,String>{
    migrate_inner(conn,None)
}
#[cfg(test)]
mod tests{
    use super::*;
    fn reviewed_product(row:&(&str,&str,&str,&str,&str,&str,&str))->Value{
        json!({"id":row.0,"name":row.6,"saleUnit":true,"defaultColor":row.3,
            "variants":[{"id":row.1,"siteOptionId":row.2,"source":"OFFICIAL",
                "color":row.3,"option":row.4,"retail":12345}],
            "shippingGroupId":"g1","priceHistory":[{"at":"old"}]})
    }
    #[test]
    fn reviewed_official_options_are_corrected_once_without_changing_identity_or_history(){
        let mut state=json!({"products":OPTION_CORRECTIONS.iter().map(reviewed_product).collect::<Vec<_>>(),
            "orders":[{"id":"old-order","snapshot":{"option":"크롬 25cm"}}]});
        let mut expected=state.clone();
        for (p,row) in expected["products"].as_array_mut().unwrap().iter_mut().zip(OPTION_CORRECTIONS){
            p["variants"][0]["option"]=json!(row.5);
        }
        assert_eq!(OPTION_CORRECTIONS.len(),46);
        assert_eq!(normalize_catalog_attributes(&mut state).unwrap(),46);
        assert_eq!(state,expected);
        assert_eq!(normalize_catalog_attributes(&mut state).unwrap(),0);
    }
    #[test]
    fn option_migration_skips_user_edits_archives_and_unverified_identity(){
        let row=&OPTION_CORRECTIONS[0];
        let mut custom=reviewed_product(row);custom["variants"][0]["option"]=json!("사용자 옵션");
        let mut archived=reviewed_product(row);archived["deletedAt"]=json!("old");
        let mut replaced=reviewed_product(row);replaced["supersededBy"]=json!("new");
        let mut name=reviewed_product(row);name["name"]=json!("사용자 상품명");
        let mut color=reviewed_product(row);color["variants"][0]["color"]=json!("Blue");
        let mut identity=reviewed_product(row);identity["variants"][0]["siteOptionId"]=json!("other");
        let mut hidden=reviewed_product(row);hidden["colorStatus"]=json!("NOT_REQUIRED");
        let mut state=json!({"products":[custom,archived,replaced,name,color,identity,hidden]});
        let before=state.clone();
        assert_eq!(normalize_catalog_attributes(&mut state).unwrap(),0);
        assert_eq!(state,before);
    }
    #[test]
    fn legacy_placeholder_is_removed_without_changing_options_ids_or_prices(){
        let mut state=json!({"products":[
            {"id":"p1","defaultColor":LEGACY,"variants":[
                {"id":"v1","color":LEGACY,"option":"크롬 25cm","retail":40000}]},
            {"id":"p2","defaultColor":"단일","variants":[
                {"id":"v2","color":"단일","option":"상판 42x34cm","retail":12000}]},
            {"id":"p3","defaultColor":"Black","variants":[
                {"id":"v3","color":"Black","option":"블랙","retail":10000}]}
        ],"orders":[{"id":"existing","snapshot":{"color":LEGACY}}]});
        let old_orders=state["orders"].clone();
        assert_eq!(normalize_products(&mut state).unwrap(),4);
        assert_eq!(state["products"][0]["defaultColor"],NO_COLOR);
        assert_eq!(state["products"][0]["variants"][0]["color"],NO_COLOR);
        assert_eq!(state["products"][0]["variants"][0]["option"],"크롬 25cm");
        assert_eq!(state["products"][1]["defaultColor"],NO_COLOR);
        assert_eq!(state["products"][1]["variants"][0]["color"],NO_COLOR);
        assert_eq!(state["products"][0]["variants"][0]["id"],"v1");
        assert_eq!(state["products"][0]["variants"][0]["retail"],40000);
        assert_eq!(state["products"][1]["variants"][0]["option"],"상판 42x34cm");
        assert_eq!(state["products"][2]["defaultColor"],"Black");
        assert_eq!(state["orders"],old_orders);
        assert_eq!(normalize_products(&mut state).unwrap(),0);
    }
}