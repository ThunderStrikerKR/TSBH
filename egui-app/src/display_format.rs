//! Display-only monetary formatting; no business price calculation.
/// Display-only won formatting. No business price or rounding decisions live
/// in the UI layer; amounts are supplied by the Rust business engine.
pub fn display_won(amount: i64) -> String {
    format!("{}원",display_money_number(amount))
}

pub(crate) fn display_money_number(amount:i64)->String{
    let digits = amount.to_string();
    let (sign, positive) = if let Some(text) = digits.strip_prefix('-') {
        ("-", text)
    } else { ("", digits.as_str()) };
    let mut groups = String::new();
    for (index, character) in positive.chars().enumerate() {
        if index > 0 && (positive.len() - index) % 3 == 0 {
            groups.push(',');
        }
        groups.push(character);
    }
    format!("{sign}{groups}")
}


/// Freight label only; zero alone is never an exemption.
pub(crate) fn display_freight(amount:Option<i64>,exempt:bool,collect:bool)->String{
    if collect {"착불".to_owned()}
    else if exempt {"면제".to_owned()}
    else {amount.map(display_won).unwrap_or_else(||"—".to_owned())}
}
#[cfg(test)]
mod freight_tests{
    use super::*;
    #[test]
    fn freight_state_and_numeric_zero_are_distinct(){
        assert_eq!(display_freight(Some(0),true,false),"면제");
        assert_eq!(display_freight(Some(0),false,false),"0원");
        assert_eq!(display_freight(None,false,false),"—");
        assert_eq!(display_freight(Some(3500),false,false),"3,500원");
        assert_eq!(display_freight(Some(0),false,true),"착불");
    }
}

// Display names are separate from the existing dispatch execution codes.
pub(crate) fn dispatch_location_label(settings:&serde_json::Value,id:&str)->String{
    settings["dispatchLocations"].as_array().into_iter().flatten()
        .find(|row|row["id"].as_str()==Some(id))
        .and_then(|row|row["name"].as_str()).map(str::trim)
        .filter(|name|!name.is_empty()).map(str::to_owned)
        .unwrap_or_else(||match id{"STORE"=>"매장","FACTORY"=>"공장",_=>id}.to_owned())
}
pub(crate) fn publish_dispatch_labels(ctx:&eframe::egui::Context,settings:&serde_json::Value){
    let labels=[dispatch_location_label(settings,"STORE"),dispatch_location_label(settings,"FACTORY")];
    let mut choices=vec![("STORE".to_owned(),labels[0].clone()),("FACTORY".to_owned(),labels[1].clone())];
    for row in settings["dispatchLocations"].as_array().into_iter().flatten(){
        if row["active"]==false{continue;}
        if let Some(id)=row["id"].as_str().filter(|id|!id.is_empty()&&!matches!(*id,"STORE"|"FACTORY")){
            choices.push((id.to_owned(),dispatch_location_label(settings,id)));
        }
    }
    ctx.data_mut(|data|{
        data.insert_temp(eframe::egui::Id::new("saved-dispatch-location-labels"),labels);
        data.insert_temp(eframe::egui::Id::new("saved-dispatch-location-choices"),choices);
    });
}
pub(crate) fn reception_dispatch_labels(ctx:&eframe::egui::Context)->[String;2]{
    ctx.data(|data|data.get_temp(eframe::egui::Id::new("saved-dispatch-location-labels")))
        .unwrap_or_else(||["매장".to_owned(),"공장".to_owned()])
}

pub(crate) fn reception_dispatch_choices(ctx:&eframe::egui::Context)->Vec<(String,String)>{
    ctx.data(|data|data.get_temp(eframe::egui::Id::new("saved-dispatch-location-choices")))
        .unwrap_or_else(||{let labels=reception_dispatch_labels(ctx);vec![("STORE".into(),labels[0].clone()),("FACTORY".into(),labels[1].clone())]})
}
