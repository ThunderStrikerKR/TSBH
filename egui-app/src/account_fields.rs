//! Presentation-only account editors. CMS institutions and candidate patterns:
//! supplied KFTC 2026-05-08 document (pp. 1-13, 22). Display separators use
//! corroborated examples or explicit formats, never account validity checks.
use eframe::egui::{Response,Ui};
use serde_json::json;

const INSTITUTIONS:&[(&str,&str)]=&[
    ("KDB산업은행","산업 KDB"),("IBK기업은행","기업 IBK"),("KB국민은행","국민 KB"),
    ("신한은행","신한 조흥"),("우리은행","우리 상업 한일 평화"),("하나은행","하나 KEB 외환"),
    ("NH농협은행","농협 NH 농협은행"),("지역농축협","농협 농축협 농협중앙회 단위농협"),
    ("수협은행","수협 SH"),("수협중앙회","수협"),("SC제일은행","제일 SC 스탠다드차타드"),
    ("한국씨티은행","씨티 시티"),("iM뱅크","대구 아이엠 IM"),("부산은행","부산 BNK"),
    ("광주은행","광주"),("제주은행","제주"),("전북은행","전북 JB"),("경남은행","경남 BNK"),
    ("새마을금고","새마을 MG"),("신협","신협 신용협동조합"),("상호저축은행","저축은행"),
    ("HSBC은행","HSBC"),("도이치은행","도이치"),("제이피모간체이스은행","JP모간 JPMorgan"),
    ("BOA은행","BOA"),("비엔피파리바은행","BNP"),("산림조합중앙회","산림조합"),
    ("우체국","우정사업본부"),("케이뱅크","K뱅크 Kbank 케이"),("카카오뱅크","카카오"),("토스뱅크","토스"),
    ("유안타증권","유안타"),("KB증권","KB"),("미래에셋증권","미래에셋 대우"),
    ("삼성증권","삼성"),("한국투자증권","한투 한국투자"),("NH투자증권","농협 NH"),
    ("교보증권","교보"),("iM증권","아이엠 하이투자"),("현대차증권","현대차"),
    ("키움증권","키움"),("LS투자증권","엘에스 이베스트"),("SK증권","SK"),("대신증권","대신"),
    ("한화투자증권","한화"),("하나증권","하나"),("신한투자증권","신한"),
    ("DB금융투자","DB"),("유진투자증권","유진"),("메리츠증권","메리츠"),
    ("카카오페이증권","카카오"),("부국증권","부국"),("신영증권","신영"),
    ("케이프투자증권","케이프"),("우리투자증권","우리"),
];
fn normalized(value:&str)->String{
    value.chars().filter(|c|!c.is_whitespace()).collect::<String>().to_lowercase()
}
fn suggestions(value:&str)->Vec<&'static str>{
    let query=normalized(value);
    if query.is_empty(){return vec![];}
    INSTITUTIONS.iter().filter(|(name,aliases)|
        normalized(name).contains(&query)||aliases.split_whitespace().any(|alias|normalized(alias).contains(&query))
    ).map(|(name,_)|*name).take(7).collect()
}
/// Live rules are conservative prefixes of existing display rules.
/// Do not assume a shorter account is final while a differently grouped
/// longer candidate is still possible.
fn display_format(bank:&str,raw:&str,complete:bool)->Option<String>{
    if !raw.bytes().all(|b|b.is_ascii_digit()||b==b'-'){return None;}
    let number=raw.chars().filter(char::is_ascii_digit).collect::<String>();
    if number.is_empty(){return Some(number);}
    let Some((bank_key,_))=bando_data_access::account_identity(&json!({"bank":bank,"number":number})) else{return Some(number);};
    let len=number.len();
    // Display formats, not a bank-account validator. CMS codes identify
    // documented variants; separators follow published customer examples.
    // KB's 14-digit representative display can also be used for an old
    // housing-bank number with the same digits; it cannot identify its origin.
    let groups:&[usize]=match (bank_key.as_str(),len){
        ("국민은행",13..=14) if (!complete||len==14)
            &&!matches!(&number[4..6],"90"|"92")=>&[6,2,6],
        // The two 12-digit legacy formats have overlapping code positions.
        ("국민은행",12) if complete
            &&matches!(&number[3..5],"01"|"02"|"04"|"05"|"21"|"24"|"25"|"26")
            &&!matches!(&number[4..6],"06"|"18"|"90")=>&[3,2,4,3],
        ("국민은행",12) if complete
            &&matches!(&number[4..6],"06"|"18")
            &&!matches!(&number[3..5],"01"|"02"|"04"|"05"|"21"|"24"|"25"|"26")=>&[4,2,6],
        ("하나은행",13..=14) if (!complete||len==14)
            &&(len==13||matches!(&number[12..14],"01"|"02"|"04"|"05"|"07"|"08"))=>&[3,6,5],
        ("하나은행",12) if complete
            &&matches!(&number[..3],"600"|"601"|"610"|"611"|"620"|"621"|"630"|"631")=>&[3,6,3],
        ("하나은행",11) if complete
            &&matches!(&number[3..5],"11"|"13"|"18"|"19"|"22"|"26"|"33"|"38"|"39")=>&[3,2,5,1],
        ("토스뱅크",5..=12) if (!complete||len==12)
            &&matches!(&number[..3],"100"|"150")=>&[4,4,4],
        ("kdb산업은행"|"산업은행",4..=14) if (!complete||len==14)
            &&matches!(&number[..3],"011"|"013"|"019"|"020"|"022")=>&[3,4,4,3],
        ("수협은행"|"sh수협은행"|"수협중앙회",11) if complete=>&[3,2,6],
        ("수협은행"|"sh수협은행",5..=12) if (!complete||len==12)
            &&matches!(&number[..3],"101"|"102"|"103"|"106"|"108"|"113"|"114")=>&[4,4,4],
        ("수협중앙회",5..=12) if (!complete||len==12)
            &&matches!(&number[..3],"201"|"202"|"206"|"208"|"209")=>&[4,4,4],
        ("부산은행"|"bnk부산은행",4..=13) if (!complete||len==13)
            &&matches!(&number[..3],"101"|"102"|"103"|"109"|"112"|"113")=>&[3,4,4,2],
        ("부산은행"|"bnk부산은행",12) if complete
            &&matches!(&number[3..5],"01"|"02"|"03"|"09"|"11"|"12"|"13")=>&[3,2,6,1],
        ("광주은행",12) if complete=>&[3,3,6],
        ("광주은행",13) if matches!(&number[1..4],"101"|"103"|"107"|"109"|"121"|"127")=>&[4,3,6],
        ("im뱅크"|"대구은행"|"dgb대구은행",12) if complete
            &&(matches!(&number[..3],"501"|"502"|"504"|"505"|"508")
                ||matches!(&number[3..5],"01"|"02"|"04"|"05"|"06"|"07"|"08"))=>&[3,2,6,1],
        ("im뱅크"|"대구은행"|"dgb대구은행",14) if matches!(&number[3..5],"01"|"02"|"04"|"05"|"06"|"07"|"08"|"91"|"92"|"93"|"94"|"96")=>&[3,2,6,3],
        ("새마을금고",13) if number.starts_with('9')
            &&matches!(&number[1..4],"002"|"003"|"004"|"005"|"206"|"207"|"210")
            &&!matches!(&number[4..6],"09"|"10"|"13")=>&[4,4,4,1],
        ("새마을금고",13) if matches!(&number[4..6],"09"|"10"|"13")
            &&!(number.starts_with('9')&&matches!(&number[1..4],"002"|"003"|"004"|"005"|"206"|"207"|"210"))=>&[4,2,6,1],
        ("신협"|"신협중앙회"|"신용협동조합",4..=12) if (!complete||len==12)
            &&matches!(&number[..3],"110"|"131"|"132"|"133"|"134"|"135"|"136"|"137"|"138"|"142"|"144"|"145"|"731")=>&[3,3,6],
        ("신협"|"신협중앙회"|"신용협동조합",13) if matches!(&number[5..7],"12"|"13")=>&[5,2,5,1],
        ("한국씨티은행"|"씨티은행",11) if complete=>&[3,5,3],
        ("sc제일은행",1..=11) if !complete||len==11=>&[3,2,6],
        ("sc제일은행",12..=14) if (!complete||len==14)&& &number[3..5]=="16"=>&[3,2,9],
        ("우리은행",12..=13) if !complete||len==13=>&[4,3,6],
        ("우리은행",11) if complete=>&[3,2,6],
        ("우리은행",12) if complete
            &&matches!(&number[3..5],"01"|"04"|"05"|"21"|"24"|"25")=>&[3,2,7],
        ("우리은행",14) if matches!(&number[9..11],"01"|"02"|"03"|"04"|"12"|"13"|"15")=>&[3,6,2,3],
        ("케이뱅크",1..=12) if !complete||len==12=>&[3,3,6],
        ("카카오뱅크",1..=13) if !complete||len==13=>&[4,2,7],
        ("신한은행",4..=12) if (!complete||len==12)
            &&number[..3].parse::<u16>().is_ok_and(|n|(100..=161).contains(&n))=>&[3,3,6],
        ("신한은행",11) if complete
            &&matches!(&number[3..5],"01"|"02"|"03"|"04"|"05"|"06"|"07"|"08"|"09"|"11"|"12"|"13"|"61")=>&[3,2,6],
        ("기업은행",12) if complete
            &&matches!(&number[3..5],"01"|"02"|"03"|"04"|"06"|"07"|"13")=>&[3,2,7],
        ("기업은행",13..=14) if (!complete||len==14)
            &&matches!(&number[9..11],"01"|"02"|"03"|"04"|"06"|"07"|"13")=>&[3,6,2,3],
        ("농협은행",11) if complete=>&[3,2,6],
        ("농협은행",12) if complete
            &&matches!(&number[4..6],"01"|"02"|"05"|"06"|"12"|"17")=>&[4,2,6],
        ("농협은행",4..=13) if (!complete||len==13)
            &&matches!(&number[..3],"301"|"302"|"305"|"306"|"312"|"317")
            &&(len<13||matches!(&number[12..],"1"|"2"))=>&[3,4,4,2],
        // A legacy 11-digit draft can still grow into a 12-digit form.
        // Until its length is known, do not introduce a conflicting boundary.
        ("농협은행",1..=11) if !complete=>&[],
        ("지역농축협"|"농협중앙회",13) if matches!(&number[..3],"351"|"352"|"355"|"356")
            &&matches!(&number[12..],"3"|"4"|"5")=>&[3,4,4,2],
        ("지역농축협"|"농협중앙회",14) if matches!(&number[6..8],"51"|"52"|"55"|"56")=>&[6,2,6],
        ("제주은행",1..=10) if !complete||len==10=>&[2,2,6],
        ("제주은행",11..=12) if (!complete||len==12)
            &&matches!(&number[..3],"700"|"701"|"702"|"703"|"704"|"705"|"706"|"707"|"708"|"709"|"711"|"712"|"713"|"714"|"769"|"770"|"771"|"772"|"773"|"774"|"775"|"776"|"777"|"778"|"779")=>&[3,3,6],
        ("전북은행",1..=12) if !complete||len==12=>&[3,2,7],
        ("경남은행",1..=12) if !complete||len==12=>&[3,2,7],
        ("우체국",1..=14) if !complete||len==14=>&[6,2,6],
        // Only auto-managed punctuation reaches this function. Withdraw
        // provisional separators rather than guess an unknown form.
        _=>return Some(number),
    };
    if complete&&groups.iter().sum::<usize>()!=len{return Some(number);}
    let mut next=String::with_capacity(len+3);
    let mut boundaries=groups.iter().scan(0usize,|sum,&size|{*sum+=size;Some(*sum)}).peekable();
    for (i,c) in number.chars().enumerate(){
        if boundaries.peek()==Some(&i){next.push('-');boundaries.next();}
        next.push(c);
    }
    Some(next)
}

