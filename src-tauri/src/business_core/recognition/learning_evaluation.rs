//! Selective port of the retired P07 math and paired governance policy
//! (0f7610b6ec1b). No legacy classifier, proxy score, context fallback,
//! model registry, or operational decision authority is restored.
//! Inputs must be same-candidate distributions from the current engine.
//! The caller is responsible for authoritative source/replay verification.
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet};
const MIN_CALIBRATION_ORDERS:usize=5;
const MIN_BLEND_ORDERS:usize=10;
const SHADOW_TEMPERATURES:[f64;5]=[1.0,0.5,0.75,1.5,2.0];
const SHADOW_SMOOTHING:[f64;5]=[0.0,0.01,0.05,0.10,0.20];

struct ShadowCalibrationSample{distribution:Vec<f64>,actual:usize}
struct BlendSample{legacy:Vec<f64>,shadow:Vec<f64>,actual:usize}
fn shadow_transform(raw:&[f64],temperature:f64,smoothing:f64)->Vec<f64>{
    let power=raw.iter().map(|p|p.powf(1.0/temperature)).collect::<Vec<_>>();
    let sum=power.iter().sum::<f64>();
    let uniform=smoothing/raw.len() as f64;
    power.into_iter().map(|p|(1.0-smoothing)*p/sum+uniform).collect()
}
fn multiclass_brier(p:&[f64],actual:usize)->f64{
    p.iter().enumerate().map(|(i,x)|(x-if i==actual{1.0}else{0.0}).powi(2)).sum()
}
#[derive(Default)]
struct ShadowFit{orders:usize,losses:[f64;25]}
impl ShadowFit{
    fn add_order(&mut self,samples:&[ShadowCalibrationSample]){
        if samples.is_empty(){return;}
        self.orders+=1;
        let mut sums=[0.0;25];
        for v in samples{
            for (i,t) in SHADOW_TEMPERATURES.iter().enumerate(){
                let power=v.distribution.iter().map(|p|p.powf(1.0/t)).collect::<Vec<_>>();
                let total=power.iter().sum::<f64>();
                for (j,s) in SHADOW_SMOOTHING.iter().enumerate(){
                    let uniform=s/power.len() as f64;
                    sums[i*5+j]+=power.iter().enumerate().map(|(k,p)|
                        ((1.0-s)*p/total+uniform-if k==v.actual{1.0}else{0.0}).powi(2)).sum::<f64>();
                }
            }
        }
        for (loss,sum) in self.losses.iter_mut().zip(sums){*loss+=sum/samples.len() as f64;}
    }
    fn parameters(&self)->Option<(f64,f64)>{
        if self.orders<MIN_CALIBRATION_ORDERS{return None;}
        // Prefer identity on exact ties. No tuning on evaluation orders.
        let mut best=0;
        for i in 1..self.losses.len(){
            if self.losses[i]+1e-10<self.losses[best]{best=i;}
        }
        Some((SHADOW_TEMPERATURES[best/5],SHADOW_SMOOTHING[best%5]))
    }
}

fn blend_distribution(a:&[f64],b:&[f64],w:f64)->Vec<f64>{
    a.iter().zip(b).map(|(x,y)|(1.0-w)*x+w*y).collect()
}
#[derive(Default)]
struct BlendFit{orders:usize,loss:[f64;11]}
impl BlendFit{
    fn add_order(&mut self,samples:&[BlendSample]){
        if samples.is_empty(){return;}
        self.orders+=1;
        for (i,loss) in self.loss.iter_mut().enumerate(){
            let w=i as f64/10.0;
            *loss+=samples.iter().map(|s|s.legacy.iter().zip(&s.shadow).enumerate().map(|(j,(a,b))|
                ((1.0-w)*a+w*b-if j==s.actual{1.0}else{0.0}).powi(2)).sum::<f64>())
                .sum::<f64>()/samples.len() as f64;
        }
    }
    fn weight(&self)->Option<f64>{
        if self.orders<MIN_BLEND_ORDERS{return None;}
        let mut best=0;
        for i in 1..11{if self.loss[i]+1e-10<self.loss[best]{best=i;}}
        Some(best as f64/10.0)
    }
}

