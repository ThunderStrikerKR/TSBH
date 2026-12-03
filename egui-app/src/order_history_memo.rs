//! Shipment-scoped management notes for the order history screen.
//! Never write to a preview DB or bypass the native revision transaction.
use crate::gateway;
use chrono::Utc;
use rusqlite::OpenFlags;
use serde_json::{json,Value};

pub fn writable()->bool{
    // This is shipment workflow metadata: use the existing authorized
    // operational shipment writer permission, not Settings or a new DB.
    crate::business_state::authorized_business_write_path().is_ok()
}

pub fn save(expected_revision:u64,shipment_id:&str,memo:&str)
    ->Result<Value,String>{
    if !writable(){
        return Err("발송 건 관리 메모 저장 권한 또는 업무 DB 연결이 없습니다.".into());
    }
    if shipment_id.trim().is_empty(){
        return Err("관리 메모를 저장할 발송 건을 확인하세요.".into());
    }
    let memo=memo.trim();
    if memo.chars().count()>2_000{
        return Err("관리 메모는 2,000자 이내로 작성하세요.".into());
    }
    let mut conn=crate::business_state::open_bound_business_connection(OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    conn.execute_batch("PRAGMA foreign_keys=ON;")
        .map_err(|e|e.to_string())?;
    let mut expected_updated_at=None;
    let committed=bando_data_access::update_v2_snapshot_if_changed(
        &mut conn,expected_revision,true,|before|{
            let mut next=before.clone();
            let shipments=next["workflow"]["shipments"].as_array_mut()
                .ok_or("발송 건 목록을 확인할 수 없습니다.")?;
            let shipment=shipments.iter_mut()
                .find(|item|item["id"].as_str()==Some(shipment_id))
                .ok_or("발송 건이 변경되거나 삭제되었습니다.")?;
            if shipment["legacyArchived"]==true{
                return Err("보관 처리된 발송 건은 변경할 수 없습니다.".into());
            }
            if shipment["managementMemo"].as_str().unwrap_or("")==memo{
                return Ok(None);
            }
            let updated_at=Utc::now().to_rfc3339();
            shipment["managementMemo"]=json!(memo);
            shipment["managementMemoUpdatedAt"]=json!(updated_at);
            gateway::rules::execute("validate_workflow",
                json!({"state":&next,"before":before}))?;
            expected_updated_at=Some(updated_at);
            Ok(Some(next))
        }
    )?;
    let saved_revision=committed["revision"].as_u64()
        .ok_or("관리 메모 저장 후 리비전을 확인할 수 없습니다.")?;
    let stored=committed["workflow"]["shipments"].as_array()
        .and_then(|ships|ships.iter().find(|item|
            item["id"].as_str()==Some(shipment_id)))
        .ok_or("저장 후 발송 건을 확인하지 못했습니다.")?;
    if stored["managementMemo"].as_str().unwrap_or("")!=memo ||
       expected_updated_at.as_deref().is_some_and(|at|
           stored["managementMemoUpdatedAt"].as_str()!=Some(at)){
        return Err("저장 후 관리 메모와 갱신시각을 확인하지 못했습니다. 목록을 새로고침하세요.".into());
    }
    Ok(json!({
        "revision":saved_revision,"shipmentId":shipment_id,
        "memo":memo,"updatedAt":stored["managementMemoUpdatedAt"]
    }))
}

/// A driver contact is separate from carrier tracking and the recipient.
pub(crate) fn valid_quick_phone(phone:&str)->bool{
    if !phone.chars().all(|c|c.is_ascii_digit()||matches!(c,'-'|' ')){return false;}
    let digits=phone.chars().filter(|c|c.is_ascii_digit()).collect::<String>();
    (10..=11).contains(&digits.len()) && ["010","011","016","017","018","019"].iter().any(|p|digits.starts_with(*p))
}
pub(crate) fn save_quick_phone(expected_revision:u64,shipment_id:&str,phone:&str)->Result<Value,String>{
    if !writable(){return Err("기사 전화번호 저장 권한 또는 업무 DB 연결이 없습니다.".into());}
    let phone=phone.trim();
    if !valid_quick_phone(phone){return Err("퀵 기사 전화번호를 확인하세요.".into());}
    let mut conn=crate::business_state::open_bound_business_connection(OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    conn.execute_batch("PRAGMA foreign_keys=ON;").map_err(|e|e.to_string())?;
    let committed=bando_data_access::update_v2_snapshot_if_changed(&mut conn,expected_revision,true,|before|{
        let mut next=before.clone();
        let ships=next["workflow"]["shipments"].as_array_mut().ok_or("발송 건 목록 오류")?;
        let ship=ships.iter_mut().find(|s|s["id"].as_str()==Some(shipment_id)).ok_or("발송 건을 확인하세요.")?;
        let order=before["orders"].as_array().and_then(|os|os.iter().find(|o|o["id"]==ship["orderId"]))
            .filter(|o|o["deletedAt"].is_null()).ok_or("주문을 확인하세요.")?;
        let row=order["recipients"].as_array().and_then(|rs|rs.iter().find(|r|r["id"]==ship["recipientId"])).ok_or("수취인을 확인하세요.")?;
        if ship["legacyArchived"]==true||ship["transferred"]!=true||row["quickDelivery"]!=true{
            return Err("처리 완료된 퀵 배송 건을 선택하세요.".into());
        }
        if ship["quickDriverPhone"].as_str()==Some(phone){return Ok(None);}
        ship["quickDriverPhone"]=json!(phone);
        let now=Utc::now().to_rfc3339();
        if ship["quickDispatchedAt"].is_null(){ship["quickDispatchedAt"]=json!(&now);}
        ship["quickDriverPhoneUpdatedAt"]=json!(now);
        gateway::rules::execute("validate_workflow",json!({"state":&next,"before":before}))?;
        Ok(Some(next))
    })?;
    let ship=committed["workflow"]["shipments"].as_array().and_then(|ss|ss.iter().find(|s|s["id"].as_str()==Some(shipment_id))).ok_or("저장 후 배송 건 확인 실패")?;
    if ship["quickDriverPhone"].as_str()!=Some(phone){return Err("저장 후 전화번호 확인 실패".into());}
    Ok(json!({"revision":committed["revision"],"shipmentId":shipment_id,"phone":phone,"updatedAt":ship["quickDriverPhoneUpdatedAt"]}))
}

#[cfg(test)]
mod quick_phone_tests{
    use super::*;
    #[test]
    fn driver_phone_accepts_mobile_not_tracking_or_blank(){
        assert!(valid_quick_phone("010-1234-5678"));
        assert!(valid_quick_phone("01012345678"));
        assert!(!valid_quick_phone(""));
        assert!(!valid_quick_phone("123456789012"));
        assert!(!valid_quick_phone("010-abc-5678"));
    }
}
