//! D14: opt-in release benchmark of the real native review recommendation query.
//! No production database, duplicated ranking rules or timing assertions.
#[path = "../src/catalog_query_bridge.rs"]
mod catalog_query_bridge;

use bando_data_access::{CatalogIndex, product_text_evidence::ProductTextEvidence};
use serde_json::{json, Value};
use std::{collections::HashMap, time::Instant};

fn env_count(name: &str, default: usize) -> usize {
    std::env::var(name).ok().map(|s| s.parse().expect(name)).unwrap_or(default)
}

fn memory_kib(key: &str) -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status.lines().find_map(|line| {
        line.strip_prefix(key)?.split_whitespace().next()?.parse().ok()
    })
}

fn fixture(n: usize, orders: usize) -> Value {
    assert!(n >= 258);
    let mut products = vec![
        json!({"id":"a","name":"GT150H / 기타 스탠드 A","saleStatus":"판매중","categories":["c"],"variants":[{"id":"va","color":"Black"}]}),
        json!({"id":"b","name":"GT150H / 기타 스탠드 B","saleStatus":"판매중","categories":["c"],"variants":[{"id":"vb","color":"Black"}]}),
        json!({"id":"weak","name":"GT150X / 기타 스탠드","saleStatus":"판매중","categories":["c"],"variants":[{"id":"vw","color":"Black"}]}),
        json!({"id":"out","name":"GT150H / 기타 스탠드 C","saleStatus":"품절","categories":["c"],"variants":[{"id":"vo","color":"Black"}]}),
        json!({"id":"retired","name":"GT150H / 기타 스탠드 D","deletedAt":"2026-01-01","categories":["c"],"variants":[{"id":"vr","color":"Black"}]}),
    ];
    for i in 5..n {
        products.push(json!({"id":format!("p{i}"),"name":format!("PX{i:06} / 연주용 스탠드"),
            "categories":[if i%2==0 {"c"} else {"d"}],"saleStatus":"판매중",
            "variants":[{"id":format!("v{i}"),"color":"Black"}]}));
    }
    let day = chrono::Utc::now().with_timezone(&chrono::FixedOffset::east_opt(9*3600).unwrap()).date_naive();
    let mut history = Vec::with_capacity(orders);
    let mut shipments = Vec::with_capacity(orders);
    for i in 0..orders {
        let p = match i%10 {0=>0, 1|2=>1, 3|4|5=>2, _=>5+i%(n-5)};
        let pid = products[p]["id"].as_str().unwrap();
        let vid = products[p]["variants"][0]["id"].as_str().unwrap();
        let oid = format!("o{i}");
        let confirmed = (day-chrono::Duration::days((i%730) as i64)).to_string();
        let item = json!({"productId":pid,"variantId":vid,"quantity":if p==0 {1000} else {1},
            "selectionEvidence":{"productId":pid,"variantId":vid,"expression":"이전 확정 표현 1개"}});
        history.push(json!({"id":oid,"clientId":if i%2==0 {"c1"} else {"c2"},
            "confirmedAt":confirmed,"recipients":[{"id":"r","items":[item]}],
            "confirmationSnapshot":{"recipients":[{"items":[item]}]}}));
        shipments.push(json!({"orderId":oid,"recipientId":"r","step":1}));
    }
    json!({"revision":17,"products":products,"categories":[{"id":"c","name":"기타 스탠드"},{"id":"d","name":"연주용 스탠드"}],
        "orders":history,"workflow":{"shipments":shipments,"groups":[]},"aliases":[]})
}

