//! NTS business registry lookups. Only the explicit modal request can call this service.
use serde_json::{json,Value};
use std::{sync::atomic::{AtomicBool,Ordering},time::{Duration,Instant}};

#[derive(Clone,PartialEq,Eq)]
pub(crate) enum Lookup{
    Status(String),
    Verify(Value),
}
impl Lookup{
    pub(crate) fn number(&self)->&str{
        match self{Self::Status(number)=>number,Self::Verify(request)=>request["b_no"].as_str().unwrap_or("")}
    }
}

const INVALID:&str="국세청 응답 형식을 확인할 수 없습니다.";
pub(crate) fn key_available()->bool{
    std::env::var("NTS_SERVICE_KEY").ok().is_some_and(|s|!s.trim().is_empty())
}

struct Session<'a>{
    client:reqwest::blocking::Client,
    key:String,
    cancelled:&'a AtomicBool,
    started:Instant,
}
impl<'a> Session<'a>{
    fn new(cancelled:&'a AtomicBool)->Result<Self,String>{
        let key=std::env::var("NTS_SERVICE_KEY").ok().filter(|s|!s.trim().is_empty())
            .ok_or("국세청 API 인증키가 설정되지 않았습니다.")?;
        let client=reqwest::blocking::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5)).timeout(Duration::from_secs(25))
            .build().map_err(|_|"국세청 연결을 초기화하지 못했습니다.")?;
        Ok(Self{client,key,cancelled,started:Instant::now()})
    }
    fn post(&self,path:&str,body:&Value)->Result<Value,String>{
        if self.cancelled.load(Ordering::Relaxed){return Err("조회가 취소되었습니다.".into());}
        let remaining=Duration::from_secs(60).saturating_sub(self.started.elapsed());
        if remaining.is_zero(){return Err("국세청 전체 조회 시간이 초과되었습니다.".into());}
        let url=match path{
        "status"=>"https://api.odcloud.kr/api/nts-businessman/v1/status",
        "validate"=>"https://api.odcloud.kr/api/nts-businessman/v1/validate",
        _=>return Err(INVALID.into()),
    };
    let response=self.client.post(url).query(&[("serviceKey",self.key.trim()),("returnType","JSON")])
        .timeout(remaining.min(Duration::from_secs(25))).json(body).send().map_err(|e|if e.is_timeout(){"국세청 조회 시간이 초과되었습니다."}
            else{"국세청에 연결하지 못했습니다."})?;
    let status=response.status().as_u16();
    match status{
        200=>{},
        401|403=>return Err("국세청 API 인증 또는 접근 권한을 확인하세요.".into()),
        429=>return Err("국세청 API 호출 한도를 확인하세요.".into()),
        400|411|413=>return Err("국세청 API 요청 형식이 올바르지 않습니다.".into()),
        500..=599=>return Err("국세청 서비스 오류입니다.".into()),
        _=>return Err(format!("국세청 API 요청 실패 (HTTP {status})")),
    }
        response.json().map_err(|e|if e.is_timeout(){"국세청 조회 시간이 초과되었습니다."}
            else{INVALID}.into())
    }
}
fn one_row<'a>(response:&'a Value,number:&str)->Result<&'a Value,String>{
    if response["status_code"]!="OK"||response["request_cnt"].as_u64()!=Some(1){
        return Err(INVALID.into());
    }
    let data=response["data"].as_array().filter(|a|a.len()==1).ok_or(INVALID)?;
    let row=&data[0];
    if row["b_no"].as_str()!=Some(number){return Err(INVALID.into());}
    Ok(row)
}
fn optional_text(row:&Value,key:&str)->Result<Value,String>{
    match row.get(key){
        None|Some(Value::Null)=>Ok(Value::Null),
        Some(Value::String(s)) if s.trim().is_empty()=>Ok(Value::Null),
        Some(Value::String(s))=>Ok(json!(s)),
        _=>Err(INVALID.into()),
    }
}
fn optional_date(row:&Value,key:&str)->Result<Value,String>{
    let value=optional_text(row,key)?;
    let Some(raw)=value.as_str()else{return Ok(Value::Null)};
    if raw.len()!=8||!raw.bytes().all(|b|b.is_ascii_digit()){return Err(INVALID.into());}
    Ok(json!(bando_data_access::business_date(raw).ok_or(INVALID)?))
}
fn status_row(row:&Value,number:&str,checked_at:&str,match_count:Option<u64>)->Result<Value,String>{
    if row["b_no"].as_str()!=Some(number){return Err(INVALID.into());}
    let not_found=matches!(row["tax_type"].as_str(),
        Some("국세청에 등록되지 않은 사업자등록번호입니다"|"국세청에 등록되지 않은 사업자등록번호입니다."));
    // Historical NTS responses omit match_cnt for a zero-match lookup.
    // Accept absence only with the exact not-found message and empty status.
    if matches!(match_count,None|Some(0))&&not_found{
        for key in ["b_stt","b_stt_cd","tax_type_cd","end_dt","utcc_yn","tax_type_change_dt","invoice_apply_dt","rbf_tax_type","rbf_tax_type_cd"]{
            if !optional_text(row,key)?.is_null(){return Err(INVALID.into());}
        }
        return Ok(json!({"result":"notFound","checkedAt":checked_at}));
    }
    if match_count!=Some(1)||not_found{return Err(INVALID.into());}
    let flag=optional_text(row,"utcc_yn")?;
    let closure=match flag.as_str(){
        Some("Y")=>json!(true),
        Some("N")=>json!(false),
        None=>Value::Null,
        Some(_)=>return Err(INVALID.into()),
    };
    let result=json!({"result":"found","checkedAt":checked_at,
        "statusCode":optional_text(row,"b_stt_cd")?,"statusName":optional_text(row,"b_stt")?,
        "taxTypeCode":optional_text(row,"tax_type_cd")?,"taxTypeName":optional_text(row,"tax_type")?,
        "closedDate":optional_date(row,"end_dt")?,"unitTaxClosure":closure,
        "taxTypeChangeDate":optional_date(row,"tax_type_change_dt")?,
        "invoiceApplyDate":optional_date(row,"invoice_apply_dt")?,
        "previousTaxTypeCode":optional_text(row,"rbf_tax_type_cd")?,
        "previousTaxTypeName":optional_text(row,"rbf_tax_type")?});
    if !bando_data_access::business_status_response_valid(&result){return Err(INVALID.into());}
    Ok(result)
}
fn echo_matches(row:&Value,request:&Value)->bool{
    let Some(echo)=row["request_param"].as_object()else{return false};
    let Some(sent)=request.as_object()else{return false};
    sent.iter().all(|(k,v)|echo.get(k)==Some(v))&&echo.iter().all(|(k,v)|
        sent.get(k)==Some(v)||v.as_str()==Some(""))
}
fn run_single(session:&Session<'_>,lookup:&Lookup)->Result<Value,String>{
    let number=lookup.number();
    if number.len()!=10||!number.bytes().all(|b|b.is_ascii_digit()){return Err("사업자등록번호를 확인하세요.".into());}
    match lookup{
        Lookup::Status(number)=>{
            let response=session.post("status",&json!({"b_no":[number]}))?;
            let row=one_row(&response,number)?;
            let checked=chrono::Utc::now().to_rfc3339();
            let match_count=match response.get("match_cnt"){
                None=>None,
                Some(value)=>Some(value.as_u64().ok_or(INVALID)?),
            };
            let status=status_row(row,number,&checked,match_count)?;
            Ok(json!({"registrationNo":number,"status":status}))
        }
        Lookup::Verify(request)=>{
            let response=session.post("validate",&json!({"businesses":[request]}))?;
            let row=one_row(&response,number)?;
            if !echo_matches(row,request){return Err(INVALID.into());}
            let checked=chrono::Utc::now().to_rfc3339();
            let (fields,digest)=bando_data_access::business_verification_binding(request);
            let valid_count=match response.get("valid_cnt"){
                None=>None,
                Some(value)=>Some(value.as_u64().ok_or(INVALID)?),
            };
            let result=match (row["valid"].as_str(),valid_count){
                (Some("01"),Some(1))=>"matched",
                (Some("02"),None|Some(0))=>"notMatched",
                _=>return Err(INVALID.into()),
            };
            let verification=json!({"result":result,"checkedAt":checked,"fields":fields,"requestDigest":digest});
            let mut info=json!({"registrationNo":number,"verification":verification});
            if result=="matched"{info["status"]=status_row(&row["status"],number,&checked,Some(1))?;}
            Ok(info)
        }
    }
}


