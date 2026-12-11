//! Pure sales-channel platform identity shared by settings and reception.
use serde_json::Value;

pub fn sales_channel_platform_key(row:&Value)->String{
    let value=row["platform"].as_str().unwrap_or("").trim().to_lowercase();
    match value.as_str(){
        "b2b 접수"|"b2b"=>"b2b".into(),
        "카페24"|"cafe24"=>"cafe24".into(),
        "오프라인"|"offline"=>"offline".into(),
        "카카오톡"|"kakao"=>"kakao".into(),
        "네이버"|"네이버 스마트스토어"|"naver"|"smartstore"=>"smartstore".into(),
        "쿠팡"|"coupang"=>"coupang".into(),
        _=>value,
    }
}
