//! Amount-based customer freight tariff master. SC-04 registers the
//! existing direct-shipment tariff explicitly; SC-07 will activate a
//! selected tariff for new orders. Historical quotes are never reinterpreted.
use serde_json::{json,Value};
use super::{field,rows,safe,str_field};

pub const LEGACY_DIRECT_TARIFF_ID:&str="legacy-direct-amount";
pub const LEGACY_DIRECT_TARIFF_NAME:&str="기본 소매 운임";

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct AmountTariff{
    pub free_threshold:i64,
    pub base_fee:i64,
}
impl AmountTariff{
    pub fn parse(value:&Value)->Result<Self,String>{
        Ok(Self{
            free_threshold:safe(field(value,"freeThreshold")).ok_or("무료배송 기준 금액을 확인하세요.")?,
            base_fee:safe(field(value,"baseFee")).ok_or("기본 배송비를 확인하세요.")?,
        })
    }
    pub fn fee(self,subtotal:i64)->i64{
        if subtotal>=self.free_threshold{0}else{self.base_fee}
    }
}
/// One immutable compatibility source for the current hardcoded route and
/// explicit migration. Registration alone does not change a live quote.
pub const LEGACY_DIRECT_TARIFF:AmountTariff=AmountTariff{free_threshold:80_000,base_fee:3_000};

pub fn registered_amount_tariff(shipping:&Value,id:&str)->Result<Option<AmountTariff>,String>{
    if id.trim().is_empty(){return Err("금액별 운임 정책 ID를 확인하세요.".into());}
    let Some(value)=shipping.get("amountTariffs") else{return Ok(None);};
    let records=value.as_array().ok_or("금액별 운임 정책 목록 오류")?;
    let mut matches=records.iter().filter(|row|str_field(row,"id")==id);
    let Some(record)=matches.next() else{return Ok(None);};
    if matches.next().is_some(){return Err("금액별 운임 정책 ID 중복".into());}
    Ok(Some(AmountTariff::parse(field(record,"current"))?))
}

fn version(value:&Value)->Result<&str,String>{
    AmountTariff::parse(value)?;
    let version=str_field(value,"version");
    if version.trim().is_empty()||str_field(value,"at").trim().is_empty(){
        return Err("금액별 운임 버전 또는 시각 누락".into());
    }
    Ok(version)
}

pub fn validate_amount_tariffs(shipping:&Value)->Result<(),String>{
    let Some(value)=shipping.get("amountTariffs")else{return Ok(());};
    let records=value.as_array().ok_or("금액별 운임 정책 목록 오류")?;
    let mut ids=std::collections::HashSet::new();
    for row in records{
        let id=str_field(row,"id");
        if id.is_empty()||id.trim()!=id||!ids.insert(id)||str_field(row,"name").trim().is_empty(){
            return Err("금액별 운임 정책 식별 정보를 확인하세요.".into());
        }
        let history=field(row,"history").as_array().ok_or("금액별 운임 이력 오류")?;
        let mut versions=std::collections::HashSet::new();
        for rule in history.iter().chain(std::iter::once(field(row,"current"))){
            if !versions.insert(version(rule)?){return Err("금액별 운임 버전 중복".into());}
        }
    }
    Ok(())
}

/// A save may append one tariff or replace its current version, keeping
/// every prior version exactly. No implicit removal or rewrite.
pub fn validate_amount_tariff_transition(before:&Value,after:&Value)->Result<(),String>{
    if before.get("amountTariffs")==after.get("amountTariffs"){return Ok(());}
    validate_amount_tariffs(after)?;
    if before.get("amountTariffs").is_some()&&after.get("amountTariffs").is_none(){
        return Err("기존 금액별 운임 정책을 삭제할 수 없습니다.".into());
    }
    for old in rows(field(before,"amountTariffs")){
        let id=str_field(old,"id");
        let new=rows(field(after,"amountTariffs")).iter().find(|r|str_field(r,"id")==id)
            .ok_or("기존 금액별 운임 정책을 삭제할 수 없습니다.")?;
        let old_history=field(old,"history").as_array().ok_or("기존 금액별 운임 이력 오류")?;
        let new_history=field(new,"history").as_array().ok_or("금액별 운임 이력 오류")?;
        if old["name"]!=new["name"]||!new_history.starts_with(old_history){
            return Err("기존 금액별 운임 이력을 변경할 수 없습니다.".into());
        }
        let added=&new_history[old_history.len()..];
        if old["current"]==new["current"]{
            if !added.is_empty(){return Err("기준 변경 없이 운임 이력을 추가할 수 없습니다.".into());}
        }else if added.len()!=1||added.first()!=Some(&old["current"])||
            str_field(&old["current"],"version")==str_field(&new["current"],"version"){
            return Err("변경 전 금액별 운임 또는 신규 버전 누락".into());
        }
    }
    for new in rows(field(after,"amountTariffs")){
        if !rows(field(before,"amountTariffs")).iter().any(|r|r["id"]==new["id"])&&
            !rows(field(new,"history")).is_empty(){
            return Err("신규 금액별 운임에 과거 이력을 추가할 수 없습니다.".into());
        }
    }
    Ok(())
}