// Diagnose only values explicitly supplied by the user. The original full
// verification remains the sole persisted result; probes cannot approve it.
pub(crate) fn run(lookup:Lookup,cancelled:&AtomicBool)->Result<Value,String>{
    let session=Session::new(cancelled)?;
    let mut info=run_single(&session,&lookup)?;
    let Lookup::Verify(request)=lookup else{return Ok(info)};
    if info["verification"]["result"]!="notMatched"{return Ok(info);}
    let mut base=json!({});
    for key in ["b_no","start_dt","p_nm"]{base[key]=request[key].clone();}
    let mut failures=Vec::new();
    let mut diagnose=||->Result<(),String>{
        let core=run_single(&session,&Lookup::Verify(base.clone()))?;
        if core["verification"]["result"]=="notMatched"{
            failures.extend(["registrationNo","representative","openingDate"]);
            return Ok(());
        }
        for (api,field) in [("b_nm","name"),("b_adr","address"),("b_sector","industry"),("b_type","category")]{
            if let Some(value)=request.get(api){
                let mut probe=base.clone();
                probe[api]=value.clone();
                // The original full request already failed; do not repeat it.
                if probe==request{
                    failures.push(field);
                    continue;
                }
                let result=run_single(&session,&Lookup::Verify(probe))?;
                if result["verification"]["result"]=="notMatched"{failures.push(field);}
            }
        }
        Ok(())
    };
    if let Err(error)=diagnose(){info["diagnosticError"]=json!(error);}
    info["mismatchFields"]=json!(failures);
    Ok(info)
}
