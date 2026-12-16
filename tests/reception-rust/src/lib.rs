// Keep the isolated catalog fixtures. Sender validation uses the production
// rule graph via a test-only dependency, without opening a database.
#[cfg(test)]
extern crate self as bando_data_access;
#[cfg(test)]
#[path = "../../../src-tauri/src/business_core/rules/catalog_membership.rs"]
pub mod catalog_membership;
#[cfg(test)]
pub use catalog_membership::{registered_product,selectable_product};
// Share the direct-shipment identity without including pricing or shipping.
#[cfg(test)]
#[path = "../../../src-tauri/src/business_core/rules/direct_shipment_enabled.rs"]
mod direct_shipment_policy;
#[cfg(test)]
pub use direct_shipment_policy::enabled as is_direct_shipment;
// Import the same policy and amount tariff sources, not simulated decisions.
#[cfg(test)]
#[path = "../../../src-tauri/src/business_core/rules/sales_channel_policy.rs"]
pub mod sales_channel_policy;
#[cfg(test)]
#[path = "../../../src-tauri/src/business_core/rules/amount_freight.rs"]
pub mod amount_freight;
#[cfg(test)]
use serde_json::Value;
#[cfg(test)]
fn field<'a>(value:&'a Value,key:&str)->&'a Value{value.get(key).unwrap_or(&Value::Null)}
#[cfg(test)]
fn str_field<'a>(value:&'a Value,key:&str)->&'a str{field(value,key).as_str().unwrap_or("")}
#[cfg(test)]
fn rows(value:&Value)->&[Value]{value.as_array().map(Vec::as_slice).unwrap_or(&[])}
#[cfg(test)]
fn safe(value:&Value)->Option<i64>{value.as_i64().filter(|n|(0..=9_007_199_254_740_991).contains(n))}
// The receipt boundary also uses the exact pure B2B attribution decision.
#[cfg(test)]
#[path = "../../../src-tauri/src/business_core/rules/sales_channel_decision.rs"]
mod sales_channel_decision;
#[cfg(test)]
pub mod native_rules {
    pub use production_data_access::native_rules::validate_first_confirmation_senders;
    pub use crate::sales_channel_decision::{reception_sales_channel_decision,is_current_order,validate_first_confirmation_terms};
}
// Exercise the exact Rust reception boundary used in the Windows Tauri app.
#[cfg(test)]
#[path = "../../../src-tauri/src/reception.rs"]
mod reception;

#[test]
fn first_confirmation_rejects_a_changed_sender_address() {
    use serde_json::json;
    let client = json!({"id":"client","name":"합성 거래처","address":"세종대로 175 3층","postcode":"03172"});
    let state = json!({"clients":[client.clone()]});
    let draft = json!({"orderType":"AGENCY","clientId":"client","recipients":[],"senderReview":null});
    let mut order = json!({"senderSnapshot":client});
    native_rules::validate_first_confirmation_senders(&state,&order,&draft).unwrap();
    order["senderSnapshot"]["address"] = json!("세종대로 175 4층");
    assert!(native_rules::validate_first_confirmation_senders(&state,&order,&draft).is_err());
}