fn governance_alpha(look:u64)->f64{
    // Per-monitoring-episode alpha budget: sum 1/(k(k+1)) = 1.
    // Four simultaneous one-sided/two-sided summaries per look.
    0.05/(4.0*look.max(1) as f64*(look.max(1) as f64+1.0))
}
fn governance_verdict(report:&Value,alpha:f64)->&'static str{
    if report["status"]!="paired_model_replay_diagnostic_only"||report["currentSourceDigestsVerified"]!=true||
        report["sameFrozenInputs"]!=true||report["missingOrInactiveOrders"]!=0||
        report["inferencePolicyVersion"]!=1||report["inferenceAlpha"].as_f64()!=Some(alpha){return "insufficient";}
    let get=|label:&str,min:u64|->Option<(f64,f64,u64,u64)>{
        let mut rows=report["groups"].as_array()?.iter().filter(|r|r["sourceKind"]=="all"&&r["legacyRoute"]=="all"&&
            r["contextLevel"]=="all"&&r["labelKind"]==label);
        let m=&rows.next()?["metrics"];
        if rows.next().is_some()||m["pairedOrders"].as_u64()?<min||m["pairedCoverage"].as_f64()?<0.8{return None;}
        let old=m["fallbackBaselineAgreement"].as_f64()?;let new=m["fallbackCandidateAgreement"].as_f64()?;
        let paired=m["pairedDelta"].as_f64()?;
        if ![old,new,paired].iter().all(|v|v.is_finite()){return None;}
        Some((new-old,paired,m["baselineOnlyAgrees"].as_u64()?,m["candidateOnlyAgrees"].as_u64()?))
    };
    let Some((u,up,ul,uw))=get("unchanged_proxy",30)else{return "insufficient";};
    let Some((c,cp,cl,cw))=get("explicit_correction",10)else{return "insufficient";};
    let inf=|label:&str,key:&str,field:&str|->Option<f64>{
        let m=report["groups"].as_array()?.iter().find(|r|r["sourceKind"]=="all"&&r["legacyRoute"]=="all"&&
            r["contextLevel"]=="all"&&r["labelKind"]==label)?;
        let v=&m["metrics"][key];
        if v["alpha"].as_f64()!=Some(alpha){return None;}
        v[field].as_f64().filter(|x|x.is_finite()&&(0.0..=1.0).contains(x))
    };
    let bound=|label:&str,key:&str,side:&str|->Option<f64>{
        let m=report["groups"].as_array()?.iter().find(|r|r["sourceKind"]=="all"&&r["legacyRoute"]=="all"&&
            r["contextLevel"]=="all"&&r["labelKind"]==label)?;
        let v=&m["metrics"][key];
        if v["alpha"].as_f64()!=Some(alpha){return None;}
        v["orderMeanInterval"][side].as_f64().filter(|x|x.is_finite()&&(-1.0..=1.0).contains(x))
    };
    let harmed=|label:&str|["fallbackOrderInference","pairedOrderInference"].iter().all(|key|
        bound(label,key,"upper").is_some_and(|x|x<0.0)&&
        inf(label,key,"oneSidedDeteriorationSignP").is_some_and(|p|p<=alpha));
    if (u<=-0.02&&ul>=uw.saturating_add(3)&&harmed("unchanged_proxy"))||
        (c<=-0.10&&cl>=cw.saturating_add(3)&&harmed("explicit_correction")){return "rollback";}
    let safe= ["fallbackOrderInference","pairedOrderInference"].iter().all(|key|
        inf("unchanged_proxy",key,"orderHarmUpper").is_some_and(|x|x<=0.05));
    let superior=["fallbackOrderInference","pairedOrderInference"].iter().all(|key|
        bound("explicit_correction",key,"lower").is_some_and(|x|x>0.0)&&
        inf("explicit_correction",key,"oneSidedImprovementSignP").is_some_and(|p|p<=alpha));
    if safe&&superior&&u>=-1e-10&&up>=-1e-10&&c>=0.05-1e-10&&cp>=0.05-1e-10&&cw>=cl.saturating_add(3){return "promote";}
    if safe&&u>=-1e-10&&up>=-1e-10&&c>=-1e-10&&cp>=-1e-10{return "stable";}
    "insufficient"
}

