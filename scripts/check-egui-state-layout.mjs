#!/usr/bin/env node
import { readdirSync, readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { resolve, relative } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

export function tokenizeRust(source) {
  // Preserve quoted text for diagnostics/fingerprints; ignore comments and
  // braces inside Rust string literals, including raw strings.
  const tokens=[]; let i=0,line=1;
  const advance=(n)=>{line+=(source.slice(i,i+n).match(/\n/g)||[]).length;i+=n;};
  while(i<source.length){
    const tail=source.slice(i);
    const ws=tail.match(/^\s+/); if(ws){advance(ws[0].length);continue;}
    if(tail.startsWith("//")){const end=tail.indexOf("\n");advance(end<0?tail.length:end);continue;}
    if(tail.startsWith("/*")){let j=2,depth=1;while(j<tail.length&&depth){if(tail.startsWith("/*",j)){depth++;j+=2;}else if(tail.startsWith("*/",j)){depth--;j+=2;}else j++;}advance(j);continue;}
    const raw=tail.match(/^(?:br|r)(#*)"/);
    if(raw){const end=tail.indexOf('"'+raw[1],raw[0].length);const n=end<0?tail.length:end+1+raw[1].length;tokens.push({v:tail.slice(0,n),line,kind:"literal"});advance(n);continue;}
    const lit=tail.match(/^(?:b)?"(?:\\[\s\S]|[^"\\])*"|^(?:b)?'(?:\\[\s\S]|[^'\\\n])'/);
    if(lit){tokens.push({v:lit[0],line,kind:"literal"});advance(lit[0].length);continue;}
    const m=tail.match(/^(?:r#)?[A-Za-z_][A-Za-z_0-9]*|^\d+(?:\.\d+)?|^(?:::|&&|\|\||=>|==|!=|<=|>=)|^[\s\S]/);
    tokens.push({v:m[0],line,kind:"code"});advance(m[0].length);
  }
  return tokens;
}

function scan(source) {
  const tokens=tokenizeRust(source);
  const v=tokens.map(t=>t.v);const pairs=new Map(),stack=[];
  for(let j=0;j<v.length;j++){if(tokens[j].kind==="literal")continue;if(["(","[","{"].includes(v[j]))stack.push(j);else if([")","]","}"].includes(v[j])){const a=stack.pop();if(a!==undefined&&{"(":")","[":"]","{":"}"}[v[a]]===v[j]){pairs.set(a,j);pairs.set(j,a);}}}
  const state=/^(?:.*(?:error|warning|notice|guidance|feedback|status|pending|busy|loading|ready|dirty|conflict|unassigned|blocked|validation|issues|receiver|empty|retry|edited|failure|success|can_apply|can_save|can_mutate).*)$/i;
  const guarded=(a,b)=>v.slice(a,b).some((t,j)=>tokens[a+j].kind==="code"&&state.test(t));
  // Match the same shared rendering call across a namespace-only extraction.
  // Keep the guard, arguments, literals and occurrence counts intact. Only
  // reviewed old/new shared function names may be canonicalized.
  const actionNames=new Set(["action","action_with_min_width","action_full_width","review_action"]);
  const dropdownNames=new Set(["management_dropdown_values","management_dropdown_option_values"]);
  const norm=(a,b)=>{
    const out=[];
    for(let i=a;i<b;i++){
      let start=i;
      if(v[i]==="crate"&&v[i+1]==="::")start=i+2;
      if(start+2<b&&tokens[start].kind==="code"&&v[start+1]==="::"){
        const module=v[start],name=v[start+2];
        if((module==="theme"||module==="button")&&actionNames.has(name)){
          out.push("shared_button","::",name);i=start+2;continue;
        }
        if((module==="components"||module==="button")&&name==="reception_item_header_action"){
          out.push("shared_button","::",name);i=start+2;continue;
        }
        if(((module==="components"||module==="ui_layout")&&["fixed_row","fixed_status_slot","fixed_result_viewport","management_top_content"].includes(name))||
          (module==="scrollbar"&&name==="fixed_result_viewport")){
          out.push("shared_layout","::",name);i=start+2;continue;
        }
        if((module==="components"||module==="dropdown")&&dropdownNames.has(name)){
          out.push("shared_dropdown","::",name);i=start+2;continue;
        }
      }
      out.push(v[i]);
    }
    return out.join(" ");
  };
  const tests=[],safe=[],guards=[];
  const safeNames=new Set(["fixed_row","fixed_status_slot","fixed_result_viewport","fixed_form_region","context_menu","on_hover_ui","on_hover_ui_at_pointer"]);
  for(let j=0;j<v.length;j++){
    if(tokens[j].kind==="literal")continue;
    if(v[j]==="#"&&norm(j,j+7)==="# [ cfg ( test ) ]"){
      let k=j+7;while(k<v.length&&v[k]!=="{"&&v[k]!==";")k++;if(v[k]==="{"&&pairs.has(k))tests.push([j,pairs.get(k)]);
    }
    if(v[j]==="("&&safeNames.has(v[j-1])&&pairs.has(j))safe.push([j,pairs.get(j)]);
    if(v[j]!=="if"&&v[j]!=="match")continue;
    let k=j+1;while(k<v.length&&v[k]!=="{"&&v[k]!==";"){if(["(","["].includes(v[k])&&pairs.has(k))k=pairs.get(k)+1;else k++;}
    if(v[k]!=="{"||!pairs.has(k)||!guarded(j+1,k))continue;
    const head=norm(j,k);const end=pairs.get(k);
    // In an if-condition, an action after a short-circuit guard may itself
    // allocate UI before the branch opens (the round-88 failure).
    guards.push({start:j+1,body:k,end,head});
    let e=end+1;
    if(v[e]==="else"&&v[e+1]==="{"&&pairs.has(e+1))guards.push({start:e+1,body:e+1,end:pairs.get(e+1),head:"else "+head});
  }
  const hits=[];
  const direct=new Set(["label","colored_label","small","weak","add_space","separator","spinner","button","checkbox","add","add_sized","allocate_ui","allocate_ui_with_layout","allocate_exact_size","horizontal","horizontal_wrapped","vertical"]);
  const shared=new Set(["action","action_with_min_width","action_full_width","review_action","soft_divider","reception_item_header_action","fixed_row","fixed_status_slot","fixed_result_viewport"]);
  for(let j=0;j<v.length;j++){
    if(tokens[j].kind==="literal"||tests.some(([a,b])=>j>=a&&j<=b))continue;
    if(v[j+1]!=="("||!pairs.has(j+1))continue;
    const isDirect=v[j-1]==="."&&direct.has(v[j]);
    const isShared=v[j-1]==="::"&&(["theme","components","button","ui_layout"].includes(v[j-2])||(v[j-2]==="scrollbar"&&v[j]==="fixed_result_viewport"))&&shared.has(v[j]);
    if(!isDirect&&!isShared)continue;
    if(safe.some(([a,b])=>j>a&&j<b))continue;
    const guard=guards.filter(g=>j>=g.start&&j<g.end&&(j>g.body||v.slice(g.start,j).includes("&&")||v.slice(g.start,j).includes("||"))).at(-1);
    if(!guard)continue;
    const end=pairs.get(j+1);
    const call=norm(isDirect?j-2:j-2,end+1);
    // Every candidate is a review trigger, not proof of actual geometry
    // drift. Compare occurrence counts, not line numbers.
    hits.push({line:tokens[j].line,kind:isDirect?"direct-layout":"shared-action",signature:guard.head+" | "+call,call});
  }
  return hits;
}

// Retain the complete layout fingerprint. Only exact reviewed state-only
// migrations are equivalent; arbitrary callback changes remain detectable.
// The shared-UI gate independently enforces the new production state owners.
const recipientStateEquivalences=[
  ...[2,3].map(index=>[
    "composite_reception.rs","reception_recipient_fields_with_search",
    `let role=active.role(${index},crate::one_touch::recipient(line,${index})); let edit=reception_recipient_emphasis(line,${index===2?"mobile,mobile_width":"phone,phone_width"},true,role,active.editor_owns(${index}));`,
    `let role=active.recipient_read_role(${index},crate::one_touch::recipient(line,${index})); let edit=reception_recipient_emphasis(line,${index===2?"mobile,mobile_width":"phone,phone_width"},true,role,active.recipient_editor_owns(${index}));`
  ]),
  ["manual_workspace.rs","show",
    `let (responses,search_clicked)=crate::composite_reception::reception_recipient_fields_with_search(
      fields,&mut name,&mut address,&mut mobile,&mut phone,&mut note,
      active_fields,Some(cfg!(windows)&&!busy&&self.nested_modal_window_id().is_none()
        &&self.edit_text==self.current_value()&&!self.cell_editor_open()));`,
    `let recipient_highlights=crate::highlight::FieldHighlights::new(
      active_fields,[false;5],recipient_keys.map(|field|
        index==self.selected_recipient && self.selected_item.is_none()
        &&self.selected_field==field&&self.cell_editor_open()));
      let (responses,search_clicked)=crate::composite_reception::reception_recipient_fields_with_search(
        fields,&mut name,&mut address,&mut mobile,&mut phone,&mut note,
        recipient_highlights,Some(cfg!(windows)&&!busy&&self.nested_modal_window_id().is_none()
        &&self.edit_text==self.current_value()&&!self.cell_editor_open()));`],
  ["manual_workspace.rs","show",
    "for (field,response) in recipient_keys.into_iter().zip(responses.into_iter()){",
    "for (field_index,(field,response)) in recipient_keys.into_iter().zip(responses.into_iter()).enumerate(){"],
  ["manual_workspace.rs","show",
    `let (editing,navigation,finished)=self.selected_cell_editor_on_rect(
      fields,response.rect,source_highlight::is_active(active_link.as_ref(),&key),busy);`,
    `let (editing,navigation,finished)=self.selected_cell_editor_on_rect(
      fields,response.rect,recipient_highlights.states(field_index,crate::one_touch::recipient(fields,field_index)),busy);`],
  // Exact clip forwarding changes paint/hit behavior, not layout allocation.
  // Full original fingerprints and independent clip contracts are retained.
  ["manual_workspace.rs","show",
    `let (editing,navigation,finished)=self.selected_cell_editor_on_rect(
      fields,response.rect,recipient_highlights.states(field_index,crate::one_touch::recipient(fields,field_index)),busy);`,
    `let (editing,navigation,finished)=self.selected_cell_editor_on_rect(
      fields,response.rect,response.interact_rect,recipient_highlights.states(field_index,crate::one_touch::recipient(fields,field_index)),busy);`],
  ["manual_workspace.rs","show",
    "manual_assignment_drop_hit(fields,response.rect,drag_pointer)",
    "manual_assignment_drop_hit(fields,response.interact_rect,drag_pointer)"],
  ["manual_workspace.rs","show",
    "paint_manual_assignment_recommendation(fields,response.rect,hovered)",
    "paint_manual_assignment_recommendation(fields,response.interact_rect,hovered)"],
  ["manual_workspace.rs","show",
    "self.selected_cell_editor_on_rect(items_ui,response.rect,source_highlight::is_active(active_link.as_ref(),key),busy)",
    "self.selected_cell_editor_on_rect(items_ui,response.rect,response.rect,source_highlight::is_active(active_link.as_ref(),key),busy)"],
  ["manual_workspace.rs","show",
    "self.selected_cell_editor_on_rect(items_ui,rect,false,busy)",
    "self.selected_cell_editor_on_rect(items_ui,rect,rect,false,busy)"]
].map(([file,owner,before,after])=>({
  file,owner,before:tokenizeRust(before).map(t=>t.v),after:tokenizeRust(after).map(t=>t.v)
}));
function contentSizingFingerprint(tokens,file,owner){
  let out=tokens;
  for(const rule of recipientStateEquivalences){
    if(rule.file!==file||rule.owner!==owner)continue;
    const next=[];
    for(let i=0;i<out.length;){
      if(out[i]===rule.before[0]&&rule.before.every((token,j)=>out[i+j]===token)){
        next.push(...rule.after);i+=rule.before.length;
      }else next.push(out[i++]);
    }
    out=next;
  }
  return out.join(" ");
}

// New content-driven scroll regions must reserve their parent footprint
// through the common layout owner. This is a hard differential gate, not
// an advisory from the older conditional allocation heuristic.
export function scanContentSizing(source,file){
  if(source.startsWith("#![cfg(test)]")||/(?:^|\/)(?:tests|regression_tests|ui_regressions|ui_test_support|test_workspace_init|[^/]+_tests)\.rs$/.test(file))return [];
  const tokens=tokenizeRust(source),v=tokens.map(t=>t.v);
  const pairs=new Map(),stack=[];
  for(let i=0;i<v.length;i++){
    if(tokens[i].kind==="literal")continue;
    if(["(","[","{"].includes(v[i]))stack.push(i);
    else if([")","]","}"].includes(v[i])){
      const a=stack.pop();
      if(a!==undefined&&{"(":")","[":"]","{":"}"}[v[a]]===v[i])pairs.set(a,i);
    }
  }
  const tests=[],fixed=[],functions=[];
  const norm=(a,b)=>v.slice(a,b).join(" ");
  const fixedNames=new Set(["fixed_result_viewport","fixed_row","search_body","reception_goods_viewport","reception_section_scroll","reception_docked_goods_scroll"]);
  const isFixed=i=>fixedNames.has(v[i])&&v[i-1]==="::"&&
    (v[i-2]==="ui_layout"||(v[i-2]==="scrollbar"&&v[i]==="fixed_result_viewport"))&&v[i+1]==="("&&pairs.has(i+1);
  for(let i=0;i<v.length;i++){
    if(tokens[i].kind==="literal")continue;
    if(v[i]==="#"&&norm(i,i+7)==="# [ cfg ( test ) ]"){
      let j=i+7;
      while(j<v.length&&v[j]!=="{"&&v[j]!==";")j++;
      if(v[j]==="{"&&pairs.has(j))tests.push([i,pairs.get(j)]);
    }
    if(isFixed(i)||(v[i-1]==="."&&v[i]==="fixed_form_region"&&v[i+1]==="("&&pairs.has(i+1)))fixed.push([i+1,pairs.get(i+1)]);
    if(v[i]==="fn"&&v[i+1]){
      let j=i+2;
      while(j<v.length&&v[j]!=="{"&&v[j]!==";"){
        if(["(","["].includes(v[j])&&pairs.has(j))j=pairs.get(j)+1;else j++;
      }
      if(v[j]==="{"&&pairs.has(j))functions.push({start:j,end:pairs.get(j),name:v[i+1]});
    }
  }
  const inside=(ranges,i)=>ranges.some(([a,b])=>a<i&&i<b);
  const args=(open)=>{
    const out=[];let start=open+1,end=pairs.get(open);
    for(let i=start;i<end;i++){
      if(["(","[","{"].includes(v[i])&&pairs.has(i)){i=pairs.get(i);continue;}
      if(v[i]===","){out.push([start,i]);start=i+1;}
    }
    if(start<end)out.push([start,end]);
    return out;
  };
  // Accept a shared fixed owner as the body of the closure, not a
  // token elsewhere in the function, a comment, or an unrelated sibling.
  const fixedBody=(open)=>{
    const last=args(open).at(-1);
    if(!last)return false;
    let [a,b]=last;
    if(v[a]!=="|")return false;
    a++;
    while(a<b&&v[a]!=="|")a++;
    if(a>=b)return false;
    a++;
    if(v[a]==="{"&&pairs.get(a)===b-1){a++;b--;}
    if(v[b-1]===";")b--;
    if(v[a]==="crate"&&v[a+1]==="::")a+=2;
    return v[a+1]==="::"&&isFixed(a+2)&&pairs.get(a+3)===b-1;
  };
  const owners=new Set(["ui_layout.rs","ui_layout/geometry.rs","scrollbar/mod.rs","popup/mod.rs","table/mod.rs","card/mod.rs"]);
  const hits=[];
  const report=(i,end,rule)=>{
    const fn=functions.filter(f=>f.start<i&&i<f.end).at(-1)?.name??"<module>";
    const body=v.slice(Math.max(0,i-2),end+1);
    hits.push({line:tokens[i].line,kind:"content-sizing",
      signature:fn+" | "+rule+" | "+contentSizingFingerprint(body,file,fn),
      originalSignature:fn+" | "+rule+" | "+body.join(" ")});
  };
  for(let i=0;i<v.length;i++){
    if(tokens[i].kind==="literal"||inside(tests,i)||v[i+1]!=="("||!pairs.has(i+1))continue;
    const end=pairs.get(i+1);
    if(isFixed(i)&&["fixed_result_viewport","search_body"].includes(v[i])){
      const height=args(i+1)[v[i]==="search_body"?1:2];
      if(height&&/\.\s+(?:len|count|lines)\s+\(/.test(norm(...height)))
        report(i,end,"viewport height must not depend on content count");
    }
    if(v[i-1]==="."&&v[i]==="fixed_form_region"){
      const height=args(i+1)[1];
      if(height&&/\.\s+(?:len|count|lines)\s+\(/.test(norm(...height)))
        report(i,end,"fixed form height must not depend on content count");
    }
    if(owners.has(file)||inside(fixed,i))continue;
    if(v[i]==="preview_surface_frame"&&v[i-1]==="::"&&v[i-2]==="card"){
      const show=end+3;
      if(v[end+1]!=="."||v[end+2]!=="show"||v[show]!=="("||!pairs.has(show)||!fixedBody(show))
        report(i,pairs.get(show)??end,"preview must render through a fixed shared viewport");
    }
    if(v[i-1]==="."&&["scroll_region","body_region","framed_region"].includes(v[i])){
      if(!fixedBody(i+1))report(i,end,"new modal region must reserve its body through a shared fixed layout");
    }
    if(v[i]==="scroll_area"&&(v[i-1]==="::"||v[i-1]!==".")&&v[i-1]!=="fn"){
      let chain=end;
      while(v[chain+1]==="."&&v[chain+3]==="("&&pairs.has(chain+3))chain=pairs.get(chain+3);
      report(i,chain,"new screen scroll must use a shared fixed viewport or existing fixed table owner");
    }
  }
  return hits;
}

function additions(before,after){
  const counts=new Map();for(const x of before)counts.set(x.signature,(counts.get(x.signature)||0)+1);
  return after.filter(x=>{const n=counts.get(x.signature)||0;if(n){counts.set(x.signature,n-1);return false;}return true;});
}

export { scan, additions };

function selfTest(){
  const cases=[
  [
    "if pending && crate::button::action(items_ui,\"상품 선택 취소\",ButtonRole::Quiet,true).clicked(){undo();}",
    1
  ],
  [
    "if let Some(error)=error { ui.label(error); ui.add_space(8.0); }",
    2
  ],
  [
    "components::fixed_row(ui,size,layout,|slot|{if busy{slot.label(\"busy\");}});",
    0
  ],
  [
    "if busy { components::fixed_row(ui,size,layout,|slot|{slot.label(\"busy\");}); }",
    1
  ],
  [
    "if let Some(error)=error { ui.label(r#\"{ }\"#); } // ui.label(\"comment\")",
    1
  ],
  [
    "#[cfg(test)] mod tests { fn t(){if busy{ui.label(\"test\");}} }",
    0
  ],
  [
    "if ready { ui.label(\"ready\"); } else { ui.label(\"wait\"); }",
    2
  ],
  [
    "if expanded { ui.label(\"details\"); }",
    0
  ],
  [
    "crate::button::action(ui,\"save\",ButtonRole::Standard,!busy);",
    0
  ]
];
  for(const [source,count] of cases)assert.equal(scan(source).length,count,source);
  const one=scan(cases[0][0]);
  assert.equal(additions(one,one).length,0);
  assert.equal(additions(one,[...one,...one]).length,1);
  assert.equal(additions([],one).length,1);
  assert.equal(additions(one,[]).length,0);
  const prior=scan('if pending && theme::action(ui,"save",role,enabled).clicked(){submit();}');
  const moved=scan('if pending && crate::button::action(ui,"save",role,enabled).clicked(){submit();}');
  assert.equal(additions(prior,moved).length,0);
  assert.equal(additions(prior,scan('if pending && crate::button::action(ui,"delete",role,enabled).clicked(){submit();}')).length,1);
  assert.equal(additions(prior,scan('if pending && retry && crate::button::action(ui,"save",role,enabled).clicked(){submit();}')).length,1);
  assert.equal(additions(prior,[...moved,...moved]).length,1);
  const oldDropdown=scan('if ready { ui.horizontal(|line|{components::management_dropdown_values(line,a,b,c,d);}); }');
  const newDropdown=scan('if ready { ui.horizontal(|line|{crate::dropdown::management_dropdown_values(line,a,b,c,d);}); }');
  assert.equal(additions(oldDropdown,newDropdown).length,0);
  assert.equal(additions(oldDropdown,scan('if ready { ui.horizontal(|line|{crate::dropdown::management_dropdown_values(line,a,b,c,e);}); }')).length,1);
  const oldHeader=scan('if rollback_pending { components::reception_item_header_action(ui,true,enabled); }');
  const newHeader=scan('if rollback_pending { crate::button::reception_item_header_action(ui,true,enabled); }');
  assert.equal(additions(oldHeader,newHeader).length,0);
  assert.equal(additions(oldHeader,scan('if rollback_pending { crate::button::reception_item_header_action(ui,false,enabled); }')).length,1);
  const oldSlot=scan('if busy { components::fixed_status_slot(ui,w,h,text,tip,color); }');
  const newSlot=scan('if busy { crate::ui_layout::fixed_status_slot(ui,w,h,text,tip,color); }');
  assert.equal(oldSlot.length,1);
  assert.equal(additions(oldSlot,newSlot).length,0);
  assert.equal(additions(oldSlot,scan('if busy { crate::ui_layout::fixed_status_slot(ui,w,h,other,tip,color); }')).length,1);
  const contentCases=[
    ['fn render(){card::preview_surface_frame().show(ui,|body|{body.label(text);});}',1],
    ['fn render(){card::preview_surface_frame().show(ui,|body|{crate::ui_layout::fixed_result_viewport(body,"preview",height,|text|{text.label(value);});});}',0],
    ['fn render(){workspace.scroll_region("body",h,|ui|{for r in rows{ui.label(r);}});}',1],
    ['fn render(){workspace.body_region(|ui|crate::ui_layout::fixed_result_viewport(ui,"list",h,|list|{for r in rows{list.label(r);}}));}',0],
    ['fn render(){workspace.body_region(|ui|{crate::ui_layout::fixed_result_viewport(ui,"list",h,|list|{});ui.label(value);});}',1],
    ['fn render(){crate::scrollbar::scroll_area(axes).max_height(h).show(ui,|body|{});}',1],
    ['fn render(){crate::ui_layout::fixed_result_viewport(ui,"list",rows.len() as f32 * 22.0,|body|{});}',1],
    ['#[cfg(test)] mod tests{fn t(){card::preview_surface_frame().show(ui,|body|{});}}',0],
    ['fn render(){crate::ui_layout::fixed_row(ui,size,layout,|body|{crate::scrollbar::scroll_area(axes).show(body,|list|{});});}',0],
    ['fn render(){workspace.scroll_region("body",h,|ui|{ui.label("fixed_result_viewport");});}',1],
    ['fn render(){workspace.fixed_form_region("body",h,|ui|{ui.label(value);});}',0],
    ['fn render(){workspace.fixed_form_region("body",rows.len() as f32,|ui|{ui.label(value);});}',1],
    ["fn render(){workspace.body_region(|body|{ui_layout::search_body(body,h,|body,list_height,button_width|{ui_layout::fixed_result_viewport(body,\"results\",list_height,|list|{});});});}",0],
    ["fn render(){workspace.body_region(|body|{other::search_body(body,h,|body,list_height,button_width|{});});}",1],
    ["fn render(){workspace.body_region(|body|{ui_layout::search_body(body,rows.len() as f32,|body,list_height,button_width|{});});}",1],
    ["fn render(){workspace.body_region(|body|{ui_layout::search_body(body,h,|body,list_height,button_width|{});body.label(value);});}",1],
  ];
  for(const [source,count] of contentCases)assert.equal(scanContentSizing(source,"new_screen.rs").length,count,source);
  const sizingHit=scanContentSizing(contentCases[0][0],"new_screen.rs");
  assert.equal(additions(sizingHit,sizingHit).length,0);
  assert.equal(additions([],sizingHit).length,1);
  // A complete old/new semantic migration may compare equal, but its
  // legacy viewport still counts as a violation without a baseline.
  let equivalenceCases=0;
  for(const rule of recipientStateEquivalences){
    const complete=fragment=>fragment.join(" ")+(fragment.at(-1)==="{"?" }":"");
    const wrap=body=>`fn ${rule.owner}(){scroll_area(axes).id_salt("legacy").max_height(h).show(ui,|fields|{${body}});}`;
    const before=wrap(complete(rule.before)),after=wrap(complete(rule.after));
    const old=scanContentSizing(before,rule.file),current=scanContentSizing(after,rule.file);
    assert.equal(old.length,1);assert.equal(current.length,1);
    assert.equal(additions(old,current).length,0,rule.owner+" state equivalence");
    assert.notEqual(old[0].originalSignature,current[0].originalSignature,rule.owner+" original body");
    for(const mutation of [
      after.replace("max_height(h)","max_height(rows.len() as f32)"),
      after.replace('id_salt("legacy")','id_salt("other")'),
      after.replace(".show(ui,", ".auto_shrink([true,true]).show(ui,"),
      wrap(complete(rule.after)+" fields.add_space(8.0);"),
      wrap("if busy {"+complete(rule.after)+"}"),
      wrap(complete(rule.after)+" scroll_area(axes).show(fields,|ui|{});"),
      after.replace("scroll_area(axes)","scroll_area(other_axes)"),
      after.replace(".show(ui,", ".show(other_ui,"),
    ]){
      assert.notEqual(mutation,after,"mutation must modify source");
      assert.ok(additions(old,scanContentSizing(mutation,rule.file)).length>0,mutation);
      equivalenceCases++;
    }
    assert.equal(additions(old,[...current,...current]).length,1);
    assert.equal(additions([],current).length,1);
    assert.equal(additions(scanContentSizing(before,"unrelated.rs"),scanContentSizing(after,"unrelated.rs")).length,1);
    equivalenceCases+=7;
  }
  console.log("EGUI_CONTENT_SIZING_EQUIVALENCE_SELFTEST_PASS",equivalenceCases);
  console.log("EGUI_STATE_LAYOUT_SELFTEST_PASS",cases.length+15+contentCases.length+2);
}

function main(){
  selfTest();
  if(process.argv.includes("--self-test"))return;
  const root=resolve(fileURLToPath(new URL("..",import.meta.url)));
  const dir=resolve(root,"egui-app/src");
  const walk=p=>readdirSync(p,{withFileTypes:true}).flatMap(e=>e.isDirectory()?walk(resolve(p,e.name)):e.name.endsWith(".rs")?[resolve(p,e.name)]:[]);
  const files=walk(dir);
  const baseIndex=process.argv.indexOf("--base");
  const base=baseIndex>=0?process.argv[baseIndex+1]:null;
  const git=(...args)=>execFileSync("git",args,{cwd:root,encoding:"utf8",maxBuffer:64*1024*1024,stdio:["ignore","pipe","pipe"]});
  if(base){assert.match(base,/^[0-9a-f]{40}$/i,"base must be a full commit SHA");git("cat-file","-e",base+"^{commit}");}
  const oldPaths=base?new Set(git("ls-tree","-r","--name-only",base,"--","egui-app/src").trim().split("\n")):new Set();
  let total=0;const introduced=[],sizingFailures=[];
  for(const abs of files){
    const path=relative(root,abs).replaceAll("\\","/");
    const source=readFileSync(abs,"utf8");
    if(source.startsWith("#![cfg(test)]"))continue;
    const current=scan(source);total+=current.length;
    const oldSource=base&&oldPaths.has(path)?git("show",base+":"+path):"";
    const before=scan(oldSource);
    const fresh=base?additions(before,current):current;
    for(const hit of fresh)introduced.push({...hit,path});
    const sizing=scanContentSizing(source,path.replace(/^egui-app\/src\//,""));
    const oldSizing=scanContentSizing(oldSource,path.replace(/^egui-app\/src\//,""));
    for(const hit of additions(oldSizing,sizing))sizingFailures.push({...hit,path});
  }
  for(const hit of introduced)console.log(hit.path+":"+hit.line+" "+hit.kind+" "+hit.signature.slice(0,260));
  console.log("EGUI_STATE_LAYOUT_AUDIT",JSON.stringify({files:files.length,candidates:total,newCandidates:introduced.length,base}));
  if(base&&introduced.length){console.warn("ADVISORY: Review new conditional allocations with rendered Rect invariance tests.");if(!process.argv.includes("--advisory"))process.exitCode=1;}
  for(const hit of sizingFailures)console.error("FAIL: "+hit.path+":"+hit.line+" "+hit.signature.slice(0,320));
  console.log("EGUI_CONTENT_SIZING_GATE",JSON.stringify({newViolations:sizingFailures.length,base}));
  if(sizingFailures.length)process.exitCode=1; // --advisory never weakens this gate
  if(process.argv.includes("--require-base")&&!base){console.error("Missing comparison base");process.exitCode=1;}
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))main();
