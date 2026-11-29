//! Shared popularity evidence. One confirmed, non-cancelled order per product,
//! regardless of quantity, item rows, recipients or split shipments.
use chrono::{DateTime,FixedOffset,NaiveDate,Utc};
use serde_json::Value;
use std::collections::{HashMap,HashSet};
use super::{field,items};

pub(super) fn today()->NaiveDate{
    Utc::now().with_timezone(&FixedOffset::east_opt(9*3600).unwrap()).date_naive()
}
fn order_day(raw:&str)->Option<NaiveDate>{
    DateTime::parse_from_rfc3339(raw).ok()
        .map(|dt|dt.with_timezone(&FixedOffset::east_opt(9*3600).unwrap()).date_naive())
        .or_else(||NaiveDate::parse_from_str(raw,"%Y-%m-%d").ok())
}
// Today is day 1. Fixed integer units avoid floating point rounding.
fn weight(age:i64)->u64{
    match age {0..=29 => 100,30..=89 => 70,90..=364 => 40,365.. => 10,_ => 0}
}
#[derive(Default)]
pub(super) struct SaleOrderCounts{
    client:HashMap<String,u64>,
    all:HashMap<String,u64>,
}
impl SaleOrderCounts{
    pub(super) fn current(state:&Value,client:&str)->Self{
        Self::at(state,client,today())
    }
    pub(super) fn rank(&self,id:&str)->(u64,u64){
        (self.client.get(id).copied().unwrap_or(0),self.all.get(id).copied().unwrap_or(0))
    }
    fn at(state:&Value,client:&str,as_of:NaiveDate)->Self{
        let mut result=Self::default();
        let workflow=&state["workflow"];
        let deleted_groups=items(workflow,"groups").iter()
            .filter(|g|!field(g,"deletedAt").is_empty())
            .map(|g|field(g,"id")).collect::<HashSet<_>>();
        let mut admitted=HashMap::<&str,HashSet<&str>>::new();
        for shipment in items(workflow,"shipments"){
            let order=field(shipment,"orderId");
            let recipient=field(shipment,"recipientId");
            if order.is_empty()||recipient.is_empty()||
                deleted_groups.contains(field(shipment,"groupId"))||
                !field(shipment,"deletedAt").is_empty()||
                matches!(field(shipment,"status"),"CANCELLED"|"CANCELED")||
                !(shipment["step"].as_i64().unwrap_or(0)>=1||shipment["transferred"]==true){
                continue;
            }
            admitted.entry(order).or_default().insert(recipient);
        }
        let mut seen_orders=HashSet::new();
        for order in items(state,"orders"){
            let id=field(order,"id");
            if id.is_empty()||!field(order,"deletedAt").is_empty()||
                matches!(field(order,"status"),"CANCELLED"|"CANCELED")||!seen_orders.insert(id){
                continue;
            }
            let Some(day)=order_day(field(order,"confirmedAt"))else{continue};
            let w=weight(as_of.signed_duration_since(day).num_days());
            if w==0{continue;}
            let Some(recipients)=admitted.get(id)else{continue};
            let mut seen_products=HashSet::new();
            for recipient in items(order,"recipients"){
                if !recipients.contains(field(recipient,"id")){continue;}
                for item in items(recipient,"items"){
                    let pid=field(item,"productId");
                    if pid.is_empty()||!seen_products.insert(pid){continue;}
                    let all=result.all.entry(pid.to_owned()).or_default();
                    *all=all.saturating_add(w);
                    if !client.is_empty()&&field(order,"clientId")==client{
                        let own=result.client.entry(pid.to_owned()).or_default();
                        *own=own.saturating_add(w);
                    }
                }
            }
        }
        result
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn count_once_per_order_with_recency_and_cancelled_scope(){
        let as_of=NaiveDate::from_ymd_opt(2026,11,30).unwrap();
        let mut state=json!({"orders":[],"workflow":{"shipments":[],"groups":[
            {"id":"deleted","deletedAt":"2026-11-30"}]}});
        let mut add=|id:&str,client:&str,age:i64,pid:&str,qty:u64,group:&str,step:i32|{
            let day=as_of.checked_sub_signed(chrono::Duration::days(age)).unwrap().to_string();
            state["orders"].as_array_mut().unwrap().push(json!({
                "id":id,"clientId":client,"confirmedAt":day,"recipients":[
                    {"id":"r1","items":[{"productId":pid,"quantity":qty},{"productId":pid,"quantity":qty}]},
                    {"id":"r2","items":[{"productId":pid,"quantity":qty}]}
                ]}));
            for rid in ["r1","r2","r2"]{
                state["workflow"]["shipments"].as_array_mut().unwrap().push(json!({
                    "orderId":id,"recipientId":rid,"groupId":group,"step":step}));
            }
        };
        add("a","c",0,"p",10000,"live",1);
        add("b","c",30,"p",1,"live",1);
        add("c","other",90,"p",1,"live",1);
        add("d","other",365,"p",1,"live",1);
        add("e","c",0,"p",1,"deleted",1);
        add("f","c",0,"p",1,"live",0);
        add("g","c",-1,"p",1,"live",1);
        add("h","c",0,"p",1,"live",1);
        state["orders"][7]["deletedAt"]=json!("2026-11-30");
        assert_eq!(SaleOrderCounts::at(&state,"c",as_of).rank("p"),(170,220));
        assert_eq!(SaleOrderCounts::at(&state,"other",as_of).rank("p"),(50,220));
        assert_eq!(SaleOrderCounts::at(&state,"",as_of).rank("p"),(0,220));
        assert_eq!([weight(0),weight(29),weight(30),weight(89),weight(90),weight(364),weight(365),weight(-1)],
            [100,100,70,70,40,40,10,0]);
    }
}
