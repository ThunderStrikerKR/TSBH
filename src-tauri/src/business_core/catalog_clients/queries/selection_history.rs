//! Confirmed same-client expression evidence, once per order and product.
use serde_json::Value;
use regex::Regex;
use std::{collections::{HashMap,HashSet},sync::OnceLock};
use super::{field,items};

fn expression(raw:&str)->String{
    static QUANTITY:OnceLock<Regex>=OnceLock::new();
    let text=QUANTITY.get_or_init(||Regex::new(r"(?i)\s*\d+\s*(?:ea|pcs|개|대|세트)\s*$").unwrap())
        .replace(raw,"");
    bando_data_access::recognition_model_key(&text)
}
#[derive(Default)]
pub(super) struct SelectionHistory{
    by_expression:HashMap<String,HashMap<String,u32>>,
}
impl SelectionHistory{
    pub(super) fn for_text(&self,raw:&str)->Option<&HashMap<String,u32>>{
        self.by_expression.get(&expression(raw))
    }
    pub(super) fn new(state:&Value,client:&str)->Self{
    let mut result=Self::default();
    if client.is_empty(){return result;}
    let mut seen_orders=HashSet::new();
    for order in items(state,"orders"){
        let oid=field(order,"id");
        if oid.is_empty() || !field(order,"deletedAt").is_empty()||
            field(order,"confirmedAt").is_empty() || field(order,"clientId")!=client ||
            matches!(field(order,"status"),"CANCELLED"|"CANCELED") ||
            !seen_orders.insert(oid){continue;}
        let mut seen_products=HashSet::new();
        for recipient in items(&order["confirmationSnapshot"],"recipients"){
            for item in items(recipient,"items"){
                let evidence=&item["selectionEvidence"];
                let pid=field(item,"productId");
                let vid=field(item,"variantId");
                if pid.is_empty()||vid.is_empty()||evidence.is_null()||
                    field(evidence,"productId")!=pid||field(evidence,"variantId")!=vid{continue;}
                let expr=expression(field(evidence,"expression"));
                if expr.is_empty(){continue;}
                if seen_products.insert((expr.clone(),pid)){
                    let count=result.by_expression.entry(expr).or_default().entry(pid.to_owned()).or_insert(0u32);
                    *count=count.saturating_add(1);
                }
            }
        }
    }
    result
    }
}
#[cfg(test)]
fn selected_history(state:&Value,raw:&str,client:&str)->HashMap<String,u32>{
    SelectionHistory::new(state,client).for_text(raw).cloned().unwrap_or_default()
}
#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn same_expression_counts_distinct_confirmed_orders_per_product(){
        let item=|pid:&str,vid:&str|json!({"productId":pid,"variantId":vid,
            "selectionEvidence":{"productId":pid,"variantId":vid,"expression":"BD 709 2EA"}});
        let order=|id:&str,client:&str|json!({"id":id,"clientId":client,"confirmedAt":"2026-01-01",
            "confirmationSnapshot":{"recipients":[{"items":[item("p","v1"),item("p","v1"),item("p","v2")]},
                {"items":[item("p","v1"),item("q","v3")]}]}});
        let mut state=json!({"orders":[order("a","c"),order("a","c"),order("b","c"),order("other","d"),order("cancel","c"),order("deleted","c"),order("draft","c")]});
        state["orders"][4]["status"]=json!("CANCELLED");
        state["orders"][5]["deletedAt"]=json!("2026-01-02");
        state["orders"][6]["confirmedAt"]=Value::Null;
        let result=selected_history(&state,"709 3개","c");
        assert_eq!(result.get("p"),Some(&2));
        assert_eq!(result.get("q"),Some(&2));
        assert!(selected_history(&state,"709 3개","").is_empty());
        assert!(selected_history(&state,"709-1 3개","c").is_empty());
    }
}
