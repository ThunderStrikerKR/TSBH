//! Read-only selection of persisted order identity. Never resolve current defaults.
use serde_json::Value;

#[derive(Clone,Copy,Default)]
pub(super) struct Scope<'a>{
    business:Option<&'a str>,
    channel:Option<&'a str>,
}
impl<'a> Scope<'a>{
    pub(super) fn from_payload(payload:&'a Value)->Result<Self,String>{
        let scope=&payload["businessScope"];
        if scope.is_null(){return Ok(Self::default());}
        if !scope.is_object(){return Err("사업자 조회 범위를 확인하세요.".into());}
        let id=|key:&str|->Result<Option<&'a str>,String>{
            let value=&scope[key];
            if value.is_null(){Ok(None)}else{
                value.as_str().map(Some).ok_or_else(||"사업자 / 판매 경로 조회 ID를 확인하세요.".into())
            }
        };
        Ok(Self{business:id("businessId")?,channel:id("salesChannelId")?})
    }
    pub(super) fn active(self)->bool{self.business.is_some()||self.channel.is_some()}
    pub(super) fn matches(self,order:&Value)->bool{
        self.business.is_none_or(|id|order["businessId"].as_str().unwrap_or("")==id)
            && self.channel.is_none_or(|id|order["salesChannelId"].as_str().unwrap_or("")==id)
    }
}
