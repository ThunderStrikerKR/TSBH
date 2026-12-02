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
fn date(v:&Value)->Option<chrono::DateTime<chrono::FixedOffset>>{
    chrono::DateTime::parse_from_rfc3339(v.as_str()?).ok()
}
fn pattern_key(v:&Value)->Option<String>{
    let roles=v["roles"].as_array()?;
    if !matches!(v["version"].as_u64(),Some(1|2))||roles.is_empty()||roles.len()>4096
        ||!roles.iter().all(|r|r.as_u64().is_some_and(|n|n>0&&n<=31)){return None;}
    Some(json!({"version":v["version"],"roles":roles}).to_string())
}
#[derive(Default)]
struct ModelPairCounts{
    eligible:u64,baseline_covered:u64,candidate_covered:u64,paired:u64,
    both_agree:u64,baseline_only:u64,candidate_only:u64,both_disagree:u64,
    fallback_baseline_agrees:u64,fallback_candidate_agrees:u64,
    orders:u64,paired_orders:u64,macro_baseline:f64,macro_candidate:f64,
    order_deltas:Vec<f64>,paired_order_deltas:Vec<f64>,
}
// Each observation is a whole-order mean in [-1,1]. Hoeffding does
// not assume normally distributed errors or independent lines in an order.
fn order_delta_interval(values:&[f64],alpha:f64)->Value{
    if values.is_empty()||!(0.0..1.0).contains(&alpha){
        return json!({"orders":values.len(),"mean":null,"lower":null,"upper":null});
    }
    let n=values.len() as f64;
    let mean=values.iter().sum::<f64>()/n;
    let radius=(2.0*(2.0/alpha).ln()/n).sqrt();
    json!({"orders":values.len(),"mean":mean,"lower":(mean-radius).max(-1.0),
        "upper":(mean+radius).min(1.0),"confidenceLevel":1.0-alpha,
        "method":"bounded_order_mean_hoeffding_two_sided",
        "assumes_independent_orders":true})
}
// Exact binomial tail evaluated in log space, including n=250.
fn binomial_tail(n:usize,k:usize,p:f64,upper:bool)->f64{
    if p<=0.0{return if if upper{0>=k}else{0<=k}{1.0}else{0.0};}
    if p>=1.0{return if if upper{n>=k}else{n<=k}{1.0}else{0.0};}
    let mut log_choose=0.0;let mut sum=0.0;
    let log_p=p.ln();let log_q=(-p).ln_1p();
    for i in 0..=n{
        if (upper&&i>=k)||(!upper&&i<=k){
            sum+=(log_choose+i as f64*log_p+(n-i) as f64*log_q).exp();
        }
        if i<n{log_choose+=((n-i) as f64).ln()-((i+1) as f64).ln();}
    }
    sum.clamp(0.0,1.0)
}
// One-sided exact upper confidence bound for the probability that an
// entire order's mean agreement deteriorates, not a field-level error rate.
fn order_harm_upper(n:usize,harm:usize,alpha:f64)->Option<f64>{
    if n==0||harm>n||!(0.0..1.0).contains(&alpha){return None;}
    if harm==n{return Some(1.0);}
    let (mut lo,mut hi)=(0.0,1.0);
    for _ in 0..60{
        let mid=(lo+hi)/2.0;
        if binomial_tail(n,harm,mid,false)>alpha{lo=mid;}else{hi=mid;}
    }
    Some(hi)
}
fn order_inference(values:&[f64],alpha:f64)->Value{
    let wins=values.iter().filter(|v|**v>1e-10).count();
    let losses=values.iter().filter(|v|**v< -1e-10).count();
    let discordant=wins+losses;
    json!({"orderMeanInterval":order_delta_interval(values,alpha),
        "improvedOrders":wins,"worsenedOrders":losses,"tiedOrders":values.len()-discordant,
        "oneSidedImprovementSignP":(discordant>0).then(||binomial_tail(discordant,wins,0.5,true)),
        "oneSidedDeteriorationSignP":(discordant>0).then(||binomial_tail(discordant,losses,0.5,true)),
        "orderHarmUpper":order_harm_upper(values.len(),losses,alpha),
        "alpha":alpha,"representativeLabelsVerified":false})
}
impl ModelPairCounts{
    fn observe(&mut self,old:&str,actual:&str,a:Option<&str>,b:Option<&str>){
        self.eligible+=1;
        self.baseline_covered+=u64::from(a.is_some());self.candidate_covered+=u64::from(b.is_some());
        self.fallback_baseline_agrees+=u64::from(a.unwrap_or(old)==actual);
        self.fallback_candidate_agrees+=u64::from(b.unwrap_or(old)==actual);
        if let (Some(a),Some(b))=(a,b){
            self.paired+=1;
            match (a==actual,b==actual){
                (true,true)=>self.both_agree+=1,(true,false)=>self.baseline_only+=1,
                (false,true)=>self.candidate_only+=1,(false,false)=>self.both_disagree+=1,
            }
        }
    }
    fn merge_order(&mut self,o:Self){
        if o.eligible==0{return;}
        self.orders+=1;self.eligible+=o.eligible;self.baseline_covered+=o.baseline_covered;
        self.candidate_covered+=o.candidate_covered;self.paired+=o.paired;
        self.both_agree+=o.both_agree;self.baseline_only+=o.baseline_only;
        self.candidate_only+=o.candidate_only;self.both_disagree+=o.both_disagree;
        self.fallback_baseline_agrees+=o.fallback_baseline_agrees;
        self.fallback_candidate_agrees+=o.fallback_candidate_agrees;
        self.order_deltas.push((o.fallback_candidate_agrees as f64-o.fallback_baseline_agrees as f64)/o.eligible as f64);
        if o.paired>0{
            self.paired_order_deltas.push((o.candidate_only as f64-o.baseline_only as f64)/o.paired as f64);
            self.paired_orders+=1;
            self.macro_baseline+=(o.both_agree+o.baseline_only) as f64/o.paired as f64;
            self.macro_candidate+=(o.both_agree+o.candidate_only) as f64/o.paired as f64;}
    }
    fn wire(&self)->Value{
        let div=|v:f64,n:u64|(n>0).then(||v/n as f64);
        json!({"eligibleObservations":self.eligible,"baselineCovered":self.baseline_covered,
            "candidateCovered":self.candidate_covered,"pairedObservations":self.paired,
            "pairedCoverage":div(self.paired as f64,self.eligible),
            "bothAgree":self.both_agree,"baselineOnlyAgrees":self.baseline_only,
            "candidateOnlyAgrees":self.candidate_only,"bothDisagree":self.both_disagree,
            "baselineAgreement":div((self.both_agree+self.baseline_only) as f64,self.paired),
            "candidateAgreement":div((self.both_agree+self.candidate_only) as f64,self.paired),
            "pairedDelta":div(self.candidate_only as f64-self.baseline_only as f64,self.paired),
            "fallbackBaselineAgreement":div(self.fallback_baseline_agrees as f64,self.eligible),
            "fallbackCandidateAgreement":div(self.fallback_candidate_agrees as f64,self.eligible),
            "independentOrders":self.orders,"pairedOrders":self.paired_orders,
            "orderMacroBaselineAgreement":div(self.macro_baseline,self.paired_orders),
            "orderMacroCandidateAgreement":div(self.macro_candidate,self.paired_orders)})
    }
    fn wire_with_inference(&self,alpha:f64)->Value{
        let mut v=self.wire();
        v["fallbackOrderInference"]=order_inference(&self.order_deltas,alpha);
        v["pairedOrderInference"]=order_inference(&self.paired_order_deltas,alpha);
        v
    }
}
// Same frozen observation contract as D01-D04, not a second classifier.
// Old support mass budget (P05, ratio 3) retained for diagnostic comparison
// only. Negative correction evidence is not counted as positive mass.
const SUPPORT_RATIO:f64=3.0;
type Key=(String,String);
type Mass=BTreeMap<String,f64>;
struct Label{source:(u64,u64),key:Key,old:String,actual:String,corrected:bool}
struct Order<'a>{id:&'a str,start:chrono::DateTime<chrono::FixedOffset>,
    confirmed:chrono::DateTime<chrono::FixedOffset>,labels:Vec<Label>,report:Value,records:&'a Value}
