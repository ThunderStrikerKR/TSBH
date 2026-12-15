//! Public holiday display data only. No order, freight or closing decision
//! may consume this presentation cache. API credentials stay on GitHub.
use chrono::{Datelike,Duration,NaiveDate,Utc};
use eframe::egui::{Context,Id};
use serde_json::{Value,Map};
use std::{io::Read,sync::Arc};

const DATA_URL:&str="https://raw.githubusercontent.com/ThunderstrikerAsterism/asterism-public-data/main/data/holidays.json";
const MAX_BYTES:u64=2*1024*1024;
fn cache_id()->Id{Id::new("official-holiday-display-data")}
fn day_key(date:NaiveDate)->String{date.format("%Y-%m-%d").to_string()}
fn parse(raw:&[u8])->Option<Value>{
    let data:Value=serde_json::from_slice(raw).ok()?;
    if data["schemaVersion"]!=1||data["source"]!="KASI"{return None;}
    for (year,days) in data.get("years")?.as_object()?{
        let year_num=year.parse::<i32>().ok()?;
        if !(1900..=2200).contains(&year_num){return None;}
        let days=days.as_object()?;
        for (day,name) in days{
            if NaiveDate::parse_from_str(day,"%Y-%m-%d").ok()?.year()!=year_num||
                name.as_str().is_none_or(|n|n.trim().is_empty()||n.chars().count()>256){return None;}
        }
        if !days.contains_key(&format!("{year}-01-01"))||!days.contains_key(&format!("{year}-12-25")){return None;}
    }
    Some(data)
}
fn merge(base:&mut Value,other:&Value){
    if let (Some(dst),Some(src))=(base["years"].as_object_mut(),other["years"].as_object()){
        for (year,days) in src{dst.insert(year.clone(),days.clone());}
    }
}
pub(crate) fn snapshot(ctx:&Context)->Arc<Value>{
    ctx.data(|d|d.get_temp::<Arc<Value>>(cache_id())).unwrap_or_else(||Arc::new(Value::Null))
}
pub(crate) fn has_year(data:&Value,year:i32)->bool{data["years"].get(year.to_string()).is_some()}
pub(crate) fn name(data:&Value,date:NaiveDate)->Option<&str>{
    let original=data["years"].get(date.year().to_string())?.get(day_key(date))?.as_str()?;
    // Display aliases only: retain the official names in bundled and cached data.
    Some(match original{
        "기독탄신일"=>"성탄절",
        "1월1일"=>"신정",
        name if name.starts_with("대체공휴일(")&&name.ends_with(')')=>"대체공휴일",
        name=>name,
    })
}
fn download()->Option<Value>{
    let client=reqwest::blocking::Client::builder().https_only(true)
        .timeout(std::time::Duration::from_secs(12)).build().ok()?;
    let response=client.get(DATA_URL).send().ok()?.error_for_status().ok()?;
    let mut bytes=Vec::new();
    response.take(MAX_BYTES+1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64>MAX_BYTES{return None;}
    let data=parse(&bytes)?;
    if data["years"].as_object().is_none_or(Map::is_empty){return None;}
    Some(data)
}
pub(crate) fn initialize(ctx:&Context){
    let mut data=parse(include_bytes!("../resources/holidays.json")).unwrap_or_else(||
        serde_json::json!({"schemaVersion":1,"source":"KASI","years":{}}));
    let Some(path)=crate::window_state::ui_state_path("holidays.json")else{
        ctx.data_mut(|d|d.insert_temp(cache_id(),Arc::new(data)));return;
    };
    if let Ok(raw)=std::fs::read(&path){
        if raw.len() as u64<=MAX_BYTES{
            if let Some(local)=parse(&raw){merge(&mut data,&local);}
        }
    }
    ctx.data_mut(|d|d.insert_temp(cache_id(),Arc::new(data.clone())));
    let Some(stamp)=crate::window_state::ui_state_path("holidays-attempt.txt")else{return;};
    let today=(Utc::now()+Duration::hours(9)).date_naive().to_string();
    if std::fs::read_to_string(&stamp).ok().as_deref()==Some(today.as_str()){return;}
    // Stamp before the attempt: failures do not cause repeated network calls
    // on each restart. Existing last-known-good data is never deleted.
    if crate::window_state::write_atomic(&stamp,today.as_bytes()).is_err(){return;}
    let ctx=ctx.clone();
    std::thread::spawn(move||{
        let Some(remote)=download()else{return;};
        merge(&mut data,&remote);
        let Ok(bytes)=serde_json::to_vec(&data)else{return;};
        if crate::window_state::write_atomic(&path,&bytes).is_err(){return;}
        ctx.data_mut(|d|d.insert_temp(cache_id(),Arc::new(data)));
        ctx.request_repaint();
    });
}
