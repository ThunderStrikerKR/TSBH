// Copied only into a disposable CI checkout as an integration test.
// The original and exactly patched readers are compiled into one executable.
#[path="../src/native_workbooks.rs"]
mod baseline;
#[path="../src/p05_native_workbooks_candidate.rs"]
mod candidate;
use rust_xlsxwriter::Workbook;
use serde_json::{json,Value};
use std::{hint::black_box,time::Instant};

fn fixture(rows:u32)->Vec<u8>{
    let mut book=Workbook::new();
    let sheet=book.add_worksheet();
    for col in 0..17u16{
        sheet.write_string(0,col,format!("header-{col}")).unwrap();
    }
    for r in 1..=rows{
        for (col,text) in [(0,"합성 수하인"),(2,"서울 합성 주소"),(3,"02-0000-0000"),
            (4,"010-0000-0000"),(8,"합성 상품 709"),(9,"참고"),(11," 추가 메모 ")]{
            sheet.write_string(r,col,text).unwrap();
        }
        sheet.write_number(r,6,3000.+f64::from(r%5)*500.).unwrap();
        if r%10==0{
            sheet.write_number(r,16,1234567890.+f64::from(r)).unwrap();
        }else{
            sheet.write_string(r,16,format!("{:012}",r)).unwrap();
        }
    }
    book.save_to_buffer().unwrap()
}
fn measure(reader:fn(&str,&[u8])->Result<Value,String>,bytes:&[u8],repeat:usize,expected:&Value)->u64{
    let mut elapsed=0u64;
    for _ in 0..repeat{
        let t=Instant::now();
        let output=black_box(reader("synthetic.xlsx",black_box(bytes)).unwrap());
        elapsed+=t.elapsed().as_nanos() as u64;
        assert_eq!(&output,expected);
        black_box(output);
    }
    elapsed
}
fn median(mut xs:Vec<f64>)->f64{
    xs.sort_by(f64::total_cmp);xs[xs.len()/2]
}
#[test]
fn compare_factory_row_text_reuse(){
    for (rows,repeat) in [(100,5),(1000,3),(10000,1)]{
        let bytes=fixture(rows);
        let expected=baseline::read_factory_reply("synthetic.xlsx",&bytes).unwrap();
        assert_eq!(expected["sourceRowCount"].as_u64(),Some(u64::from(rows)));
        assert_eq!(candidate::read_factory_reply("synthetic.xlsx",&bytes).unwrap(),expected);
        // Warm both implementations outside the measured interval.
        measure(baseline::read_factory_reply,&bytes,1,&expected);
        measure(candidate::read_factory_reply,&bytes,1,&expected);
        let mut a=Vec::new();let mut b=Vec::new();let mut changes=Vec::new();
        for round in 0..9{
            let (x,y)=if round%2==0{
                let x=measure(baseline::read_factory_reply,&bytes,repeat,&expected);
                let y=measure(candidate::read_factory_reply,&bytes,repeat,&expected);(x,y)
            }else{
                let y=measure(candidate::read_factory_reply,&bytes,repeat,&expected);
                let x=measure(baseline::read_factory_reply,&bytes,repeat,&expected);(x,y)
            };
            assert!(x>0&&y>0);
            let change=(y as f64/x as f64-1.)*100.;
            a.push(x as f64/repeat as f64);b.push(y as f64/repeat as f64);changes.push(change);
            println!("P05_SAMPLE={}",json!({"rows":rows,"round":round,"repeat":repeat,"baseline_ns":x,"candidate_ns":y,"change_percent":change,"parity":true}));
        }
        println!("P05_SUMMARY={}",json!({"rows":rows,"pairs":9,"baseline_ns_per_read":median(a),"candidate_ns_per_read":median(b),"paired_change_percent":median(changes.clone()),"faster_pairs":changes.iter().filter(|v|**v<0.).count(),"parity":true}));
    }
}