/// SC-04 explicitly imports the one existing direct-shipment rule. Later
/// versions use the same freight mutation boundary; no fake tariff ID,
/// epoch reset, product/group changes or automatic live activation.
pub(super) fn save_legacy_amount_tariff(shipping:&Value,input:&Value,version_id:&str,at:&str)->Result<Value,String>{
    if !shipping.is_object(){return Err("운임 정보 형식 오류".into());}
    validate_amount_tariffs(shipping)?;
    let existing=registered_amount_tariff(shipping,LEGACY_DIRECT_TARIFF_ID)?;
    if input.is_null(){
        return if existing.is_some(){Ok(shipping.clone())}else{
            create_amount_tariff(shipping,LEGACY_DIRECT_TARIFF_ID,LEGACY_DIRECT_TARIFF_NAME,
                &json!({"freeThreshold":LEGACY_DIRECT_TARIFF.free_threshold,"baseFee":LEGACY_DIRECT_TARIFF.base_fee}),version_id,at)
        };
    }
    save_amount_tariff(shipping,LEGACY_DIRECT_TARIFF_ID,input,version_id,at)
}

pub(super) fn create_amount_tariff(shipping:&Value,id:&str,name:&str,input:&Value,version_id:&str,at:&str)->Result<Value,String>{
    if !shipping.is_object(){return Err("운임 정보 형식 오류".into());}
    validate_amount_tariffs(shipping)?;
    if id.is_empty()||id.trim()!=id||name.trim().is_empty(){return Err("금액별 운임 정책 식별 정보를 확인하세요.".into());}
    if registered_amount_tariff(shipping,id)?.is_some(){return Err("이미 등록된 금액별 운임 정책입니다.".into());}
    let tariff=AmountTariff::parse(input)?;
    write_amount_tariff(shipping,id,Some(name.trim()),tariff,version_id,at)
}
pub(super) fn save_amount_tariff(shipping:&Value,id:&str,input:&Value,version_id:&str,at:&str)->Result<Value,String>{
    if !shipping.is_object(){return Err("운임 정보 형식 오류".into());}
    validate_amount_tariffs(shipping)?;
    let previous=registered_amount_tariff(shipping,id)?.ok_or("등록된 금액별 운임 정책을 선택하세요.")?;
    let tariff=AmountTariff::parse(input)?;
    if tariff==previous{return Ok(shipping.clone());}
    write_amount_tariff(shipping,id,None,tariff,version_id,at)
}
fn write_amount_tariff(shipping:&Value,id:&str,name:Option<&str>,tariff:AmountTariff,version_id:&str,at:&str)->Result<Value,String>{
    let mut next=shipping.clone();
    if next.get("amountTariffs").is_none(){next["amountTariffs"]=json!([]);}
    let records=next["amountTariffs"].as_array_mut().ok_or("금액별 운임 정책 목록 오류")?;
    let current=json!({"version":version_id,"at":at,
        "freeThreshold":tariff.free_threshold,"baseFee":tariff.base_fee});
    if let Some(row)=records.iter_mut().find(|r|r["id"].as_str()==Some(id)){
        let old=row["current"].clone();
        row["history"].as_array_mut().ok_or("금액별 운임 이력 오류")?.push(old);
        row["current"]=current;
    }else{
        records.push(json!({"id":id,"name":name.ok_or("금액별 운임 정책 이름을 입력하세요.")?,
            "current":current,"history":[]}));
    }
    validate_amount_tariff_transition(shipping,&next)?;
    Ok(next)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn legacy_registration_preserves_group_basis_and_is_idempotent(){
        let before=json!({"epoch":2,"groups":[{"id":"g"}],"productRules":{},"combinations":[]});
        let next=save_legacy_amount_tariff(&before,&Value::Null,"v1","t1").unwrap();
        assert_eq!(registered_amount_tariff(&next,LEGACY_DIRECT_TARIFF_ID).unwrap(),Some(LEGACY_DIRECT_TARIFF));
        for key in ["epoch","groups","productRules","combinations"]{assert_eq!(before[key],next[key]);}
        assert_eq!(save_legacy_amount_tariff(&next,&Value::Null,"v2","t2").unwrap(),next);
        for (subtotal,fee) in [(79_999,3000),(80_000,0),(80_001,0)]{assert_eq!(LEGACY_DIRECT_TARIFF.fee(subtotal),fee);}
    }
    #[test]
    fn multiple_policies_edit_only_selected_id_and_preserve_legacy_and_history(){
        let base=json!({"epoch":2,"groups":[{"id":"g"}],"productRules":{},"combinations":[]});
        let legacy=save_legacy_amount_tariff(&base,&Value::Null,"v1","t1").unwrap();
        let first=create_amount_tariff(&legacy,"a","정책 A",&json!({"freeThreshold":50000,"baseFee":2500}),"v2","t2").unwrap();
        let second=create_amount_tariff(&first,"b","정책 B",&json!({"freeThreshold":100000,"baseFee":4000}),"v3","t3").unwrap();
        let changed=save_amount_tariff(&second,"a",&json!({"freeThreshold":60000,"baseFee":2800}),"v4","t4").unwrap();
        assert_eq!(changed["amountTariffs"][0],legacy["amountTariffs"][0]);
        assert_eq!(changed["amountTariffs"][2],second["amountTariffs"][2]);
        assert_eq!(changed["amountTariffs"][1]["history"],json!([second["amountTariffs"][1]["current"]]));
        assert_eq!(registered_amount_tariff(&changed,"a").unwrap().unwrap().fee(59999),2800);
        assert_eq!(registered_amount_tariff(&changed,"a").unwrap().unwrap().fee(60000),0);
        assert_eq!(registered_amount_tariff(&changed,"b").unwrap().unwrap().fee(60000),4000);
        assert_eq!(save_amount_tariff(&changed,"a",&json!({"freeThreshold":60000,"baseFee":2800}),"v5","t5").unwrap(),changed);
        assert!(create_amount_tariff(&changed,"a","중복",&json!({"freeThreshold":0,"baseFee":0}),"v5","t5").is_err());
        assert!(save_amount_tariff(&changed,"missing",&json!({"freeThreshold":0,"baseFee":0}),"v5","t5").is_err());
        for key in ["epoch","groups","productRules","combinations"]{assert_eq!(changed[key],base[key]);}
    }
    #[test]
    fn changes_archive_exact_previous_version_and_reject_bypass(){
        let old=save_legacy_amount_tariff(&json!({}),&Value::Null,"v1","t1").unwrap();
        let rule=json!({"freeThreshold":100000,"baseFee":3500});
        let next=save_legacy_amount_tariff(&old,&rule,"v2","t2").unwrap();
        assert_eq!(next["amountTariffs"][0]["history"],json!([old["amountTariffs"][0]["current"]]));
        assert_eq!(registered_amount_tariff(&next,LEGACY_DIRECT_TARIFF_ID).unwrap().unwrap().fee(80_000),3500);
        assert_eq!(save_legacy_amount_tariff(&next,&rule,"v3","t3").unwrap(),next);
        let mut forged=next.clone();
        forged["amountTariffs"][0]["history"][0]["baseFee"]=json!(0);
        assert!(validate_amount_tariff_transition(&old,&forged).is_err());
        assert!(validate_amount_tariff_transition(&next,&json!({})).is_err());
        assert!(save_legacy_amount_tariff(&old,&json!({"freeThreshold":-1,"baseFee":3500}),"v2","t2").is_err());
        assert!(save_legacy_amount_tariff(&old,&rule,"v1","t2").is_err());
    }
}
