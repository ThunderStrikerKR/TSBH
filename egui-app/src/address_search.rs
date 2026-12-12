//! Explicit user address search. No recognition, learning or business writes.
use crate::address_service::{compact,db_error,digits,edit_distance,jamo,meta,normalize,
    normalized_candidate_keys,numeric_runs,open_read,PROVINCE_ALIASES,set_meta};
use rusqlite::{Connection,Transaction};
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet};
use std::sync::OnceLock;

const VERSION:&str="1";
const VERSION_KEY:&str="userAddressSearchVersion";
const PAGE:usize=30;
const MAX_ROUTE:usize=2048;
const MAX_CANDIDATES:usize=8192;
const ROAD_NAME:&str="lower(substr(replace(road,' ',''),length(replace(province||district||CASE WHEN substr(town,-1) IN ('읍','면') THEN town ELSE '' END,' ',''))+1,length(replace(road,' ',''))-length(replace(province||district||CASE WHEN substr(town,-1) IN ('읍','면') THEN town ELSE '' END,' ',''))-length(CASE level WHEN 1 THEN '지하' WHEN 2 THEN '공중' WHEN 3 THEN '수상' ELSE '' END||main||CASE WHEN sub=0 THEN '' ELSE '-'||sub END)))";
const LOT_NUMBER:&str="substr(jibun,length(rtrim(jibun,'0123456789-'))+1)";
const BUILDING:&str="lower(replace(building,' ',''))";

