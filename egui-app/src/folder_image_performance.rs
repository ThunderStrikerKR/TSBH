//! Opt-in Windows audit of the existing image paths, using only synthetic
//! temporary files and isolated SQLite databases. Not a timing threshold.
use super::{archive_job_at,archive_job_with_removal,fingerprint,remove_verified_source,scan,with_paid_removal};
use eframe::egui::Context;
use std::{collections::HashMap,fs,path::PathBuf,sync::{atomic::AtomicBool,mpsc},time::Instant};
use crate::preview_store::PreviewStore;
use bando_data_access::notification_store as journal;
use serde_json::json;

struct Fixture(PathBuf);
impl Fixture {
    fn new()->Self{
        let p=std::env::temp_dir().join(format!("bando-img-perf-{}",uuid::Uuid::new_v4()));
        fs::create_dir(&p).unwrap();
        Self(p.canonicalize().unwrap())
    }
}
impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}

fn report(label:&str,mut values:Vec<f64>){
    assert_eq!(values.len(),7);
    values.sort_by(f64::total_cmp);
    println!("IMG_PERF {label} n=7 median_ms={:.6} min_ms={:.6} max_ms={:.6} samples_ms={values:?}",
        values[3],values[0],values[6]);
}
fn ms(start:Instant)->f64{start.elapsed().as_secs_f64()*1000.0}