fn valid_distribution(v:&[f64],n:usize)->bool{
    n>=2&&n<=4097&&v.len()==n&&v.iter().all(|p|p.is_finite()&&(0.0..=1.0).contains(p))
        &&(v.iter().sum::<f64>()-1.0).abs()<1e-8
}
fn distribution(v:&Value,n:usize)->Option<Vec<f64>>{
    let p=v.as_array()?.iter().map(Value::as_f64).collect::<Option<Vec<_>>>()?;
    valid_distribution(&p,n).then_some(p)
}
fn date(v:&Value)->Option<chrono::DateTime<chrono::FixedOffset>>{
    chrono::DateTime::parse_from_rfc3339(v.as_str()?).ok()
}
fn pattern_key(v:&Value)->Option<String>{
    let roles=v["roles"].as_array()?;
    if !matches!(v["version"].as_u64(),Some(1|2))||roles.is_empty()||roles.len()>4096
        ||!roles.iter().all(|r|r.as_u64().is_some_and(|n|n>0&&n<=31)){return None;}
    Some(json!({"version":v["version"],"roles":roles}).to_string())
}
struct Record{base:Vec<f64>,learned:Vec<f64>,actual:usize}
fn records(order:&Value)->Option<Vec<Record>>{
    let mut out=Vec::new();
    let mut sources=BTreeSet::new();
    for r in order["records"].as_array()?{
        let source=r["sourceId"].as_str().filter(|s|!s.is_empty())?;
        if !sources.insert(source){return None;}
        let ids=r["candidateIds"].as_array()?;
        let unique=ids.iter().map(|v|v.as_str().filter(|s|!s.is_empty()))
            .collect::<Option<BTreeSet<_>>>()?;
        if unique.len()!=ids.len()||ids.is_empty(){return None;}
        // Last bin is outside/unrepresented; never a selectable candidate.
        let n=ids.len()+1;
        let actual=r["actualCandidateId"].as_str().filter(|s|!s.is_empty())?;
        let actual=ids.iter().position(|v|v.as_str()==Some(actual)).unwrap_or(ids.len());
        let base=distribution(&r["basic"],n)?;
        let learned=distribution(&r["learned"],n)?;
        out.push(Record{base,learned,actual});
    }
    (!out.is_empty()&&out.len()<=4096).then_some(out)
}
/// Chronological phases per exact pattern. The first phase trains upstream;
/// subsequent phases independently fit both calibration transforms, then
/// the mix, then evaluate. A label crossing a boundary cannot enter an
/// earlier phase. No global minimum or shared pattern denominator.
fn fit_pattern(orders:&[&Value])->Result<Value,String>{
    let mut timed=Vec::new();
    for o in orders{
        let start=date(&o["analysisAt"]).ok_or("분석 시각 오류")?;
        let confirmed=date(&o["confirmedAt"]).ok_or("확정 시각 오류")?;
        if start>=confirmed{return Err("학습 시각 순서 오류".into());}
        timed.push((start,confirmed,*o));
    }
    timed.sort_by_key(|(start,_,_)|*start);
    let n=timed.len();
    let insufficient=||json!({"status":"insufficient","weight":0.0,"orders":n});
    // Port the old chronological cutoff idea, with an explicit training
    // phase before calibration. These fractions are diagnostic only.
    if n<25{return Ok(insufficient());}
    let cal_at=timed[n*2/5].0;
    let mix_at=timed[n*3/5].0;
    let test_at=timed[n*4/5].0;
    if !(timed[0].0<cal_at&&cal_at<mix_at&&mix_at<test_at){return Ok(insufficient());}
    let mut train=0;let mut calibration=Vec::new();let mut mixing=Vec::new();let mut test=Vec::new();
    let mut excluded=0;
    for (start,confirmed,o) in timed{
        if start<cal_at{if confirmed<cal_at{train+=1;}else{excluded+=1;}continue;}
        let (phase,end)=if start<mix_at{(&mut calibration,Some(mix_at))}
            else if start<test_at{(&mut mixing,Some(test_at))}else{(&mut test,None)};
        if end.is_some_and(|t|confirmed>=t){excluded+=1;continue;}
        // Training evidence and source verification remain an upstream
        // obligation. Never claim these supplied vectors are calibrated
        // operational probabilities or certified historical predictions.
        let cutoff=date(&o["trainingCutoff"]).ok_or("학습 자료 기준 시각 누락")?;
        if cutoff>cal_at||cutoff>=start{return Err("후속 학습 자료 혼입".into());}
        phase.push(records(o).ok_or("공통 후보 분포 오류")?);
    }
    if train==0||calibration.len()<MIN_CALIBRATION_ORDERS||mixing.len()<MIN_BLEND_ORDERS||test.is_empty(){
        return Ok(insufficient());
    }
    let mut basic=ShadowFit::default();let mut learned=ShadowFit::default();
    for order in &calibration{
        let samples=|side:bool|order.iter().map(|r|ShadowCalibrationSample{
            distribution:if side{r.learned.clone()}else{r.base.clone()},actual:r.actual}).collect::<Vec<_>>();
        basic.add_order(&samples(false));learned.add_order(&samples(true));
    }
    let (bt,bs)=basic.parameters().ok_or("기본 보정 표본 부족")?;
    let (lt,ls)=learned.parameters().ok_or("학습 보정 표본 부족")?;
    let calibrated=|order:&Vec<Record>|order.iter().map(|r|BlendSample{
        legacy:shadow_transform(&r.base,bt,bs),shadow:shadow_transform(&r.learned,lt,ls),
        actual:r.actual}).collect::<Vec<_>>();
    let mut fit=BlendFit::default();
    for order in &mixing{fit.add_order(&calibrated(order));}
    let w=fit.weight().ok_or("결합 표본 부족")?;
    let mut losses=[0.0;3];
    for order in &test{
        let samples=calibrated(order);
        for s in &samples{
            losses[0]+=multiclass_brier(&s.legacy,s.actual)/samples.len() as f64;
            losses[1]+=multiclass_brier(&s.shadow,s.actual)/samples.len() as f64;
            losses[2]+=multiclass_brier(&blend_distribution(&s.legacy,&s.shadow,w),s.actual)/samples.len() as f64;
        }
    }
    let losses=losses.map(|x|x/test.len() as f64);
    Ok(json!({"status":"fit_diagnostic_only","weight":w,"basicCalibration":[bt,bs],
        "learnedCalibration":[lt,ls],"trainingOrders":train,"calibrationOrders":calibration.len(),
        "weightOrders":mixing.len(),"testOrders":test.len(),"excludedBoundaryOrders":excluded,
        "testMacroBrier":losses,"phaseCutoffs":[cal_at.to_rfc3339(),mix_at.to_rfc3339(),test_at.to_rfc3339()]}))
}
pub(super) fn evaluate(payload:&Value)->Result<Value,String>{
    let orders=payload["orders"].as_array().ok_or("평가 주문 목록 누락")?;
    if orders.len()>250{return Err("평가 주문 한도 초과".into());}
    let mut ids=BTreeSet::new();let mut groups=BTreeMap::<String,Vec<&Value>>::new();
    for o in orders{
        let id=o["id"].as_str().filter(|s|!s.is_empty()).ok_or("주문 ID 누락")?;
        if !ids.insert(id){return Err("중복 평가 주문".into());}
        let key=pattern_key(&o["pattern"]).ok_or("패턴 규격 오류")?;
        groups.entry(key).or_default().push(o);
    }
    let mut results=Vec::new();
    for (key,orders) in groups{
        results.push(json!({"pattern":serde_json::from_str::<Value>(&key).map_err(|e|e.to_string())?,
            "fit":fit_pattern(&orders)?}));
    }
    Ok(json!({"status":"diagnostic_only","sourceProvenanceVerified":false,
        "eligibleForAutomaticDecision":false,"decisionChanged":false,"patterns":results}))
}
// The retired paired gate is retained as a pure diagnostic policy only.
// No registry pointer is modified; a supplied report is not proof.
pub(super) fn governance(payload:&Value)->Result<Value,String>{
    let look=payload["look"].as_u64().filter(|n|*n>0).ok_or("검증 차수 오류")?;
    let verdict=governance_verdict(&payload["report"],governance_alpha(look));
    Ok(json!({"status":"diagnostic_only","verdict":verdict,
        "eligibleForAutomaticDecision":false,"decisionChanged":false}))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn imported_blend_grid_prefers_basic_on_tie(){
        let s=||BlendSample{legacy:vec![0.7,0.3,0.0],shadow:vec![0.7,0.3,0.0],actual:0};
        let mut f=BlendFit::default();f.add_order(&(0..100).map(|_|s()).collect::<Vec<_>>());
        assert!(f.weight().is_none());for _ in 1..10{f.add_order(&[s()]);}
        assert_eq!(f.weight(),Some(0.0));
        let mut f=BlendFit::default();
        for _ in 0..10{f.add_order(&[BlendSample{legacy:vec![0.1,0.9,0.0],
            shadow:vec![0.9,0.05,0.05],actual:0}]);}
        assert_eq!(f.weight(),Some(1.0));
    }
    fn fixture(prefix:&str,role:u16,n:usize)->Vec<Value>{
        let zero=chrono::DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z").unwrap();
        (0..n).map(|i|{
            let at=zero+chrono::Duration::days(i as i64+1);
            json!({"id":format!("{prefix}{i}"),"pattern":{"version":2,"roles":[role]},
                "analysisAt":at.to_rfc3339(),"confirmedAt":(at+chrono::Duration::hours(1)).to_rfc3339(),
                "trainingCutoff":zero.to_rfc3339(),"records":[{"sourceId":"s","candidateIds":["a","b"],
                    "actualCandidateId":"a","basic":[0.2,0.7,0.1],"learned":[0.9,0.05,0.05]}]})
        }).collect()
    }
    #[test]
    fn pattern_fit_isolated_and_holdout_does_not_tune(){
        let a=fixture("a",1,60);let b=fixture("b",2,60);
        let only=evaluate(&json!({"orders":a})).unwrap();
        assert_eq!(only["patterns"][0]["fit"]["status"],"fit_diagnostic_only");
        let mut both=a.clone();both.extend(b);
        assert_eq!(evaluate(&json!({"orders":both})).unwrap()["patterns"][0],only["patterns"][0]);
        let mut changed=a.clone();
        for o in &mut changed[48..]{o["records"][0]["actualCandidateId"]=json!("b");}
        let next=evaluate(&json!({"orders":changed})).unwrap();
        for key in ["weight","basicCalibration","learnedCalibration"]{
            assert_eq!(next["patterns"][0]["fit"][key],only["patterns"][0]["fit"][key]);
        }
        assert_ne!(next["patterns"][0]["fit"]["testMacroBrier"],only["patterns"][0]["fit"]["testMacroBrier"]);
    }
    #[test]
    fn rejects_future_training_duplicate_orders_and_invalid_distribution(){
        let a=fixture("a",1,60);
        let mut b=a.clone();b[24]["trainingCutoff"]=b[24]["confirmedAt"].clone();
        assert!(evaluate(&json!({"orders":b})).is_err());
        let mut b=a.clone();b.push(a[0].clone());assert!(evaluate(&json!({"orders":b})).is_err());
        let mut b=a.clone();b[24]["records"][0]["basic"]=json!([0.5,0.5,0.5]);
        assert!(evaluate(&json!({"orders":b})).is_err());
        assert_eq!(evaluate(&json!({"orders":fixture("b",2,5)})).unwrap()["patterns"][0]["fit"]["weight"],0.0);
    }
    #[test]
    fn governance_does_not_activate_unverified_report(){
        let r=governance(&json!({"look":1,"report":{}})).unwrap();
        assert_eq!(r["verdict"],"insufficient");assert_eq!(r["decisionChanged"],false);
    }
}