// Official lot strings contain a space before the number or mountain marker.
// json_quote keeps embedded quotes/backslashes valid while splitting on spaces.
// The last locality is indexed; the complete written region is checked later.
fn lot_name()->String{
    let base="trim(rtrim(jibun,'0123456789-'))";
    let region=format!("CASE WHEN substr({base},-2)=' 산' THEN substr({base},1,length({base})-2) ELSE {base} END");
    format!("lower(json_extract('['||replace(json_quote({region}),' ','\",\"')||']','$[#-1]'))")
}
pub(crate) fn ready(conn:&Connection)->Result<bool,String>{
    Ok(meta(conn,VERSION_KEY)?.as_deref()==Some(VERSION))
}
pub(crate) fn install_indexes(tx:&Transaction<'_>)->Result<(),String>{
    if ready(tx)?{return Ok(())}
    let lot=lot_name();
    tx.execute_batch(&format!(
        "CREATE INDEX IF NOT EXISTS user_address_road ON addresses({ROAD_NAME},main,sub) WHERE active=1;
         CREATE INDEX IF NOT EXISTS user_address_lot ON addresses({lot},{LOT_NUMBER}) WHERE active=1;
         CREATE INDEX IF NOT EXISTS user_related_lot ON related_lots({lot},main,sub) WHERE active=1;
         CREATE INDEX IF NOT EXISTS user_address_building ON addresses({BUILDING}) WHERE active=1 AND building<>'';
         CREATE INDEX IF NOT EXISTS user_address_postcode ON addresses(postcode) WHERE active=1;"))
        .map_err(db_error)?;
    set_meta(tx,VERSION_KEY,VERSION)
}
fn key(s:&str)->String{compact(s).to_lowercase()}
fn road_word(s:&str)->bool{s.ends_with(['로','길'])}
fn lot_word(s:&str)->bool{s.ends_with(['동','리','읍','면'])}
fn number(s:&str)->Option<(u32,u32)>{
    let (a,b)=s.split_once('-').unwrap_or((s,"0"));
    if !digits(a)||!digits(b){return None}
    Some((a.parse().ok()?,b.parse().ok()?))
}
fn numbered(a:u32,b:u32)->String{if b==0{a.to_string()}else{format!("{a}-{b}")}}
fn province(s:&str)->Option<&'static str>{
    PROVINCE_ALIASES.iter().find(|(name,aliases)|*name==s||aliases.contains(&s)).map(|(name,_)|*name)
}

struct Query{
    base:String,detail:String,terms:Vec<String>,number:Option<String>,level:Option<String>,
    postal:bool,exact_keys:BTreeSet<String>,
}
impl Query{
    fn parse(raw:&str)->Result<Self,String>{
        if raw.chars().count()>160||raw.chars().any(char::is_control){return Err("검색어를 확인하세요.".into())}
        let input=raw.trim_start();
        if input.trim().is_empty(){return Err("주소 검색어를 입력하세요.".into())}
        static DETAIL:OnceLock<regex::Regex>=OnceLock::new();
        static ATTACHED:OnceLock<regex::Regex>=OnceLock::new();
        let detail_re=DETAIL.get_or_init(||regex::Regex::new(r"(?P<detail>(?:\s+[0-9]+(?:-[0-9]+)?\s*(?:동|층|호))+\s*)$").expect("search detail"));
        let attached=ATTACHED.get_or_init(||regex::Regex::new(r"^(.+(?:로|길|동|리|읍|면))(?:(지하|공중|수상|산))?([0-9]+(?:-[0-9]+)?)$").expect("search number"));
        let (mut base,mut detail)=(input.trim_end(),"");
        if let Some(m)=detail_re.find(input){
            let before=input[..m.start()].trim_end();
            if before.split_whitespace().any(|w|number(w).is_some()||attached.is_match(w)){
                base=before;detail=m.as_str().trim_start();
            }
        }
        let normalized=normalize(base);
        let base=normalized.as_str();
        let postal=base.len()==5&&digits(base);
        let mut terms=Vec::new();
        let mut numbers=Vec::new();
        let mut level=None;
        if !postal{
            for token in base.split_whitespace(){
                if matches!(token,"지하"|"공중"|"수상"|"산"){
                    if level.replace(token.to_owned()).is_some(){return Err("주소 구분을 확인하세요.".into())}
                }else if let Some(n)=number(token){
                    numbers.push(numbered(n.0,n.1));
                }else if let Some(c)=attached.captures(token){
                    terms.push(key(c.get(1).unwrap().as_str()));
                    if let Some(m)=c.get(2){
                        if level.replace(m.as_str().to_owned()).is_some(){return Err("주소 구분을 확인하세요.".into())}
                    }
                    let n=number(c.get(3).unwrap().as_str()).ok_or("주소 번호를 확인하세요.")?;
                    numbers.push(numbered(n.0,n.1));
                }else if let Some((mark,n))=["지하","공중","수상","산"].into_iter().find_map(|m|
                    token.strip_prefix(m).and_then(number).map(|n|(m,n))){
                    if level.replace(mark.to_owned()).is_some(){return Err("주소 구분을 확인하세요.".into())}
                    numbers.push(numbered(n.0,n.1));
                }else{
                    terms.push(key(token));
                }
            }
        }
        if numbers.len()>1||terms.len()>8{return Err("주소 번호 또는 검색어를 더 구체적으로 입력하세요.".into())}
        let exact_keys=normalized_candidate_keys(base).into_iter().collect();
        Ok(Self{base:base.to_owned(),detail:detail.to_owned(),terms,number:numbers.pop(),level,postal,exact_keys})
    }
}
#[derive(Clone,Eq,PartialEq,Ord,PartialOrd)]
struct AddressKey(String,String,i64,i64,i64);
#[derive(Clone)]
struct Candidate{
    id:AddressKey,road:String,jibun:String,postcode:String,building:String,
    province:String,district:String,town:String,village:String,legal_code:String,
    related:String,
}
impl Candidate{
    fn from_row(r:&rusqlite::Row<'_>)->rusqlite::Result<Self>{
        Ok(Self{id:AddressKey(r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?),
            road:r.get(5)?,jibun:r.get(6)?,postcode:r.get(7)?,building:r.get(8)?,
            province:r.get(9)?,district:r.get(10)?,town:r.get(11)?,village:r.get(12)?,
            legal_code:r.get(13)?,related:r.get(14)?})
    }
    fn road_name(&self)->&str{
        let rest=self.road.strip_prefix(&self.province).unwrap_or(&self.road).trim_start();
        let rest=rest.strip_prefix(&self.district).unwrap_or(rest).trim_start();
        let rest=if self.town.ends_with(['읍','면']){rest.strip_prefix(&self.town).unwrap_or(rest).trim_start()}else{rest};
        let base=rest.trim_end_matches(|c:char|c.is_ascii_digit()||c=='-').trim_end();
        match self.id.2{
            1=>base.strip_suffix(" 지하").unwrap_or(base),
            2=>base.strip_suffix(" 공중").unwrap_or(base),
            3=>base.strip_suffix(" 수상").unwrap_or(base),
            _=>base,
        }
    }
    fn lot(&self)->&str{if self.related.is_empty(){&self.jibun}else{&self.related}}
    fn lot_name(&self)->&str{
        let base=self.lot().trim_end_matches(|c:char|c.is_ascii_digit()||c=='-').trim_end();
        base.strip_suffix(" 산").unwrap_or(base).split_whitespace().next_back().unwrap_or("")
    }
    fn lot_number(&self)->&str{
        let s=self.lot();let base=s.trim_end_matches(|c:char|c.is_ascii_digit()||c=='-');
        &s[base.len()..]
    }
    fn lot_mountain(&self)->bool{
        self.lot().trim_end_matches(|c:char|c.is_ascii_digit()||c=='-').ends_with(" 산")
    }
    fn json(&self,rank:u8)->Value{
        json!({"key":{"id":self.id.0,"roadCode":self.id.1,"level":self.id.2,"main":self.id.3,"sub":self.id.4},
            "roadAddress":self.road,"jibunAddress":self.jibun,"matchedJibun":self.related,
            "postcode":self.postcode,"buildingName":self.building,"administrativeCode":self.legal_code,
            "matchType":match rank{0=>"EXACT",1=>"NORMALIZED",2=>"NUMBER",3=>"BUILDING",
                4=>"TOKENS",5=>"PARTIAL",_=>"NEAR"}})
    }
}
#[derive(Clone,Copy,Eq,PartialEq,Ord,PartialOrd)]
enum Source{Road,Lot,Related,Building,Postcode}
impl Source{
    fn related(self)->bool{self==Self::Related}
    fn name(self)->String{match self{Self::Road=>ROAD_NAME.into(),
        Self::Lot|Self::Related=>lot_name(),Self::Building=>BUILDING.into(),Self::Postcode=>"postcode".into()}}
    fn address(self,compact:bool)->String{
        let col=if self==Self::Road{"road"}else{"jibun"};
        if compact{format!("replace({col},' ','')")}else{col.into()}
    }
}
const COLS:&str="a.id,a.road_code,a.level,a.main,a.sub,a.road,a.jibun,a.postcode,a.building,a.province,a.district,a.town,a.village,a.legal_code";
struct Search<'a,'b>{
    tx:&'a Transaction<'b>,candidates:BTreeMap<(AddressKey,String),Candidate>,refine:bool,
}
impl Search<'_,'_>{
    fn probe(&mut self,source:Source,predicate:&str,args:&[String])->Result<(),String>{
        self.probe_filtered(source,predicate,args,&[])
    }
    fn probe_filtered(&mut self,source:Source,predicate:&str,args:&[String],terms:&[String])->Result<(),String>{
        let mut args=args.to_vec();
        let mut filter=String::new();
        let related=if source.related(){"||' '||l.jibun"}else{""};
        let hay=format!("lower(replace(a.road||' '||a.jibun||' '||a.building||' '||a.province||' '||a.district||' '||a.town||' '||a.village{related},' ',''))");
        for term in terms{
            // Do not prefilter compact road/lot tokens that may contain an
            // omitted administrative suffix; the authoritative rank checks those.
            if road_word(term)||lot_word(term){continue}
            args.push(province(term).unwrap_or(term).to_owned());
            filter.push_str(&format!(" AND instr({hay},?{})>0",args.len()));
        }
        // For related lots the predicate is evaluated on the indexed source
        // before the original composite-key join. Both records must be active.
        let sql=if source.related(){
            format!("SELECT {COLS},l.jibun FROM
                (SELECT * FROM related_lots WHERE active=1 AND ({predicate})) l
                JOIN addresses a ON a.id=l.id AND a.road_code=l.road_code AND a.level=l.level
                    AND a.main=l.road_main AND a.sub=l.road_sub WHERE a.active=1{filter} LIMIT {}",MAX_ROUTE+1)
        }else{
            let building=if source==Source::Building{" AND building<>''"}else{""};
            format!("SELECT {COLS},'' FROM addresses a WHERE active=1{building} AND ({predicate}){filter} LIMIT {}",MAX_ROUTE+1)
        };
        let mut stmt=self.tx.prepare(&sql).map_err(db_error)?;
        let found=stmt.query_map(rusqlite::params_from_iter(args.iter()),Candidate::from_row)
            .map_err(db_error)?.collect::<rusqlite::Result<Vec<_>>>().map_err(db_error)?;
        // Never score an arbitrary truncated index scan as a complete result.
        if found.len()>MAX_ROUTE||self.candidates.len()+found.iter().filter(|c|
            !self.candidates.contains_key(&(c.id.clone(),c.related.clone()))).count()>MAX_CANDIDATES{
            self.refine=true;return Ok(())
        }
        for c in found{self.candidates.entry((c.id.clone(),c.related.clone())).or_insert(c);}
        Ok(())
    }
    fn prefix(&mut self,source:Source,expr:&str,term:&str,number:Option<&str>,exact:bool)->Result<(),String>{
        self.prefix_filtered(source,expr,term,number,exact,&[])
    }
    fn prefix_filtered(&mut self,source:Source,expr:&str,term:&str,number:Option<&str>,exact:bool,
        filters:&[String])->Result<(),String>{
        if term.is_empty(){return Ok(())}
        let mut args=vec![term.to_owned()];
        let mut predicate=if exact{format!("{expr}=?1")}else{
            args.push(format!("{term}\u{10ffff}"));format!("{expr}>=?1 AND {expr}<?2")
        };
        if let Some(n)=number{
            if matches!(source,Source::Road|Source::Related){
                let (main,sub)=self::number(n).ok_or("주소 번호 오류")?;
                args.push(main.to_string());predicate.push_str(&format!(" AND main=?{}",args.len()));
                args.push(sub.to_string());predicate.push_str(&format!(" AND sub=?{}",args.len()));
            }else if source==Source::Lot{
                args.push(n.to_owned());predicate.push_str(&format!(" AND {LOT_NUMBER}=?{}",args.len()));
            }
        }
        self.probe_filtered(source,&predicate,&args,filters)
    }
}
fn region_short(s:&str)->String{
    s.split_whitespace().map(|v|v.trim_end_matches(['시','군','구','읍','면','동','리'])).collect::<Vec<_>>().join("")
}
fn term_match(c:&Candidate,t:&str)->bool{
    if let Some(p)=province(t){
        return c.province==p||c.related.split_whitespace().next()==Some(p)
    }
    let fields=[&c.road,&c.jibun,&c.related,&c.building,&c.province,&c.district,&c.town,&c.village];
    if fields.iter().any(|v|key(v).contains(t)){return true}
    // Compact queries may omit the administrative suffix before a name.
    for (name,region) in [(c.road_name(),&c.road),(c.lot_name(),c.lot())]{
        let name=key(name);
        if name.is_empty(){continue}
        if let Some(prefix)=t.strip_suffix(name.as_str()){
            if !prefix.is_empty()&&region_short(region).contains(prefix){return true}
        }
    }
    false
}
fn name_match(c:&Candidate,t:&str,road:bool)->bool{
    let name=key(if road{c.road_name()}else{c.lot_name()});
    if name==t||name.starts_with(t)||name.contains(t){return true}
    !name.is_empty()&&t.ends_with(name.as_str())&&term_match(c,t)
}
fn number_matches(c:&Candidate,q:&Query)->(bool,bool){
    let r=match q.level.as_deref(){Some("산")=>false,Some("지하")=>c.id.2==1,
        Some("공중")=>c.id.2==2,Some("수상")=>c.id.2==3,_=>true};
    let l=match q.level.as_deref(){Some("산")=>c.lot_mountain(),
        Some("지하"|"공중"|"수상")=>false,_=>true};
    (r&&q.number.as_ref().is_none_or(|n|*n==numbered(c.id.3 as u32,c.id.4 as u32)),
     l&&q.number.as_ref().is_none_or(|n|n==c.lot_number()))
}
fn rank(c:&Candidate,q:&Query)->Option<u8>{
    if q.postal{return (c.postcode==q.base).then_some(2)}
    for v in [&c.road,&c.jibun,&c.related]{
        if *v==q.base{return Some(0)}
    }
    for v in [&c.road,&c.jibun,&c.related]{
        if q.exact_keys.contains(&compact(v))&&numeric_runs(&q.base)==numeric_runs(v){return Some(1)}
    }
    let (r,l)=number_matches(c,q);
    let has_road=q.terms.iter().any(|t|road_word(t));
    let has_lot=!has_road&&q.terms.iter().any(|t|lot_word(t));
    // Numeric tokens can also belong to the official building name.
    // Permit this interpretation only with literal name evidence, never
    // by ignoring the number on a road or lot query.
    if !has_road&&!has_lot&&q.level.is_none()&&q.number.is_some()&&
        key(&c.building).starts_with(&key(&q.base))&&
        numeric_runs(&q.base).iter().all(|n|numeric_runs(&c.building).contains(n)){return Some(3)}
    if !(if has_road{r}else if has_lot{l}else{r||l}){return None}
    if q.number.is_some(){
        if has_road&&!q.terms.iter().filter(|t|road_word(t)).all(|t|name_match(c,t,true)){return None}
        if has_lot&&!q.terms.iter().filter(|t|lot_word(t)).any(|t|name_match(c,t,false)){return None}
    }
    if !q.terms.iter().all(|t|term_match(c,t)){return None}
    if q.number.is_some(){return Some(2)}
    if q.terms.iter().any(|t|key(&c.building)==*t){return Some(3)}
    let words=c.road.split_whitespace().chain(c.lot().split_whitespace()).chain(c.building.split_whitespace())
        .map(key).collect::<Vec<_>>();
    Some(if q.terms.iter().all(|t|province(t).is_some()||words.iter().any(|w|w.starts_with(t))){4}else{5})
}
fn near_rank(c:&Candidate,q:&Query)->Option<u8>{
    if q.number.is_none(){return None}
    let (r,l)=number_matches(c,q);
    // Exactly one textual typo. Explicit province, other terms and number stay fixed.
    for (i,t) in q.terms.iter().enumerate(){
        let road_explicit=q.terms.iter().any(|w|road_word(w));
        if province(t).is_some()||t.ends_with(['시','군','구'])||
            (road_explicit&&!road_word(t))||t.chars().count()<3||t.chars().count()>40||
            !q.terms.iter().enumerate().all(|(j,w)|i==j||term_match(c,w)){continue}
        for (name,valid) in [(c.road_name(),r),(c.lot_name(),l&&!road_explicit)]{
            let n=key(name);
            if !valid||n==*t||n.chars().count()>40||numeric_runs(t)!=numeric_runs(&n){continue}
            let non_hangul=|s:&str|s.chars().filter(|x|!('가'..='힣').contains(x)).collect::<String>();
            if non_hangul(t)!=non_hangul(&n){continue}
            let a=t.chars().map(|v|v as u32).collect::<Vec<_>>();
            let b=n.chars().map(|v|v as u32).collect::<Vec<_>>();
            if edit_distance(&a,&b)==1&&edit_distance(&jamo(t),&jamo(&n))<=2{return Some(6)}
        }
    }
    None
}
fn collect(tx:&Transaction<'_>,q:&Query)->Result<(Vec<(u8,Candidate)>,bool),String>{
    let mut search=Search{tx,candidates:BTreeMap::new(),refine:false};
    if q.postal{
        search.prefix(Source::Postcode,"postcode",&q.base,None,true)?;
    }else{
        // Existing complete address indexes: equality probes only, no
        // change to the verification service's single-match contract.
        for source in [Source::Road,Source::Lot,Source::Related]{
            search.prefix(source,&source.address(false),&q.base,None,true)?;
            let args=q.exact_keys.iter().cloned().collect::<Vec<_>>();
            let bindings=(1..=args.len()).map(|n|format!("?{n}")).collect::<Vec<_>>().join(",");
            search.probe(source,&format!("{} IN ({bindings})",source.address(true)),&args)?;
        }
        if !q.terms.is_empty(){
            // Prefix anchors use only the five indexed expressions. A
            // numeric suffix is never concatenated with another numeric run.
            let has_road=q.terms.iter().any(|t|road_word(t));
            for t in &q.terms{
                if t.chars().count()<2{continue}
                if province(t).is_none(){
                    let filters=q.terms.iter().filter(|w|*w!=t).cloned().collect::<Vec<_>>();
                    for source in [Source::Road,Source::Lot,Source::Related,Source::Building]{
                        // A written road plus number cannot be a lot number.
                        if q.number.is_some()&&has_road&&source!=Source::Road{continue}
                        let n=if source==Source::Building{None}else{q.number.as_deref()};
                        search.prefix_filtered(source,&source.name(),t,n,false,&filters)?;
                        // Compact administrative prefix + road/lot name.
                        // Exact suffix probes are bounded, not a table scan.
                        if n.is_some()&&((source==Source::Road&&road_word(t))||
                            (matches!(source,Source::Lot|Source::Related)&&lot_word(t))){
                            for (offset,_) in t.char_indices().skip(1).take(24){
                                let suffix=&t[offset..];if suffix.chars().count()<2{break}
                                search.prefix_filtered(source,&source.name(),suffix,n,true,&filters)?;
                            }
                        }
                    }
                }
            }
            // A bounded region probe is a fallback, not a second nationwide
            // search after an already useful name/number match.
            if !search.candidates.values().any(|c|rank(c,q).is_some()){
                let explicit=q.terms.iter().find_map(|t|province(t));
                let terms=q.terms.iter().filter(|t|t.chars().count()>=2&&
                    !road_word(t)&&!lot_word(t)&&province(t).is_none()).take(2).collect::<Vec<_>>();
                let mut prefixes=BTreeSet::new();
                if terms.is_empty(){
                    if let Some(p)=explicit{prefixes.insert(p.to_owned());}
                }else{
                    for term in terms{
                        if let Some(p)=explicit{prefixes.insert(format!("{p}{term}"));}
                        else{prefixes.extend(normalized_candidate_keys(term));}
                    }
                }
                for p in prefixes{
                    for source in [Source::Road,Source::Lot,Source::Related]{
                        let mut args=vec![p.clone(),format!("{p}\u{10ffff}")];
                        let col=if source==Source::Road{"road"}else{"jibun"};
                        let expr=source.address(true);
                        let mut predicate=format!("{expr}>=?1 AND {expr}<?2");
                        if let Some(n)=q.number.as_deref(){
                            args.push(n.to_owned());
                            predicate.push_str(&format!(" AND substr({col},length(rtrim({col},'0123456789-'))+1)=?3"));
                        }
                        search.probe_filtered(source,&predicate,&args,&q.terms)?;
                    }
                }
            }
        }else{search.refine=true}
    }
    let mut ranked=BTreeMap::<AddressKey,(u8,Candidate)>::new();
    let insert=|out:&mut BTreeMap<AddressKey,(u8,Candidate)>,score:u8,c:&Candidate|{
        let better=out.get(&c.id).is_none_or(|(r,old)|
            (score,c.related.is_empty(),&c.related)<(*r,old.related.is_empty(),&old.related));
        if better{out.insert(c.id.clone(),(score,c.clone()));}
    };
    for c in search.candidates.values(){if let Some(r)=rank(c,q){insert(&mut ranked,r,c)}}
    if ranked.is_empty()&&q.number.is_some(){
        for t in &q.terms{
            if province(t).is_some()||t.chars().count()<3{continue}
            let prefix=t.chars().take(2).collect::<String>();
            for source in [Source::Road,Source::Lot,Source::Related]{
                let filters=q.terms.iter().filter(|w|*w!=t).cloned().collect::<Vec<_>>();
                search.prefix_filtered(source,&source.name(),&prefix,q.number.as_deref(),false,&filters)?;
            }
        }
        for c in search.candidates.values(){if let Some(r)=near_rank(c,q){insert(&mut ranked,r,c)}}
    }
    let mut out=ranked.into_values().collect::<Vec<_>>();
    out.sort_by(|(ar,a),(br,b)| (ar,&a.province,&a.district,a.road_name(),a.id.3,a.id.4,&a.id)
        .cmp(&(br,&b.province,&b.district,b.road_name(),b.id.3,b.id.4,&b.id)));
    Ok((out,search.refine))
}

/// ASR-05 will call this from the existing read-job mechanism, not paint.
/// The cursor is bound to the query and installed archive chain, including
/// same-date official corrections. No live business record is modified.
#[allow(dead_code)] // Engine is deliberately not wired to UI until ASR-05/06.
pub(crate) fn search(raw:&str,cursor:Option<&Value>)->Result<Value,String>{
    let q=Query::parse(raw)?;
    let mut conn=open_read()?;
    let tx=conn.transaction().map_err(db_error)?;
    if !ready(&tx)?{return Err("주소 검색 인덱스를 준비하고 있습니다.".into())}
    let date=meta(&tx,"date")?.ok_or("주소 자료 기준일 누락")?;
    let chain=meta(&tx,"archiveChain")?.ok_or("주소 자료 식별 정보 누락")?;
    let offset=if let Some(c)=cursor{
        if c["query"]!=raw||c["dataDate"]!=date||c["archiveChain"]!=chain||c["version"]!=VERSION{
            return Err("주소 자료 또는 검색어가 변경되었습니다. 다시 검색하세요.".into())
        }
        c["offset"].as_u64().and_then(|n|usize::try_from(n).ok())
            .filter(|n|*n<=MAX_CANDIDATES&&*n%PAGE==0).ok_or("주소 검색 페이지 오류")?
    }else{0};
    let (rows,refine)=collect(&tx,&q)?;
    let end=(offset+PAGE).min(rows.len());
    let items=rows.iter().skip(offset).take(PAGE).map(|(rank,c)|c.json(*rank)).collect::<Vec<_>>();
    let next=(end<rows.len()).then(||json!({"query":raw,"dataDate":date,"archiveChain":chain,"version":VERSION,"offset":end}));
    Ok(json!({"items":items,"dataDate":date,"archiveChain":chain,"detailAddress":q.detail,
        "nextCursor":next,"requiresRefinement":refine,"complete":!refine}))
}
