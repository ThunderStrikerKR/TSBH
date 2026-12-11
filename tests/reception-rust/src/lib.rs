// The standalone harness compiles the same catalog membership source as
// bando-data-access, without pulling SQLite into the boundary-only test crate.
#[cfg(test)]
extern crate self as bando_data_access;
#[cfg(test)]
#[path = "../../../src-tauri/src/business_core/rules/catalog_membership.rs"]
pub mod catalog_membership;
#[cfg(test)]
pub use catalog_membership::{registered_product,selectable_product};
// The receipt boundary also uses the exact pure B2B attribution decision.
#[cfg(test)]
#[path = "../../../src-tauri/src/business_core/rules/sales_channel_decision.rs"]
mod sales_channel_decision;
#[cfg(test)]
pub mod native_rules {
    pub use crate::sales_channel_decision::reception_sales_channel_decision;
}
// Exercise the exact Rust reception boundary used in the Windows Tauri app.
#[cfg(test)]
#[path = "../../../src-tauri/src/reception.rs"]
mod reception;