/// Provenance is temporary UI state, not a second stored account format.
/// Explicit punctuation and native history snapshots remain user-owned.
#[derive(Clone,Default)]
struct NumberEdit{
    automatic:Option<String>,
    bank:String,
    pending:bool,
}

pub(super) fn edit_registry_cell(ui:&mut Ui,cells:&[eframe::egui::Rect],column:usize,id:impl std::hash::Hash,highlights:&mut crate::table::RegistryInputHighlights,key:&str,bank:&str,current:&mut String,stored_number:Option<&str>,show_required:bool)->Response{
    crate::table::registry_edit_cell(ui,cells,column,id,highlights,|editor,width,mut margin|{
        if show_required{margin.left=margin.left.saturating_add(crate::theme::SPACE_12 as i8);}
        let response=edit(editor,key,bank,current,width,Some(margin),stored_number);
        let invalid_number=key=="number"&&stored_number!=Some(current.as_str())&&
            (!current.bytes().any(|byte|byte.is_ascii_digit())||
                current.chars().any(|ch|!ch.is_ascii_digit()&&ch!='-'&&!ch.is_whitespace()));
        if show_required&&(current.trim().is_empty()||invalid_number){
            let rect=response.rect;
            crate::ui_primitives::paint_required_star(editor,eframe::egui::Rect::from_min_max(
                rect.min,eframe::egui::pos2(rect.left()+crate::theme::SPACE_12,rect.bottom())));
        }
        response
    })
}
pub(super) fn edit_form(ui:&mut Ui,key:&str,bank:&str,current:&mut String,width:f32)->Response{
    edit(ui,key,bank,current,width,None,None)
}
fn edit(ui:&mut Ui,key:&str,bank:&str,current:&mut String,width:f32,registry_margin:Option<eframe::egui::Margin>,stored_number:Option<&str>)->Response{
    let before=(key=="number").then(||current.clone());
    let before_cursor=if before.is_some(){crate::input::separator_cursor_before_edit(ui)}else{None};
    let explicit_hyphen=before.is_some()&&ui.input(|input|input.events.iter().any(|event|
        matches!(event,eframe::egui::Event::Text(text)|eframe::egui::Event::Paste(text) if text.contains('-'))
    ));
    let history=before.is_some()&&crate::input::separator_history_shortcut_only(ui);
    if key=="bank"{
        return crate::dropdown::management_input_suggestions(ui,current,width,registry_margin,suggestions);
    }
    let mut response=if let Some(margin)=registry_margin{crate::input::registry_text_field(ui,current,width,margin)}
        else{crate::input::flexible_text_field(ui,current,width,"")};
    if let Some(before)=before{
        let id=response.id.with("account-number-live-edit");
        let ctx=ui.ctx();
        let mut state=ctx.data(|data|data.get_temp::<NumberEdit>(id).unwrap_or_default());
        // A persisted value is no longer an automatically owned draft.
        let previously_automatic=stored_number!=Some(before.as_str())
            &&state.automatic.as_deref()==Some(before.as_str());
        if !previously_automatic{state=NumberEdit::default();}
        if !response.enabled(){
            state=NumberEdit::default();
        }else if response.changed(){
            let inserted_hyphen=explicit_hyphen||
                current.bytes().filter(|&b|b==b'-').count()>before.bytes().filter(|&b|b==b'-').count();
            let valid_chars=current.bytes().all(|b|b.is_ascii_digit()||b==b'-');
            if history||inserted_hyphen||!valid_chars||(!previously_automatic&&
                (before.contains('-')||current.contains('-'))){
                // Keep typed/pasted separators and native history snapshots.
                state=NumberEdit::default();
            }else{
                crate::input::normalize_hyphen_edit(ui,current,&before,before_cursor,&response,
                    |raw|display_format(bank,raw,false),
                    |old,raw,index,backspace|{
                        if previously_automatic{crate::input::automatic_hyphen_delete(old,raw,index,backspace)}
                        else{None}
                    });
                state.automatic=Some(current.clone());
                state.bank=bank.to_owned();
                state.pending=true;
            }
        }else if previously_automatic&&state.bank!=bank&&!history&&!response.has_focus(){
            // Only the existing automatic separator provenance grants permission
            // to reformat after a bank change. Never rewrite stored/manual data.
            if let Some(formatted)=display_format(bank,current,true){
                if *current!=formatted{*current=formatted;response.mark_changed();}
                state.automatic=Some(current.clone());
            }
            state.bank=bank.to_owned();
            state.pending=false;
        }
        if response.enabled()&&response.lost_focus()&&state.pending&&state.automatic.as_deref()==Some(current.as_str()){
            if let Some(formatted)=display_format(bank,current,true){
                if *current!=formatted{*current=formatted;response.mark_changed();}
                state.automatic=Some(current.clone());
                state.bank=bank.to_owned();
            }
            state.pending=false;
        }
        ctx.data_mut(|data|data.insert_temp(id,state));
    }
    response
}
