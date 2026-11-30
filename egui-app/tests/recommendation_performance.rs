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


// D14-02: physical SQLite fixture, seeded in a separate process. The schema
// below mirrors the read-side v2 tables and relevant production indexes.
// This is not a migration or a real customer database.
#[test]
#[ignore = "D14 SQLite fixture setup"]
fn recommendation_sqlite_seed() {
    use rusqlite::{Connection,params};
    let n=env_count("D14_PRODUCTS",258);
    let orders=env_count("D14_ORDERS",100000);
    let path=std::env::var("D14_DB").expect("D14_DB");
    std::fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
    let mut conn=Connection::open(&path).unwrap();
    conn.execute_batch("PRAGMA foreign_keys=ON;
        CREATE TABLE core_schema(key TEXT PRIMARY KEY,version INTEGER NOT NULL);
        INSERT INTO core_schema VALUES ('business-core',2);
        CREATE TABLE app_state(id INTEGER PRIMARY KEY,payload TEXT NOT NULL CHECK(json_valid(payload)));
        CREATE TABLE core_products(id TEXT PRIMARY KEY,position INTEGER NOT NULL,code TEXT NOT NULL,name TEXT NOT NULL,payload TEXT NOT NULL CHECK(json_valid(payload)));
        CREATE TABLE core_product_prices(product_id TEXT PRIMARY KEY REFERENCES core_products(id),price_record_id TEXT NOT NULL UNIQUE,color TEXT NOT NULL,wholesale INTEGER,semi INTEGER,retail INTEGER,payload TEXT NOT NULL CHECK(json_valid(payload)));
        CREATE TABLE core_clients(id TEXT PRIMARY KEY,position INTEGER NOT NULL,name TEXT NOT NULL,tier TEXT NOT NULL,address TEXT NOT NULL,payload TEXT NOT NULL CHECK(json_valid(payload)));
        CREATE TABLE core_orders(id TEXT PRIMARY KEY,position INTEGER NOT NULL,client_id TEXT,created_at TEXT,confirmed_at TEXT,status TEXT,payload TEXT NOT NULL CHECK(json_valid(payload)));
        CREATE INDEX idx_core_orders_created ON core_orders(created_at);
        CREATE INDEX idx_core_orders_client ON core_orders(client_id);
        CREATE TABLE core_recipients(id TEXT PRIMARY KEY,order_id TEXT NOT NULL REFERENCES core_orders(id),position INTEGER NOT NULL,name TEXT NOT NULL,payload TEXT NOT NULL CHECK(json_valid(payload)));
        CREATE INDEX idx_core_recipients_order ON core_recipients(order_id,position);
        CREATE TABLE core_items(id TEXT PRIMARY KEY,recipient_id TEXT NOT NULL REFERENCES core_recipients(id),position INTEGER NOT NULL,product_id TEXT,variant_id TEXT,payload TEXT NOT NULL CHECK(json_valid(payload)));
        CREATE INDEX idx_core_items_recipient ON core_items(recipient_id,position);
        CREATE INDEX idx_core_items_product ON core_items(product_id);").unwrap();
    let mut state=fixture(n,0);
    let products=state.as_object_mut().unwrap().remove("products").unwrap();
    state.as_object_mut().unwrap().remove("orders");
    let products=products.as_array().unwrap();
    let day=chrono::Utc::now().with_timezone(&chrono::FixedOffset::east_opt(9*3600).unwrap()).date_naive();
    let tx=conn.transaction().unwrap();
    for (i,p) in products.iter().enumerate(){
        let id=p["id"].as_str().unwrap();
        let v=&p["variants"][0];
        let mut row=p.clone();
        row.as_object_mut().unwrap().remove("variants");
        tx.execute("INSERT INTO core_products VALUES (?1,?2,'',?3,?4)",
            params![id,i as i64,p["name"].as_str().unwrap(),row.to_string()]).unwrap();
        tx.execute("INSERT INTO core_product_prices VALUES (?1,?2,?3,NULL,NULL,NULL,?4)",
            params![id,v["id"].as_str().unwrap(),"Black",v.to_string()]).unwrap();
    }
    let raw="Synthetic order text. ".repeat(40);
    for i in 0..orders{
        let p=match i%10{0=>0,1|2=>1,3|4|5=>2,_=>5+i%(n-5)};
        let pid=products[p]["id"].as_str().unwrap();
        let vid=products[p]["variants"][0]["id"].as_str().unwrap();
        let oid=format!("o{i}");
        let rid=format!("r{i}");
        let client=if i%2==0{"c1"}else{"c2"};
        let confirmed=(day-chrono::Duration::days((i%730) as i64)).to_string();
        let item=json!({"productId":pid,"variantId":vid,"quantity":if p==0{1000}else{1},
            "selectionEvidence":{"productId":pid,"variantId":vid,"expression":"이전 확정 표현 1개"}});
        let recipient=json!({"id":rid,"name":"Synthetic recipient","address":"Synthetic address, not real",
            "phone":"fixture-only","message":"Synthetic shipment message"});
        let order=json!({"id":oid,"clientId":client,"confirmedAt":confirmed,"raw":raw,
            "confirmationSnapshot":{"recipients":[{"id":rid,"items":[item]}]}});
        tx.execute("INSERT INTO core_orders VALUES (?1,?2,?3,?4,?4,'',?5)",
            params![oid,i as i64,client,confirmed,order.to_string()]).unwrap();
        tx.execute("INSERT INTO core_recipients VALUES (?1,?2,0,'Synthetic',?3)",
            params![rid,oid,recipient.to_string()]).unwrap();
        for j in 0..2{
            let iid=format!("{rid}-i{j}");
            let mut row=item.clone();row["id"]=json!(iid);
            tx.execute("INSERT INTO core_items VALUES (?1,?2,?3,?4,?5,?6)",
                params![iid,rid,j,pid,vid,row.to_string()]).unwrap();
        }
        state["workflow"]["shipments"].as_array_mut().unwrap().push(
            json!({"orderId":oid,"recipientId":rid,"step":1}));
    }
    tx.execute("INSERT INTO app_state VALUES (1,?1)",[state.to_string()]).unwrap();
    tx.commit().unwrap();
    println!("D14_SQLITE_DB_BYTES {}",std::fs::metadata(path).unwrap().len());
}

#[test]
#[ignore = "D14 SQLite end-to-end benchmark"]
fn recommendation_sqlite_release_scale(){
    use rusqlite::{Connection,OpenFlags};
    use sha2::{Digest,Sha256};
    assert!(!cfg!(debug_assertions));
    let path=std::env::var("D14_DB").expect("D14_DB");
    let mode=std::env::var("D14_SQLITE_MODE").expect("D14_SQLITE_MODE");
    assert!(matches!(mode.as_str(),"full"|"compact"));
    let count=env_count("D14_REQUESTS",5);
    let samples=env_count("D14_SAMPLES",20);
    assert!(count>0&&count<=50&&samples>=20);
    let stale=std::env::var("D14_STALE").as_deref()==Ok("1");
    let open=||{
        let conn=Connection::open_with_flags(&path,OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        conn.execute_batch("PRAGMA query_only=ON; BEGIN DEFERRED;").unwrap();
        conn
    };
    let conn=open();
    let catalog=bando_data_access::read_v2_catalog_snapshot(&conn).unwrap();
    conn.execute_batch("COMMIT").unwrap();
    drop(conn);
    let batch=requests(&catalog,count,stale);
    let rss_before=memory_kib("VmRSS:");
    let mut projection=Vec::new();let mut ranking=Vec::new();let mut total=Vec::new();
    let mut first:Option<Value>=None;
    let mut cold_ms=0.0;
    for i in 0..=samples{
        let start=Instant::now();
        let conn=open();
        let state=if mode=="full"{bando_data_access::read_v2_snapshot(&conn)}
            else{bando_data_access::read_v2_recommendation_snapshot(&conn,"c1")}.unwrap();
        conn.execute_batch("COMMIT").unwrap();drop(conn);
        let read_ms=start.elapsed().as_secs_f64()*1000.0;
        let rank_start=Instant::now();
        let mut payload=json!({"clientId":"c1","requests":batch});
        payload["state"]=state;
        let result=catalog_query_bridge::review_product_recommendations(&payload).unwrap();
        let rank_ms=rank_start.elapsed().as_secs_f64()*1000.0;
        let total_ms=start.elapsed().as_secs_f64()*1000.0;
        if i==0{cold_ms=total_ms;validate(&result,&catalog,count);first=Some(result);}
        else{
            assert_eq!(Some(&result),first.as_ref());
            projection.push(read_ms);ranking.push(rank_ms);total.push(total_ms);
        }
    }
    fn stats(mut v:Vec<f64>)->Value{
        v.sort_by(f64::total_cmp);let n=v.len();
        json!({"median_ms":(v[(n-1)/2]+v[n/2])/2.0,
            "p95_ms":v[(n*95).div_ceil(100)-1],"max_ms":v[n-1]})
    }
    let digest=format!("{:x}",Sha256::digest(serde_json::to_vec(&first.unwrap()).unwrap()));
    println!("D14_SQLITE_RESULT {}",json!({"mode":mode,"products":catalog["products"].as_array().unwrap().len(),
        "orders":env_count("D14_ORDERS",100000),"requests":count,"stale":stale,"samples":samples,
        "db_bytes":std::fs::metadata(path).unwrap().len(),"first_ms":cold_ms,
        "projection":stats(projection),"ranking":stats(ranking),"total":stats(total),
        "rss_before_kib":rss_before,"peak_rss_kib":memory_kib("VmHWM:"),"result_sha256":digest}));
}