fn requests(state: &Value, count: usize, stale: bool) -> Vec<Value> {
    let catalog = CatalogIndex::new(state);
    (0..count).map(|i| {
        let raw = match i%4 {
            0 => "GT150H 기타 스탠드 1EA".to_owned(),
            1 => format!("PX{:06} 기타 스탠드 2개", 6+i*2),
            2 => "기타 스탠드 3개".to_owned(),
            _ => format!("PX{:06}X 연주용 스탠드 1개", 5+i*2),
        };
        let recognized = catalog.match_text(&raw,"c1");
        let match_kind = recognized["match"]["kind"].as_str().unwrap_or("");
        let kind = match match_kind {
            "CONFLICT"=>"ALIAS_CONFLICT", "CATEGORY_CONFLICT"=>"CATEGORY_CONFLICT",
            "CATEGORY"=>"MODEL_CHOICE", _=>"MODEL"
        };
        let evidence=ProductTextEvidence::new(&raw,&catalog.category).wire(&raw,&json!(if stale {16} else {17}));
        json!({"kind":kind,"text":raw,"matchKind":match_kind,"candidateIds":recognized["match"]["productIds"],
            "color":recognized["color"],"textEvidence":evidence,"refreshRecognition":true,
            "recognitionContext":{"clientId":"c1","catalogRevision":if stale {16} else {17}}})
    }).collect()
}

fn validate(result: &Value, state: &Value, count: usize) {
    let products: HashMap<_,_> = state["products"].as_array().unwrap().iter()
        .map(|p|(p["id"].as_str().unwrap(),p)).collect();
    let rows=result.as_array().expect("batch response");
    assert_eq!(rows.len(),count);
    assert!(rows[0].as_array().unwrap().iter().any(|r|r["productId"]=="a"||r["productId"]=="b"),
        "strong model evidence must remain selectable");
    for row in rows {
        let choices=row.as_array().expect("recommendations");
        assert!(choices.len()<=8);
        for choice in choices {
            let p=products[choice["productId"].as_str().unwrap()];
            assert!(bando_data_access::recommendable_product(p));
            assert_eq!(choice["variantId"],p["variants"][0]["id"]);
        }
    }
}

#[test]
#[ignore = "D14 independent synthetic performance inspection"]
fn recommendation_release_scale() {
    assert!(!cfg!(debug_assertions),"run with --release");
    let n=env_count("D14_PRODUCTS",258);
    let orders=env_count("D14_ORDERS",100000);
    let count=env_count("D14_REQUESTS",1);
    let samples=env_count("D14_SAMPLES",20);
    assert!(count>0 && count<=50 && samples>=20);
    let stale=std::env::var("D14_STALE").as_deref()==Ok("1");
    let state=fixture(n,orders);
    let batch=requests(&state,count,stale);
    let mut payload=json!({"clientId":"c1","requests":batch});
    payload["state"]=state;
    let before=memory_kib("VmRSS:");
    let start=Instant::now();
    let first=catalog_query_bridge::review_product_recommendations(&payload).unwrap();
    let cold=start.elapsed().as_secs_f64()*1000.0;
    validate(&first,&payload["state"],count);
    let mut elapsed=Vec::with_capacity(samples);
    let mut rss=Vec::with_capacity(samples);
    for _ in 0..samples {
        let start=Instant::now();
        let result=catalog_query_bridge::review_product_recommendations(&payload).unwrap();
        elapsed.push(start.elapsed().as_secs_f64()*1000.0);
        assert_eq!(result,first,"repeat changed recommendation output");
        drop(result);
        rss.push(memory_kib("VmRSS:"));
    }
    elapsed.sort_by(f64::total_cmp);
    let median=(elapsed[(samples-1)/2]+elapsed[samples/2])/2.0;
    let p95=elapsed[(samples*95).div_ceil(100)-1];
    println!("D14_RESULT {}",json!({"products":n,"orders":orders,"requests":count,"stale":stale,
        "samples":samples,"first_ms":cold,"median_ms":median,"p95_ms":p95,
        "max_ms":elapsed[samples-1],"rss_before_kib":before,"rss_after_samples_kib":rss,
        "process_peak_rss_kib":memory_kib("VmHWM:")}));
}