#[test]
#[ignore="explicit isolated performance audit; no default timing gate"]
fn windows_image_lifecycle_costs(){
    let fixture=Fixture::new();
    let root=&fixture.0;
    println!("IMG_PERF scope=windows_local_synthetic build={} warmup=1 repetitions=7",
        if cfg!(debug_assertions){"debug"}else{"release"});
    let store=PreviewStore::image_benchmark_store(root.join("preview"),10_000).unwrap();
    let mut hits=Vec::new();let mut misses=Vec::new();
    for rep in 0..8{
        // Alternate query order to reduce warm-cache ordering bias.
        let mut timed=|hit:bool|{
            let key=if hit{format!("{:064x}",rep)}else{"f".repeat(64)};
            let t=Instant::now();
            assert_eq!(store.folder_image_accepted(&key).unwrap(),hit);
            let elapsed=ms(t);
            if rep>0{if hit{hits.push(elapsed)}else{misses.push(elapsed)}}
        };
        if rep%2==0{timed(true);timed(false)}else{timed(false);timed(true)}
    }
    report("receipt_lookup_hit rows=10000",hits);
    report("receipt_lookup_miss rows=10000",misses);

    for count in [1usize,20,100]{
        let inbox=root.join(format!("scan-{count}"));
        fs::create_dir(&inbox).unwrap();
        let inbox=inbox.canonicalize().unwrap();
        let bitmap=image::RgbaImage::from_pixel(128,128,image::Rgba([127,63,31,255]));
        for i in 0..count{bitmap.save(inbox.join(format!("{i:04}.bmp"))).unwrap();}
        let mut firsts=Vec::new();let mut stable=Vec::new();let mut idle=Vec::new();
        for rep in 0..8{
            let mut seen=HashMap::new();
            let stop=AtomicBool::new(false);
            let (tx,rx)=mpsc::channel();
            let ctx=Context::default();
            let t=Instant::now();
            assert!(scan(&inbox,&mut seen,|_|panic!("first pass must not query receipts"),&stop,&tx,&ctx).unwrap());
            let first_ms=ms(t);
            assert!(rx.try_recv().is_err());
            let mut queries=0;
            let t=Instant::now();
            assert!(!scan(&inbox,&mut seen,|key|{
                queries+=1;store.folder_image_accepted(key)
            },&stop,&tx,&ctx).unwrap());
            let stable_ms=ms(t);
            assert_eq!(queries,count);
            let candidates:Vec<_>=rx.try_iter().map(|item|item.unwrap()).collect();
            assert_eq!(candidates.len(),count);
            let t=Instant::now();
            assert!(!scan(&inbox,&mut seen,|_|panic!("unchanged stamp must not query receipts"),&stop,&tx,&ctx).unwrap());
            let idle_ms=ms(t);
            assert!(rx.try_recv().is_err());
            if rep>0{firsts.push(first_ms);stable.push(stable_ms);idle.push(idle_ms);}
        }
        report(&format!("scan_first files={count}"),firsts);
        report(&format!("scan_stable_hash_and_lookup files={count}"),stable);
        report(&format!("scan_unchanged files={count}"),idle);
    }

    // Use a real on-disk notification journal and the existing archive
    // implementation, including sync, durable progress and verified removal.
    // Payload bytes are synthetic (no OCR/decode or network share measured).
    let conn=rusqlite::Connection::open(root.join("journal.sqlite3")).unwrap();
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;
        CREATE TABLE core_schema(key TEXT,version INTEGER);
        INSERT INTO core_schema VALUES('business-core',2);
        CREATE TABLE app_state(id INTEGER PRIMARY KEY,payload TEXT);
        CREATE TABLE core_orders(id TEXT PRIMARY KEY,client_id TEXT,payload TEXT);
        CREATE TABLE core_clients(id TEXT PRIMARY KEY,payload TEXT);
        CREATE TABLE order_index(id TEXT PRIMARY KEY);
        CREATE TABLE receipt_archive(order_id TEXT PRIMARY KEY);
        INSERT INTO core_orders VALUES('paid','c','{}');").unwrap();
    let state=json!({"workflow":{"shipments":[{"orderId":"paid","step":4}]},"settings":{}});
    conn.execute("INSERT INTO app_state VALUES(1,?1)",[state.to_string()]).unwrap();
    let shared=root.join("shared");fs::create_dir(&shared).unwrap();
    let inbox=root.join("moves");fs::create_dir(&inbox).unwrap();
    let inbox=inbox.canonicalize().unwrap();
    for size in [65_536usize,1_048_576,10_485_760]{
        let bytes=vec![0x5a;size];
        let mut stages=Vec::new();let mut libraries=Vec::new();
        for rep in 0..8{
            let id=format!("synthetic-{size}-{rep}");
            let source=inbox.join(format!("{id}.png"));
            fs::write(&source,&bytes).unwrap();
            let key=fingerprint(&source,&bytes);
            let mut stage=json!({"id":format!("image-processing:{id}"),"source":"발주 이미지",
                "at":"2026-12-01T00:00:00Z","orderId":id,"inbox":inbox,"imageKey":key,
                "sourcePath":source,"phase":"processing","day":"2026-12-01","archivePending":true});
            let t=Instant::now();
            journal::begin_image_archive(&conn,&stage).unwrap();
            archive_job_at(&inbox,&mut stage,|v|journal::update_image_archive(&conn,v)).unwrap();
            stage["archivePending"]=json!(false);
            journal::update_image_archive(&conn,&stage).unwrap();
            let stage_ms=ms(t);
            let staged=PathBuf::from(stage["destination"].as_str().unwrap());
            assert!(!source.exists());assert_eq!(fs::read(&staged).unwrap(),bytes);
            let mut job=json!({"id":format!("image-archive:{id}"),"source":"발주 이미지",
                "at":"2026-12-01T00:00:00Z","orderId":id,"inbox":inbox,"imageKey":key,
                "identityPath":source,"sourcePath":staged,"phase":"library",
                "day":"2026-12-01","client":id,"archivePending":true});
            let t=Instant::now();
            journal::begin_image_archive(&conn,&job).unwrap();
            archive_job_with_removal(&shared,&mut job,|v|journal::update_image_archive(&conn,v),
                |handle,path|with_paid_removal(&conn,"paid",||remove_verified_source(handle,path))).unwrap();
            job["archivePending"]=json!(false);
            journal::update_image_archive(&conn,&job).unwrap();
            let library_ms=ms(t);
            assert!(!staged.exists());
            let dest=PathBuf::from(job["destination"].as_str().unwrap());
            assert_eq!(fs::read(&dest).unwrap(),bytes);
            assert_eq!(journal::image_archive_job(&conn,job["id"].as_str().unwrap()).unwrap(),job);
            fs::remove_file(dest).unwrap();
            if rep>0{stages.push(stage_ms);libraries.push(library_ms);}
        }
        report(&format!("stage_copy_journal bytes={size}"),stages);
        report(&format!("library_copy_journal_paid_guard bytes={size}"),libraries);
    }
}