// Capture actual competitive scores, not the selected label or a caller's
// probability estimate. Exact UTF-16 spans are the existing audit join.
// Different extents/stages and conflicting repeated scores are not merged.
// Non-winning eligible roles remain candidates, even when base chose another.
pub(super) fn capture_basic(raw:&str,trace:&Value)->Value{
    let mut groups=BTreeMap::<(usize,usize),BTreeMap<String,i64>>::new();
    let mut conflicts=BTreeSet::new();
    if trace["complete"]==true{
        for e in trace["entries"].as_array().into_iter().flatten(){
            if e["decisionFamily"]!="informationType"||e["scoreRole"]!="competitive"
                ||e["eligible"]!=true||e["weightProfile"]!=super::weights::BASELINE.id{continue;}
            let (Some(a),Some(b),Some(kind),Some(score))=(e["startByte"].as_u64().and_then(|v|usize::try_from(v).ok()),
                e["endByte"].as_u64().and_then(|v|usize::try_from(v).ok()),
                e["kind"].as_str(),e["normalizedScore"].as_i64())else{continue;};
            if a>=b||b>raw.len()||!raw.is_char_boundary(a)||!raw.is_char_boundary(b)||score<0{continue;}
            let s=(super::utf16(raw,a),super::utf16(raw,b));
            // A different-span rival belongs to a composition comparison,
            // not to this exact-span categorical distribution.
            if e["compositionAlternatives"].as_array().is_some_and(|xs|xs.iter().any(|x|
                x["startByte"].as_u64()!=Some(a as u64)||x["endByte"].as_u64()!=Some(b as u64))){
                conflicts.insert(s);
            }
            let m=groups.entry(s).or_default();
            if m.insert(kind.to_owned(),score).is_some_and(|old|old!=score){conflicts.insert(s);}
        }
    }
    let records=groups.into_iter().filter(|(s,m)|!conflicts.contains(s)&&m.values().any(|&v|v>0))
        .map(|((a,b),m)|json!({"task":"type","start":a,"end":b,"scores":m})).collect::<Vec<_>>();
    json!({"schemaVersion":1,"weightProfile":super::weights::BASELINE.id,
        "weightVersion":super::weights::BASELINE.version,"completeTrace":trace["complete"]==true,
        "normalization":"nonnegative_score_mass_v1","records":records})
}
// Other families use the same frozen source-relative labels as the
// observation ledger. Only actual comparable scores enter normalization.
fn byte_span(raw:&str,v:&Value,a:&str,b:&str)->Option<(usize,usize)>{
    let start=usize::try_from(v[a].as_u64()?).ok()?;
    let end=usize::try_from(v[b].as_u64()?).ok()?;
    if start>=end||end>raw.len()||!raw.is_char_boundary(start)||!raw.is_char_boundary(end){return None;}
    Some((super::utf16(raw,start),super::utf16(raw,end)))
}
type CaptureKey=(String,String,usize,usize);
fn capture_all_basic(raw:&str,first:&Value)->Value{
    let trace=&first["decisionTrace"];
    let mut out=capture_basic(raw,trace);
    let mut groups=BTreeMap::<CaptureKey,BTreeMap<String,i64>>::new();
    let mut targets=BTreeMap::<(CaptureKey,String),(usize,usize)>::new();
    let mut invalid=BTreeSet::new();
    let mut insert=|key:CaptureKey,id:String,score:i64,target:(usize,usize)|{
        if score<0{return;}
        if targets.insert((key.clone(),id.clone()),target).is_some_and(|old|old!=target){
            invalid.insert(key.clone());
        }
        if groups.entry(key.clone()).or_default().insert(id,score).is_some_and(|old|old!=score){
            invalid.insert(key);
        }
    };
    if trace["complete"]==true{
        for e in trace["entries"].as_array().into_iter().flatten(){
            let Some(s)=byte_span(raw,e,"startByte","endByte")else{continue;};
            let competitive=e["weightProfile"]==super::weights::BASELINE.id&&
                e["weightVersion"]==super::weights::BASELINE.version;
            match e["kind"].as_str(){
                Some("productCandidates")=>{
                    let base=usize::try_from(e["startByte"].as_u64().unwrap()).unwrap();
                    let end=usize::try_from(e["endByte"].as_u64().unwrap()).unwrap();
                    // Score groups with multiple independent extents belong
                    // to composition, not a single exact source SKU.
                    let scores=e["candidates"].as_array().into_iter().flatten()
                        .filter(|v|v["family"]=="competitiveSkuScore").collect::<Vec<_>>();
                    if scores.is_empty(){continue;}
                    let valid=scores.iter().all(|v|v["weightProfile"]==super::weights::BASELINE.id&&
                        v["weightVersion"]==super::weights::BASELINE.version&&
                        v["startByte"]==0&&v["endByte"].as_u64()==Some((end-base) as u64));
                    if !valid{continue;}
                    for v in scores{
                        if let (Some(id),Some(score))=(v["productId"].as_str(),v["normalizedScore"].as_i64()){
                            insert(("product".into(),String::new(),s.0,s.1),id.into(),score,s);
                        }
                    }
                }
                Some("recipientOwner") if competitive=>{
                    // Current delivery label contract is the two traced
                    // neighboring anchors. Do not collapse extra anchors.
                    let Some(anchors)=e["candidateAnchors"].as_array().filter(|v|v.len()==2)else{continue;};
                    let Some(scores)=e["candidateScores"].as_array().filter(|v|v.len()==2)else{continue;};
                    let Some(kind)=e["sourceKind"].as_str()else{continue;};
                    let candidates=first["recipientOwnerTrace"]["decisions"].as_array().into_iter().flatten()
                        .filter(|d|d["source"]["start"].as_u64()==Some(s.0 as u64)
                            &&d["source"]["end"].as_u64()==Some(s.1 as u64)).collect::<Vec<_>>();
                    if candidates.len()!=1{continue;}
                    let mapped=anchors.iter().zip(scores).map(|(a,score)|{
                        let target=byte_span(raw,a,"startByte","endByte")?;
                        let c=candidates[0]["candidates"].as_array()?.iter().find(|c|
                            c["anchor"]["start"].as_u64()==Some(target.0 as u64)&&
                            c["anchor"]["end"].as_u64()==Some(target.1 as u64))?;
                        let id=c["relation"].as_str()?.to_owned();
                        matches!(id.as_str(),"previous"|"next").then_some((id,score.as_i64()?,target))
                    }).collect::<Option<Vec<_>>>();
                    if let Some(mapped)=mapped{
                        for (id,score,target) in mapped{
                            insert(("recipient_ownership".into(),kind.into(),s.0,s.1),id,score,target);
                        }
                    }
                }
                Some("productOwner") if competitive&&e["scoreRole"]=="competitive"&&e["sourceKind"]=="product"=>{
                    let Some(target)=byte_span(raw,&e["candidateAnchor"],"startByte","endByte")else{continue;};
                    if e["candidateAnchor"]["kind"]!="name"{continue;}
                    let Some(id)=super::observations::relationship_label(first,s,target,"product_ownership")else{continue;};
                    if let Some(score)=e["normalizedScore"].as_i64(){
                        insert(("product_ownership".into(),"product".into(),s.0,s.1),id,score,target);
                    }
                }
                Some("quantityLink"|"detachedQuantityLink") if competitive&&e["eligible"]==true=>{
                    let Some(target)=byte_span(raw,e,"productStartByte","productEndByte")else{continue;};
                    let Some(id)=super::observations::relationship_label(first,s,target,"quantity_link")else{continue;};
                    if let Some(score)=e["normalizedScore"].as_i64(){
                        insert(("quantity_link".into(),"quantity".into(),s.0,s.1),id,score,target);
                    }
                }
                _=>{}
            }
        }
    }
    let records=out["records"].as_array_mut().expect("capture records");
    for ((task,kind,a,b),scores) in groups{
        if invalid.contains(&(task.clone(),kind.clone(),a,b))||scores.len()<2
            ||!scores.values().any(|&v|v>0){continue;}
        records.push(json!({"task":task,"sourceKind":kind,"start":a,"end":b,"scores":scores}));
    }
    // Variant and literal quantity value currently have no competitive
    // score vector. Their constraints are not fabricated probabilities.
    out["unscoredDecisionFamilies"]=json!(["variant","quantity"]);
    out
}
fn captured_records(first:&Value)->&Value{
    let cap=&first["learningBaseEvaluation"];
    if cap["schemaVersion"]==1&&cap["weightProfile"]==super::weights::BASELINE.id
        &&cap["weightVersion"]==super::weights::BASELINE.version
        &&cap["completeTrace"]==true&&cap["normalization"]=="nonnegative_score_mass_v1"{
        &cap["records"]
    }else{&Value::Null}
}
fn score_distribution(r:&Value)->Option<(Vec<String>,Vec<f64>)>{
    let scores=r["scores"].as_object()?;
    if scores.is_empty()||scores.len()>4096{return None;}
    let mut ids=Vec::new();let mut p=Vec::new();
    for (id,value) in scores{
        if id.is_empty(){return None;}
        let score=value.as_i64().filter(|v|*v>=0)? as f64;
        ids.push(id.clone());p.push(score);
    }
    let total=p.iter().sum::<f64>();
    if total<=0.0||!total.is_finite(){return None;}
    for x in &mut p{*x/=total;}
    // The unrepresented bin has no raw score; fit its mass only through
    // the existing independent calibration. Not a certified probability.
    p.push(0.0);
    valid_distribution(&p,ids.len()+1).then_some((ids,p))
}
fn one(v:&Value)->Option<&str>{
    let a=v.as_array().filter(|a|a.len()==1)?;
    a[0].as_str().filter(|s|!s.is_empty())
}
fn key(task:&str,kind:&Value)->Option<Key>{
    if !matches!(task,"type"|"product"|"variant"|"quantity"|"recipient_ownership"|
        "product_ownership"|"quantity_link"){return None;}
    let source=if matches!(task,"recipient_ownership"|"product_ownership"|"quantity_link"){
        kind.as_str()?.to_owned()
    }else{String::new()};
    Some((task.to_owned(),source))
}
fn read_order(o:&Value,as_of:chrono::DateTime<chrono::FixedOffset>)->Result<(String,Order<'_>),String>{
    let source=&o["sourceOrder"];
    let id=source["id"].as_str().filter(|s|!s.is_empty()).ok_or("확정 원본 주문 ID 누락")?;
    let start=date(&o["analysisAt"]).ok_or("분석 시각 오류")?;
    let confirmed=date(&source["confirmedAt"]).ok_or("확정 시각 오류")?;
    if !(start<confirmed&&confirmed<as_of){return Err("학습 시각 순서 오류".into());}
    // Later edits cannot be retroactively treated as evidence available at
    // original confirmation. Exclude these orders from retrospective fitting.
    if source["postConfirmationEdits"].as_array().is_some_and(|v|!v.is_empty()){
        return Err("확정 후 정정된 자료의 역사적 시점 검증 필요".into());
    }
    let pattern=pattern_key(&source["confirmationSnapshot"]["recognitionBaseline"]["initialAnalysis"]
        ["documentStructure"]["pattern"]).ok_or("확정 원본 패턴 오류")?;
    let report=super::learning_context::summarize_confirmation(source)?;
    if report["auditCoverage"]["verifiedManifestOrders"]!=1{return Err("검증된 확정 이력 필요".into());}
    let compared=super::observations::compare(source)?;
    let mut labels=Vec::new();
    let mut seen=BTreeSet::new();
    for ob in compared["observations"].as_array().into_iter().flatten(){
        if ob["eligibleForCandidateLearning"]!=true{continue;}
        let corrected=ob["outcome"]=="explicit_correction_observed";
        if !corrected&&ob["outcome"]!="unchanged_observed"{continue;}
        let Some(k)=key(ob["task"].as_str().unwrap_or(""),&ob["sourceKind"])else{continue;};
        let Some(a)=ob["source"]["start"].as_u64()else{continue;};
        let Some(b)=ob["source"]["end"].as_u64()else{continue;};
        let (Some(old),Some(actual))=(one(&ob["initialCandidates"]),one(&ob["finalCandidates"]))else{continue;};
        if a>=b||!seen.insert((k.clone(),a,b)){return Err("중복 또는 잘못된 관측 좌표".into());}
        labels.push(Label{source:(a,b),key:k,old:old.to_owned(),actual:actual.to_owned(),corrected});
    }
    // Never accept caller-provided candidateIds/basic probabilities.
    let records=captured_records(&source["confirmationSnapshot"]["recognitionBaseline"]["initialAnalysis"]);
    Ok((pattern,Order{id,start,confirmed,labels,report,records}))
}
fn add_order_mass(mass:&mut Mass,o:&Order<'_>,k:&Key)->Result<bool,String>{
    let rows=o.report["fieldContextStatistics"].as_array().ok_or("학습 원장 투영 누락")?;
    let mut found=None;
    for r in rows{
        let ctx:Value=serde_json::from_str(r["key"].as_str().ok_or("학습 키 오류")?)
            .map_err(|e|e.to_string())?;
        if !ctx["client"].is_null()||key(ctx["task"].as_str().unwrap_or(""),
            &ctx["feature"]["sourceKind"]).as_ref()!=Some(k){continue;}
        if found.replace(&r["counts"]).is_some(){return Err("중복 학습 문맥".into());}
    }
    let Some(c)=found else{return Ok(false);};
    let map=|name:&str|->Result<BTreeMap<String,u64>,String>{
        c[name].as_object().ok_or("학습 기여량 누락")?.iter()
            .map(|(k,v)|v.as_u64().map(|n|(k.clone(),n)).ok_or("학습 기여량 오류".into())).collect()
    };
    let weak=map("weakCandidates")?;let strong=map("explicitPositiveCandidates")?;
    let wn=weak.values().sum::<u64>();let sn=strong.values().sum::<u64>();
    let (w,s)=match (wn>0,sn>0){
        (true,true)=>(1.0/(1.0+SUPPORT_RATIO),SUPPORT_RATIO/(1.0+SUPPORT_RATIO)),
        (true,false)=>(1.0/SUPPORT_RATIO,0.0),(false,true)=>(0.0,1.0),
        (false,false)=>return Ok(false)
    };
    for (counts,n,budget) in [(weak,wn,w),(strong,sn,s)]{
        if n>0{for (id,count) in counts{*mass.entry(id).or_default()+=budget*count as f64/n as f64;}}
    }
    Ok(true)
}
struct Record<'a>{label:&'a Label,ids:Vec<String>,sample:Option<BlendSample>}
fn records<'a>(o:&'a Order<'_>,k:&Key,mass:&Mass)->Result<Vec<Record<'a>>,String>{
    let mut supplied=BTreeMap::new();
    for r in o.records.as_array().into_iter().flatten(){
        let Some(rk)=key(r["task"].as_str().unwrap_or(""),&r["sourceKind"])else{return Err("평가 대상 오류".into());};
        if &rk!=k{continue;}
        let a=r["start"].as_u64().ok_or("평가 좌표 오류")?;
        let b=r["end"].as_u64().ok_or("평가 좌표 오류")?;
        if supplied.insert((a,b),r).is_some(){return Err("중복 평가 좌표".into());}
    }
    let total=mass.values().sum::<f64>();
    let mut out=Vec::new();
    for label in o.labels.iter().filter(|l|&l.key==k){
        let mut ids=Vec::new();let mut sample=None;
        if let Some(r)=supplied.remove(&label.source){
            let (candidates,base)=score_distribution(r).ok_or("기본 후보 점수 기록 오류")?;
            ids=candidates;
            if total>0.0&&ids.contains(&label.old){
                let mut learned=ids.iter().map(|id|mass.get(id).copied().unwrap_or(0.0)/total).collect::<Vec<_>>();
                let outside=mass.iter().filter(|(id,_)|!ids.contains(id)).map(|(_,v)|v).sum::<f64>()/total;
                learned.push(outside);
                if !valid_distribution(&learned,ids.len()+1){return Err("학습 후보 분포 오류".into());}
                let actual=ids.iter().position(|id|id==&label.actual).unwrap_or(ids.len());
                sample=Some(BlendSample{legacy:base,shadow:learned,actual});
            }
        }
        out.push(Record{label,ids,sample});
    }
    // Captured candidates without eligible final truth are not samples.
    // They remain frozen evidence, never treated as negative labels.
    Ok(out)
}
// Allocate enough orders to the existing fitting minima before using
// proportional surplus. A tied time or late confirmation is never split.
fn split_counts(n:usize)->Option<(usize,usize,usize)>{
    let cal=(n/5).max(MIN_CALIBRATION_ORDERS);
    let mix=(n/5).max(MIN_BLEND_ORDERS);
    let test=(n/5).max(1);
    let train=n.checked_sub(cal+mix+test)?;
    (train>0).then_some((train,cal,mix))
}
fn unique_top(p:&[f64],ids:usize)->Option<usize>{
    let mut ranked=(0..p.len()).collect::<Vec<_>>();
    ranked.sort_by(|&a,&b|p[b].total_cmp(&p[a]));
    let first=*ranked.first()?;
    (first<ids&&ranked.get(1).is_none_or(|&j|p[first]>p[j]+1e-10)).then_some(first)
}
fn fit_group(orders:&[&Order<'_>],k:&Key,alpha:f64)->Result<Value,String>{
    let n=orders.len();
    let insufficient=||json!({"status":"insufficient","weight":0.0,"orders":n});
    let Some((train_n,cal_n,mix_n))=split_counts(n)else{return Ok(insufficient());};
    let cal_at=orders[train_n].start;
    let mix_at=orders[train_n+cal_n].start;
    let test_at=orders[train_n+cal_n+mix_n].start;
    if !(orders[0].start<cal_at&&cal_at<mix_at&&mix_at<test_at){return Ok(insufficient());}
    let mut mass=Mass::new();let mut train=0;let mut excluded=0;
    let mut calibration=Vec::new();let mut mixing=Vec::new();let mut test=Vec::new();
    for &o in orders{
        if o.start<cal_at{
            if o.confirmed<cal_at{if add_order_mass(&mut mass,o,k)?{train+=1;}}
            else{excluded+=1;}
            continue;
        }
        let (phase,end)=if o.start<mix_at{(&mut calibration,Some(mix_at))}
            else if o.start<test_at{(&mut mixing,Some(test_at))}else{(&mut test,None)};
        if end.is_some_and(|t|o.confirmed>=t){excluded+=1;continue;}
        phase.push(o);
    }
    if train==0{return Ok(insufficient());}
    let mut basic=ShadowFit::default();let mut learned=ShadowFit::default();
    for o in &calibration{
        let r=records(o,k,&mass)?;
        let samples=|side:bool|r.iter().filter_map(|r|r.sample.as_ref()).map(|s|ShadowCalibrationSample{
            distribution:if side{s.shadow.clone()}else{s.legacy.clone()},actual:s.actual}).collect::<Vec<_>>();
        basic.add_order(&samples(false));learned.add_order(&samples(true));
    }
    let (Some((bt,bs)),Some((lt,ls)))=(basic.parameters(),learned.parameters())else{return Ok(insufficient());};
    let calibrated=|s:&BlendSample|BlendSample{legacy:shadow_transform(&s.legacy,bt,bs),
        shadow:shadow_transform(&s.shadow,lt,ls),actual:s.actual};
    let mut fit=BlendFit::default();
    for o in &mixing{fit.add_order(&records(o,k,&mass)?.iter()
        .filter_map(|r|r.sample.as_ref()).map(&calibrated).collect::<Vec<_>>());}
    let Some(w)=fit.weight()else{return Ok(insufficient());};
    let mut losses=[0.0;3];let mut covered=0usize;
    let mut unchanged=ModelPairCounts::default();let mut corrected=ModelPairCounts::default();
    for o in &test{
        let records=records(o,k,&mass)?;
        let mut u=ModelPairCounts::default();let mut c=ModelPairCounts::default();
        let mut local=[0.0;3];let mut count=0;
        for r in &records{
            let pair=if r.label.corrected{&mut c}else{&mut u};
            let old=r.label.old.as_str();let actual=r.label.actual.as_str();
            if let Some(sample)=r.sample.as_ref(){
                let s=calibrated(sample);
                let combined=blend_distribution(&s.legacy,&s.shadow,w);
                local[0]+=multiclass_brier(&s.legacy,s.actual);
                local[1]+=multiclass_brier(&s.shadow,s.actual);
                local[2]+=multiclass_brier(&combined,s.actual);count+=1;
                // Zero weight and ambiguous/outside maxima retain original
                // decision. Proposals still require current engine replay.
                let proposal=if w==0.0{None}else{unique_top(&combined,r.ids.len()).map(|i|r.ids[i].as_str())};
                pair.observe(old,actual,Some(old),proposal);
            }else{pair.observe(old,actual,Some(old),None);}
        }
        if count>0{covered+=1;for i in 0..3{losses[i]+=local[i]/count as f64;}}
        unchanged.merge_order(u);corrected.merge_order(c);
    }
    let groups=[("unchanged_proxy",unchanged),("explicit_correction",corrected)].into_iter()
        .map(|(label,counts)|json!({"sourceKind":"all","legacyRoute":"all","contextLevel":"all",
            "labelKind":label,"metrics":counts.wire_with_inference(alpha)})).collect::<Vec<_>>();
    // Same metrics schema as the retired governance gate. Never assert
    // external frozen inputs, source digests, or parser replay are verified.
    let report=json!({"status":"paired_model_replay_diagnostic_only","currentSourceDigestsVerified":false,
        "sameFrozenInputs":false,"missingOrInactiveOrders":null,"inferencePolicyVersion":1,
        "inferenceAlpha":alpha,"groups":groups});
    Ok(json!({"status":"fit_diagnostic_only","weight":w,"basicCalibration":[bt,bs],"learnedCalibration":[lt,ls],
        "trainingOrders":train,"calibrationOrders":basic.orders,"weightOrders":fit.orders,
        "testOrders":test.len(),"coveredTestOrders":covered,"excludedBoundaryOrders":excluded,
        "testMacroBrier":(covered>0).then(||losses.map(|x|x/covered as f64)),
        "phaseCutoffs":[cal_at.to_rfc3339(),mix_at.to_rfc3339(),test_at.to_rfc3339()],
        "pairedReport":report,"governanceVerdict":governance_verdict(&report,alpha)}))
}
pub(super) fn evaluate(payload:&Value)->Result<Value,String>{
    let orders=payload["orders"].as_array().ok_or("평가 주문 목록 누락")?;
    let as_of=date(&payload["evaluationAsOf"]).ok_or("평가 기준 시각 누락")?;
    let alpha=governance_alpha(1);
    let mut ids=BTreeSet::new();let mut groups=BTreeMap::<String,Vec<Order<'_>>>::new();
    // Process patterns separately; no shared sample ceiling. The caller
    // can submit one changed pattern at a time. No truncation or eviction.
    for o in orders{
        let (pattern,order)=read_order(o,as_of)?;
        if !ids.insert(order.id){return Err("중복 평가 주문".into());}
        groups.entry(pattern).or_default().push(order);
    }
    let mut results=Vec::new();
    for (pattern,mut orders) in groups{
        orders.sort_by_key(|o|o.start);
        let keys=orders.iter().flat_map(|o|o.labels.iter().map(|l|l.key.clone())).collect::<BTreeSet<_>>();
        let mut tasks=Vec::new();
        for k in keys{
            let cohort=orders.iter().filter(|o|o.labels.iter().any(|l|l.key==k)).collect::<Vec<_>>();
            tasks.push(json!({"task":k.0,"sourceKind":k.1,"fit":fit_group(&cohort,&k,alpha)?}));
        }
        results.push(json!({"pattern":serde_json::from_str::<Value>(&pattern).map_err(|e|e.to_string())?,"tasks":tasks}));
    }
    Ok(json!({"status":"diagnostic_only","sourceProvenanceVerified":false,
        "eligibleForAutomaticDecision":false,"decisionChanged":false,"patterns":results}))
}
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
            let confirmed=(at+chrono::Duration::hours(1)).to_rfc3339();
            let source=json!({"start":0,"end":1,"text":"가","field":"name","targetId":"r","recipientId":"r"});
            let row=json!({"id":"r","name":"가","sources":[source],"items":[]});
            // Synthetic exact-span trace fixture tests statistical isolation.
            // Separate integration regression below exercises the real analyzer.
            let profile=super::super::weights::BASELINE;
            let trace=json!({"complete":true,"entries":[
                {"decisionFamily":"informationType","scoreRole":"competitive","eligible":true,
                    "kind":"name","startByte":0,"endByte":3,"weightProfile":profile.id,
                    "normalizedScore":profile.name(1,1,1)},
                {"decisionFamily":"informationType","scoreRole":"competitive","eligible":true,
                    "kind":"product","startByte":0,"endByte":3,"weightProfile":profile.id,
                    "normalizedScore":profile.name(2,1,1)}]});
            let first=json!({"recipients":[row],"candidates":[{"start":0,"end":1,"text":"가","kind":"name","value":"가"}],
                "learningBaseEvaluation":capture_basic("가",&trace),
                "documentStructure":{"schemaVersion":2,"pattern":{"version":2,"roles":[role]},
                    "slots":[{"start":0,"line":0,"paragraph":0,"scalar":0}],"repeats":[]}});
            json!({"analysisAt":at.to_rfc3339(),"sourceOrder":{"id":format!("{prefix}{i}"),
                "learningActive":true,"confirmedAt":confirmed,"recognitionAuditEvents":[],
                "confirmationSnapshot":{"at":confirmed,"raw":"가","recipients":[row],
                    "recognitionBaseline":{"schemaVersion":1,"auditEventIds":[],"initialAnalysis":first}}}})
        }).collect()
    }
    fn evaluate_fixture(orders:Vec<Value>)->Result<Value,String>{
        evaluate(&json!({"orders":orders,"evaluationAsOf":"2030-01-01T00:00:00Z"}))
    }
    #[test]
    fn sparse_pattern_and_large_other_pattern_are_independent(){
        let b=fixture("b",2,30);
        let only=evaluate_fixture(b.clone()).unwrap();
        assert_eq!(only["patterns"][0]["tasks"][0]["fit"]["status"],"fit_diagnostic_only");
        let mut both=fixture("a",1,1000);both.extend(b);
        let result=evaluate_fixture(both).unwrap();
        assert_eq!(result["patterns"][1],only["patterns"][0]);
        let fit=&result["patterns"][1]["tasks"][0]["fit"];
        assert_eq!(fit["governanceVerdict"],"insufficient");
        assert!(fit["pairedReport"]["groups"].is_array());
    }
    #[test]
    fn duplicate_invalid_source_and_future_labels_fail_closed(){
        let a=fixture("a",1,60);
        let mut b=a.clone();b.push(a[0].clone());assert!(evaluate_fixture(b).is_err());
        let mut b=a.clone();b[24]["sourceOrder"]["confirmationSnapshot"]["recognitionBaseline"]["initialAnalysis"]
            ["learningBaseEvaluation"]["records"][0]["scores"]["name"]=json!(-1);
        assert!(evaluate_fixture(b).is_err());
        let mut b=a.clone();b[0]["sourceOrder"]["recognitionAuditEvents"]=Value::Null;
        // Missing manifest IDs cannot certify training.
        b[0]["sourceOrder"]["confirmationSnapshot"]["recognitionBaseline"]["auditEventIds"]=json!(["missing"]);
        assert!(evaluate_fixture(b).is_err());
        let mut b=a.clone();b[59]["sourceOrder"]["confirmedAt"]=json!("2031-01-01T00:00:00Z");
        assert!(evaluate_fixture(b).is_err());
    }
    #[test]
    fn test_scores_cannot_change_fitted_weight_and_missing_inputs_count(){
        let a=fixture("a",1,60);
        let one=evaluate_fixture(a.clone()).unwrap();
        let mut b=a.clone();for o in &mut b[48..]{o["sourceOrder"]["confirmationSnapshot"]["recognitionBaseline"]
            ["initialAnalysis"]["learningBaseEvaluation"]=Value::Null;}
        let two=evaluate_fixture(b).unwrap();
        let x=&one["patterns"][0]["tasks"][0]["fit"];
        let y=&two["patterns"][0]["tasks"][0]["fit"];
        for k in ["weight","basicCalibration","learnedCalibration"]{assert_eq!(x[k],y[k]);}
        assert_eq!(y["coveredTestOrders"],0);
        assert_eq!(y["pairedReport"]["groups"][0]["metrics"]["eligibleObservations"],12);
        assert_eq!(y["pairedReport"]["groups"][0]["metrics"]["pairedObservations"],0);
    }
    #[test]
    fn caller_basic_distribution_is_never_used(){
        let a=fixture("a",1,60);
        let before=evaluate_fixture(a.clone()).unwrap();
        let mut b=a;
        for o in &mut b{o["records"]=json!([{"task":"type","start":0,"end":1,
            "candidateIds":["fabricated"],"basic":[1.0,0.0]}]);}
        assert_eq!(evaluate_fixture(b).unwrap(),before);
    }
    #[test]
    fn real_analyzer_capture_is_exact_and_does_not_fix_legacy_winner(){
        let raw="수취인: 김가상\n서울특별시 마포구 월드컵로 20\nGT-1 2개";
        let state=json!({"products":[{"id":"p","code":"GT-1","name":"GT-1","active":true,
            "variants":[{"id":"v","color":"Black"}]}],"aliases":[],"clients":[]});
        let plain=super::super::execute("analyze_order",json!({"raw":raw,"state":state})).unwrap();
        let traced=super::super::execute("analyze_order",json!({"raw":raw,"state":state,
            "includeDecisionTrace":true,"includeLearningEvaluation":true})).unwrap();
        for field in ["recipients","candidates","unassigned","documentStructure"]{assert_eq!(plain[field],traced[field]);}
        let cap=&traced["learningBaseEvaluation"];
        let type_only=capture_basic(raw,&traced["decisionTrace"]);
        let types=cap["records"].as_array().unwrap().iter().filter(|r|r["task"]=="type").cloned().collect::<Vec<_>>();
        assert_eq!(json!(types),type_only["records"]);
        let records=cap["records"].as_array().unwrap();
        assert!(!records.is_empty());
        let units=raw.encode_utf16().collect::<Vec<_>>();
        for r in records{
            let a=r["start"].as_u64().unwrap() as usize;
            let b=r["end"].as_u64().unwrap() as usize;
            assert!(a<b&&b<=units.len());
            let (_,p)=score_distribution(r).unwrap();
            assert!((p.iter().sum::<f64>()-1.0).abs()<1e-10);
        }
        // Same span, both eligible roles: changing the selected flag must
        // not delete or change the other candidate's score.
        let mut trace=json!({"complete":true,"entries":[
            {"decisionFamily":"informationType","scoreRole":"competitive","eligible":true,
             "weightProfile":"baseline-v1","startByte":0,"endByte":3,"kind":"name","normalizedScore":333,"selected":true},
            {"decisionFamily":"informationType","scoreRole":"competitive","eligible":true,
             "weightProfile":"baseline-v1","startByte":0,"endByte":3,"kind":"product","normalizedScore":666,"selected":false}]});
        let a=capture_basic("가",&trace);
        trace["entries"][0]["selected"]=json!(false);trace["entries"][1]["selected"]=json!(true);
        assert_eq!(a,capture_basic("가",&trace));
        assert_eq!(a["records"][0]["scores"]["product"],666);
        assert_eq!(a["records"][0]["scores"]["name"],333);
    }
    #[test]
    fn capture_relationship_and_sku_scores_uses_shared_labels(){
        let raw="가 상품 나 2개";
        let span=|needle:&str|{let a=raw.find(needle).unwrap();(a,a+needle.len())};
        let (a,b)=span("상품");let (c,d)=span("2개");let (na,nb)=span("가");let (xa,xb)=span("나");
        let u=|a:usize,b:usize|json!({"start":super::super::utf16(raw,a),"end":super::super::utf16(raw,b)});
        let mut names=Vec::new();
        for (x,y,k) in [(na,nb,"name"),(a,b,"product"),(xa,xb,"name"),(c,d,"quantity")]{
            let mut v=u(x,y);v["kind"]=json!(k);names.push(v);
        }
        let p=super::super::weights::BASELINE;
        let entries=json!([
            {"kind":"productCandidates","startByte":a,"endByte":b,"candidates":[
                {"family":"competitiveSkuScore","productId":"p1","startByte":0,"endByte":b-a,
                 "weightProfile":p.id,"weightVersion":p.version,"normalizedScore":500},
                {"family":"competitiveSkuScore","productId":"p2","startByte":0,"endByte":b-a,
                 "weightProfile":p.id,"weightVersion":p.version,"normalizedScore":700}]},
            {"kind":"productOwner","startByte":a,"endByte":b,"sourceKind":"product","scoreRole":"competitive",
             "weightProfile":p.id,"weightVersion":p.version,"normalizedScore":200,
             "candidateAnchor":{"kind":"name","startByte":na,"endByte":nb}},
            {"kind":"productOwner","startByte":a,"endByte":b,"sourceKind":"product","scoreRole":"competitive",
             "weightProfile":p.id,"weightVersion":p.version,"normalizedScore":800,
             "candidateAnchor":{"kind":"name","startByte":xa,"endByte":xb}}
        ]);
        let out=capture_all_basic(raw,&json!({"candidates":names,"decisionTrace":{"complete":true,"entries":entries}}));
        let rows=out["records"].as_array().unwrap();
        assert!(rows.iter().any(|r|r["task"]=="product"&&r["scores"]["p2"]==700));
        assert!(rows.iter().any(|r|r["task"]=="product_ownership"&&r["scores"]["previous"]==200&&r["scores"]["next"]==800));
        assert_eq!(out["unscoredDecisionFamilies"],json!(["variant","quantity"]));
    }
    #[test]
    fn governance_does_not_activate_unverified_report(){
        let r=governance(&json!({"look":1,"report":{}})).unwrap();
        assert_eq!(r["verdict"],"insufficient");assert_eq!(r["decisionChanged"],false);
    }
}
