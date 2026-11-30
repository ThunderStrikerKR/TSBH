//! Shared sale and selection evidence reducers; no ranking or UI policy.
use chrono::{DateTime,FixedOffset,NaiveDate,Utc};
use regex::Regex;
use serde_json::Value;
use std::{collections::{HashMap,HashSet},sync::OnceLock};
fn field<'a>(value:&'a Value,key:&str)->&'a str{
    value.get(key).and_then(Value::as_str).unwrap_or("")
}
fn items<'a>(value:&'a Value,key:&str)->&'a [Value]{
    value.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}
pub fn today()->NaiveDate{
    Utc::now().with_timezone(&FixedOffset::east_opt(9*3600).unwrap()).date_naive()
}
fn order_day(raw:&str)->Option<NaiveDate>{
    DateTime::parse_from_rfc3339(raw).ok()
        .map(|dt|dt.with_timezone(&FixedOffset::east_opt(9*3600).unwrap()).date_naive())
        .or_else(||NaiveDate::parse_from_str(raw,"%Y-%m-%d").ok())
}
pub fn weight(age:i64)->u64{
    match age { 0..=29 => 100, 30..=89 => 70, 90..=364 => 40, 365.. => 10, _ => 0 }
}
fn eligible_order(id:&str,deleted:&str,status:&str)->bool{
    !id.is_empty()&&deleted.is_empty()&&!matches!(status,"CANCELLED"|"CANCELED")
}
pub(crate) struct SaleAdmission<'a>{recipients:HashMap<&'a str,HashSet<&'a str>>}
impl<'a> SaleAdmission<'a>{
    pub(crate) fn new(workflow:&'a Value)->Self{
        let deleted_groups=items(workflow,"groups").iter()
            .filter(|g|!field(g,"deletedAt").is_empty())
            .map(|g|field(g,"id")).collect::<HashSet<_>>();
        let mut recipients=HashMap::<&str,HashSet<&str>>::new();
        for shipment in items(workflow,"shipments"){
            let order=field(shipment,"orderId");let recipient=field(shipment,"recipientId");
            if order.is_empty()||recipient.is_empty()||
                deleted_groups.contains(field(shipment,"groupId"))||
                !field(shipment,"deletedAt").is_empty()||
                matches!(field(shipment,"status"),"CANCELLED"|"CANCELED")||
                !(shipment["step"].as_i64().unwrap_or(0)>=1||shipment["transferred"]==true){continue;}
            recipients.entry(order).or_default().insert(recipient);
        }
        Self{recipients}
    }
    pub(crate) fn admits(&self,order:&str,recipient:&str)->bool{
        self.recipients.get(order).is_some_and(|r|r.contains(recipient))
    }
}
#[derive(Default,Debug,PartialEq,Eq)]
pub struct SaleOrderCounts{client:HashMap<String,u64>,all:HashMap<String,u64>}
impl SaleOrderCounts{
    pub fn current(state:&Value,client:&str)->Self{Self::at(state,client,today())}
    pub fn rank(&self,id:&str)->(u64,u64){
        (self.client.get(id).copied().unwrap_or(0),self.all.get(id).copied().unwrap_or(0))
    }
    pub(crate) fn order_weight(id:&str,deleted:&str,status:&str,confirmed:&str,as_of:NaiveDate)->u64{
        if !eligible_order(id,deleted,status){return 0;}
        order_day(confirmed).map(|day|weight(as_of.signed_duration_since(day).num_days())).unwrap_or(0)
    }
    pub(crate) fn add_product(&mut self,pid:&str,own:bool,w:u64){
        if pid.is_empty()||w==0{return;}
        let all=self.all.entry(pid.to_owned()).or_default();*all=all.saturating_add(w);
        if own{let count=self.client.entry(pid.to_owned()).or_default();*count=count.saturating_add(w);}
    }
    pub fn at(state:&Value,client:&str,as_of:NaiveDate)->Self{
        let mut result=Self::default();
        let admitted=SaleAdmission::new(&state["workflow"]);
        let mut seen_orders=HashSet::new();
        for order in items(state,"orders"){
            let id=field(order,"id");let deleted=field(order,"deletedAt");let status=field(order,"status");
            if !eligible_order(id,deleted,status)||!seen_orders.insert(id){continue;}
            let w=Self::order_weight(id,deleted,status,field(order,"confirmedAt"),as_of);
            if w==0{continue;}
            let own=!client.is_empty()&&field(order,"clientId")==client;
            let mut seen_products=HashSet::new();
            for recipient in items(order,"recipients"){
                if !admitted.admits(id,field(recipient,"id")){continue;}
                for item in items(recipient,"items"){
                    let pid=field(item,"productId");
                    if !pid.is_empty()&&seen_products.insert(pid){result.add_product(pid,own,w);}
                }
            }
        }
        result
    }
}
fn expression(raw:&str)->String{
    static QUANTITY:OnceLock<Regex>=OnceLock::new();
    let text=QUANTITY.get_or_init(||Regex::new(r"(?i)\s*\d+\s*(?:ea|pcs|개|대|세트)\s*$").unwrap())
        .replace(raw,"");
    crate::recognition_model_key(&text)
}
#[derive(Default,Debug,PartialEq,Eq)]
pub struct SelectionHistory{by_expression:HashMap<String,HashMap<String,u32>>}
impl SelectionHistory{
    pub fn for_text(&self,raw:&str)->Option<&HashMap<String,u32>>{
        self.by_expression.get(&expression(raw))
    }
    pub(crate) fn accepts(id:&str,deleted:&str,status:&str,confirmed:&str,owner:&str,client:&str)->bool{
        eligible_order(id,deleted,status)&&!confirmed.is_empty()&&!client.is_empty()&&owner==client
    }
    pub(crate) fn add_snapshot(&mut self,snapshot:&Value){
        let mut seen_products=HashSet::new();
        for recipient in items(snapshot,"recipients"){
            for item in items(recipient,"items"){
                let evidence=&item["selectionEvidence"];let pid=field(item,"productId");let vid=field(item,"variantId");
                if pid.is_empty()||vid.is_empty()||evidence.is_null()||
                    field(evidence,"productId")!=pid||field(evidence,"variantId")!=vid{continue;}
                let expr=expression(field(evidence,"expression"));
                if expr.is_empty(){continue;}
                if seen_products.insert((expr.clone(),pid)){
                    let count=self.by_expression.entry(expr).or_default().entry(pid.to_owned()).or_insert(0u32);
                    *count=count.saturating_add(1);
                }
            }
        }
    }
    pub fn new(state:&Value,client:&str)->Self{
        let mut result=Self::default();if client.is_empty(){return result;}
        let mut seen_orders=HashSet::new();
        for order in items(state,"orders"){
            let id=field(order,"id");
            if !Self::accepts(id,field(order,"deletedAt"),field(order,"status"),
                field(order,"confirmedAt"),field(order,"clientId"),client)||!seen_orders.insert(id){continue;}
            result.add_snapshot(&order["confirmationSnapshot"]);
        }
        result
    }
}
#[derive(Default,Debug,PartialEq,Eq)]
pub struct RecommendationEvidence{pub sold:SaleOrderCounts,pub history:SelectionHistory}
impl RecommendationEvidence{
    pub fn from_state(state:&Value,client:&str)->Self{
        Self{sold:SaleOrderCounts::current(state,client),history:SelectionHistory::new(state,client)}
    }
}
/// Request-local read-only catalog and evidence from one transaction.
pub struct RecommendationSnapshot{
    pub catalog:Value,pub evidence:RecommendationEvidence,pub client_id:String,
}
