//! SC-01/02: typed policy contract and read-only legacy migration defaults.
//! No order mutation, registry lookup, persistence or runtime activation.
//! A parsed policy is structurally valid, not proof that referenced masters
//! exist or that the new workflow is ready to run.

use serde_json::{json, Value};

pub const VERSION: u64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkflowPolicy { ClientOrder, DirectShipment }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PricingPolicy { ClientTier, RetailPrice, RegisteredTier(String) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaymentPolicy { ClientTerms, DirectSettlement }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SenderPolicy { RecognizedClient, BusinessDefault, RegisteredSender }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FreightPolicy { DeliveryGroup, RegisteredTariff(String) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VatPolicy {
    pub enabled: bool,
    pub rate_bps: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SalesChannelPolicy {
    pub workflow: WorkflowPolicy,
    pub pricing: PricingPolicy,
    pub payment: PaymentPolicy,
    pub sender: SenderPolicy,
    pub freight: FreightPolicy,
    pub vat: VatPolicy,
}

fn exact_keys(value: &Value, keys: &[&str]) -> Result<(), String> {
    let map = value.as_object().ok_or("판매 경로 정책 형식 오류")?;
    if map.len() != keys.len() || keys.iter().any(|key| !map.contains_key(*key)) {
        return Err("판매 경로 정책 항목을 확인하세요.".into());
    }
    Ok(())
}

fn reference_id(value: &Value) -> Result<&str, String> {
    value.as_str().filter(|id| !id.is_empty() && id.trim() == *id)
        .ok_or_else(|| "판매 경로 정책 연결 ID를 확인하세요.".into())
}

impl SalesChannelPolicy {
    /// Parse the versioned policy object only. Unknown versions, fields and
    /// option codes never silently acquire legacy defaults.
    pub fn parse(value: &Value) -> Result<Self, String> {
        exact_keys(value, &["version", "workflow", "pricing", "payment", "sender", "freight", "vat"])?;
        if value["version"].as_u64() != Some(VERSION) {
            return Err("지원하지 않는 판매 경로 정책 버전입니다.".into());
        }
        let workflow = match value["workflow"].as_str() {
            Some("CLIENT_ORDER") => WorkflowPolicy::ClientOrder,
            Some("DIRECT_SHIPMENT") => WorkflowPolicy::DirectShipment,
            _ => return Err("업무 처리 방식을 확인하세요.".into()),
        };
        let pricing = match value["pricing"].as_str() {
            Some("CLIENT_TIER") => PricingPolicy::ClientTier,
            Some("RETAIL_PRICE") => PricingPolicy::RetailPrice,
            _ if value["pricing"].is_object() => {
                let option = &value["pricing"];
                exact_keys(option, &["kind", "tierId"])?;
                if option["kind"] != "REGISTERED_TIER" {
                    return Err("가격 기준을 확인하세요.".into());
                }
                PricingPolicy::RegisteredTier(reference_id(&option["tierId"])?.into())
            }
            _ => return Err("가격 기준을 확인하세요.".into()),
        };
        let payment = match value["payment"].as_str() {
            Some("CLIENT_TERMS") => PaymentPolicy::ClientTerms,
            Some("DIRECT_SETTLEMENT") => PaymentPolicy::DirectSettlement,
            _ => return Err("결제 기준을 확인하세요.".into()),
        };
        let sender = match value["sender"].as_str() {
            Some("RECOGNIZED_CLIENT") => SenderPolicy::RecognizedClient,
            Some("BUSINESS_DEFAULT") => SenderPolicy::BusinessDefault,
            Some("REGISTERED_SENDER") => SenderPolicy::RegisteredSender,
            _ => return Err("송하인 기준을 확인하세요.".into()),
        };
        let freight = match value["freight"].as_str() {
            Some("DELIVERY_GROUP") => FreightPolicy::DeliveryGroup,
            _ if value["freight"].is_object() => {
                let option = &value["freight"];
                exact_keys(option, &["kind", "tariffId"])?;
                if option["kind"] != "REGISTERED_TARIFF" {
                    return Err("운임 정책을 확인하세요.".into());
                }
                FreightPolicy::RegisteredTariff(reference_id(&option["tariffId"])?.into())
            }
            _ => return Err("운임 정책을 확인하세요.".into()),
        };
        let vat = &value["vat"];
        exact_keys(vat, &["enabled", "rateBps"])?;
        let enabled = vat["enabled"].as_bool().ok_or("부가세 적용 여부를 확인하세요.")?;
        let rate_bps = vat["rateBps"].as_u64().filter(|n| *n <= 10_000)
            .ok_or("부가세율이 허용 범위를 벗어났습니다.")? as u32;
        let policy = Self { workflow, pricing, payment, sender, freight, vat: VatPolicy { enabled, rate_bps } };
        policy.validate()?;
        Ok(policy)
    }

    /// Structural and cross-policy validation, not master-record validation.
    pub fn validate(&self) -> Result<(), String> {
        match (self.workflow, self.payment) {
            (WorkflowPolicy::ClientOrder, PaymentPolicy::ClientTerms) |
            (WorkflowPolicy::DirectShipment, PaymentPolicy::DirectSettlement) => {}
            _ => return Err("업무 처리 방식과 결제 기준이 일치하지 않습니다.".into()),
        }
        if self.workflow == WorkflowPolicy::DirectShipment &&
            (self.pricing == PricingPolicy::ClientTier || self.sender == SenderPolicy::RecognizedClient) {
            return Err("거래처 없는 주문에는 거래처 기준 정책을 적용할 수 없습니다.".into());
        }
        if self.vat.rate_bps > 10_000 {
            return Err("부가세율이 허용 범위를 벗어났습니다.".into());
        }
        if let PricingPolicy::RegisteredTier(id) = &self.pricing {
            reference_id(&json!(id))?;
        }
        if let FreightPolicy::RegisteredTariff(id) = &self.freight {
            reference_id(&json!(id))?;
        }
        Ok(())
    }

    /// Canonical storage shape. The channel's existing senderId is separate.
    pub fn to_value(&self) -> Result<Value, String> {
        self.validate()?;
        Ok(json!({
            "version": VERSION,
            "workflow": match self.workflow {
                WorkflowPolicy::ClientOrder => "CLIENT_ORDER",
                WorkflowPolicy::DirectShipment => "DIRECT_SHIPMENT",
            },
            "pricing": match &self.pricing {
                PricingPolicy::ClientTier => json!("CLIENT_TIER"),
                PricingPolicy::RetailPrice => json!("RETAIL_PRICE"),
                PricingPolicy::RegisteredTier(id) => json!({"kind":"REGISTERED_TIER","tierId":id}),
            },
            "payment": match self.payment {
                PaymentPolicy::ClientTerms => "CLIENT_TERMS",
                PaymentPolicy::DirectSettlement => "DIRECT_SETTLEMENT",
            },
            "sender": match self.sender {
                SenderPolicy::RecognizedClient => "RECOGNIZED_CLIENT",
                SenderPolicy::BusinessDefault => "BUSINESS_DEFAULT",
                SenderPolicy::RegisteredSender => "REGISTERED_SENDER",
            },
            "freight": match &self.freight {
                FreightPolicy::DeliveryGroup => json!("DELIVERY_GROUP"),
                FreightPolicy::RegisteredTariff(id) => json!({"kind":"REGISTERED_TARIFF","tariffId":id}),
            },
            "vat": {"enabled":self.vat.enabled,"rateBps":self.vat.rate_bps},
        }))
    }
}

/// Missing policy is an unconfigured existing channel, not an implicit
/// migration. Explicit null/malformed policy is an error. Do not permit
/// hidden, stale sender overrides in a configured channel.
pub fn read_channel_policy(channel: &Value) -> Result<Option<SalesChannelPolicy>, String> {
    if !channel.is_object() { return Err("판매 경로 형식 오류".into()); }
    let Some(value) = channel.get("policy") else { return Ok(None); };
    let policy = SalesChannelPolicy::parse(value)?;
    match (policy.sender, channel.get("senderId")) {
        (SenderPolicy::RegisteredSender, Some(id)) => { reference_id(id)?; }
        (SenderPolicy::RegisteredSender, None) => return Err("등록 송하인을 선택하세요.".into()),
        (_, None) => {}
        (_, Some(id)) if id.as_str() == Some("") => {}
        _ => return Err("송하인 기준과 연결 송하인이 일치하지 않습니다.".into()),
    }
    Ok(Some(policy))
}

/// Legacy identity is intentionally distinct from a new-channel policy.
/// Historical retail used a different external-payment/queue path and
/// must never acquire the direct-shipment V1 defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegacyOrderKind { Agency, Dealer, DirectShipmentV1, HistoricalRetail, Unspecified }

pub fn classify_legacy_order(order: &Value) -> Result<LegacyOrderKind, String> {
    if !order.is_object() { return Err("주문 형식 오류".into()); }
    let kind = match order.get("orderType") {
        None | Some(Value::Null) => "",
        Some(value) => value.as_str().ok_or("기존 주문 유형 형식 오류")?,
    };
    let marker = order.get("directShipmentVersion").filter(|v| !v.is_null());
    match (kind, marker) {
        ("AGENCY", None) => Ok(LegacyOrderKind::Agency),
        ("DEALER", None) => Ok(LegacyOrderKind::Dealer),
        ("RETAIL", _) if super::is_direct_shipment(order) => Ok(LegacyOrderKind::DirectShipmentV1),
        ("RETAIL", None) => Ok(LegacyOrderKind::HistoricalRetail),
        ("", None) => Ok(LegacyOrderKind::Unspecified),
        _ => Err("기존 주문 유형 또는 직접발송 버전을 확인하세요.".into()),
    }
}

/// Suggested defaults for NEW channels, not a re-interpretation of the
/// actual sender, prices, VAT, freight or payment on any historical order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MigrationFreight { DeliveryGroup, RegisterLegacyDirectTariff }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MigrationDefaults {
    pub workflow: WorkflowPolicy,
    pub pricing: PricingPolicy,
    pub payment: PaymentPolicy,
    pub sender: SenderPolicy,
    pub freight: MigrationFreight,
    pub vat: VatPolicy,
}

pub fn migration_defaults(kind: LegacyOrderKind) -> Option<MigrationDefaults> {
    match kind {
        LegacyOrderKind::Agency | LegacyOrderKind::Dealer => Some(MigrationDefaults {
            workflow: WorkflowPolicy::ClientOrder,
            pricing: PricingPolicy::ClientTier,
            payment: PaymentPolicy::ClientTerms,
            sender: if kind == LegacyOrderKind::Agency { SenderPolicy::RecognizedClient } else { SenderPolicy::BusinessDefault },
            freight: MigrationFreight::DeliveryGroup,
            vat: VatPolicy { enabled: false, rate_bps: 1000 },
        }),
        LegacyOrderKind::DirectShipmentV1 => Some(MigrationDefaults {
            workflow: WorkflowPolicy::DirectShipment,
            pricing: PricingPolicy::RetailPrice,
            payment: PaymentPolicy::DirectSettlement,
            sender: SenderPolicy::BusinessDefault,
            // The existing direct tariff must be registered in SC-04.
            // No synthetic tariff ID or second copy of its amounts.
            freight: MigrationFreight::RegisterLegacyDirectTariff,
            vat: VatPolicy { enabled: true, rate_bps: 0 },
        }),
        LegacyOrderKind::HistoricalRetail | LegacyOrderKind::Unspecified => None,
    }
}

/// Explicit template selection only: never infer an old route from a channel
/// name, platform, or product. No orders or registry rows are modified here.
pub const LEGACY_TEMPLATES:[(&str,&str);3]=[
    ("AGENCY","대리발송"),("DEALER","대리점 납품"),("DIRECT_SHIPMENT_V1","직접발송")
];
pub fn legacy_template_policy(key:&str)->Result<SalesChannelPolicy,String>{
    let kind=match key{
        "AGENCY"=>LegacyOrderKind::Agency,
        "DEALER"=>LegacyOrderKind::Dealer,
        "DIRECT_SHIPMENT_V1"=>LegacyOrderKind::DirectShipmentV1,
        _=>return Err("이전할 기존 업무 경로를 선택하세요.".into()),
    };
    let defaults=migration_defaults(kind).ok_or("이전할 업무 정책이 없습니다.")?;
    Ok(SalesChannelPolicy{
        workflow:defaults.workflow,pricing:defaults.pricing,payment:defaults.payment,sender:defaults.sender,
        freight:match defaults.freight{
            MigrationFreight::DeliveryGroup=>FreightPolicy::DeliveryGroup,
            MigrationFreight::RegisterLegacyDirectTariff=>FreightPolicy::RegisteredTariff(super::amount_freight::LEGACY_DIRECT_TARIFF_ID.into()),
        },
        vat:defaults.vat,
    })
}

/// Stage a policy on the explicitly selected existing or new channel row.
/// Preserve every other field. Existing explicit sender overrides need
/// separate review: never discard them while applying a template.
pub fn stage_legacy_channel(row:&Value,key:&str)->Result<Value,String>{
    if !row.is_object(){return Err("판매 경로 형식 오류".into());}
    let policy=legacy_template_policy(key)?.to_value()?;
    if let Some(previous)=row.get("policy"){
        if previous==&policy{return Ok(row.clone());}
        return Err("이미 등록된 업무 정책을 이전 기능으로 덮어쓸 수 없습니다.".into());
    }
    let mut next=row.clone();
    next["policy"]=policy;
    read_channel_policy(&next)?;
    Ok(next)
}

#[cfg(test)]
#[test]
fn stage_legacy_channel_is_explicit_non_destructive_and_idempotent(){
    let old=json!({"id":"c","name":"임의 명칭","businessId":"b","platform":"B2B 접수","accountId":"a","active":true});
    let next=stage_legacy_channel(&old,"AGENCY").unwrap();
    assert!(old.get("policy").is_none());
    for (key,value) in old.as_object().unwrap(){assert_eq!(&next[key],value);}
    assert_eq!(stage_legacy_channel(&next,"AGENCY").unwrap(),next);
    assert!(stage_legacy_channel(&next,"DEALER").is_err());
    assert!(stage_legacy_channel(&old,"RETAIL").is_err());
    let mut conflict=old.clone();conflict["senderId"]=json!("existing");
    assert!(stage_legacy_channel(&conflict,"DEALER").is_err());
    let direct=stage_legacy_channel(&old,"DIRECT_SHIPMENT_V1").unwrap();
    assert_eq!(direct["policy"]["freight"]["tariffId"],super::amount_freight::LEGACY_DIRECT_TARIFF_ID);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client_policy() -> Value {
        json!({"version":1,"workflow":"CLIENT_ORDER","pricing":"CLIENT_TIER",
            "payment":"CLIENT_TERMS","sender":"RECOGNIZED_CLIENT","freight":"DELIVERY_GROUP",
            "vat":{"enabled":false,"rateBps":1000}})
    }

    #[test]
    fn channel_policy_round_trip_and_missing_policy_are_distinct() {
        let policy = client_policy();
        assert_eq!(SalesChannelPolicy::parse(&policy).unwrap().to_value().unwrap(), policy);
        assert_eq!(read_channel_policy(&json!({"name":"가상 판매 경로","senderId":"old"})).unwrap(), None);
        assert!(read_channel_policy(&json!({"policy":null})).is_err());
        let mut configured = client_policy();
        configured["pricing"] = json!({"kind":"REGISTERED_TIER","tierId":"price4"});
        configured["freight"] = json!({"kind":"REGISTERED_TARIFF","tariffId":"tariff-1"});
        configured["sender"] = json!("REGISTERED_SENDER");
        let channel = json!({"policy":configured,"senderId":"sender-1"});
        let parsed = read_channel_policy(&channel).unwrap().unwrap();
        assert_eq!(parsed.to_value().unwrap(), channel["policy"]);
    }

    #[test]
    fn policy_shape_and_version_fail_closed() {
        for (key, value) in [
            ("version", json!(2)), ("version", json!("1")), ("workflow", json!("UNKNOWN")),
            ("pricing", json!({"kind":"REGISTERED_TIER","tierId":" "})),
            ("freight", json!({"kind":"REGISTERED_TARIFF","tariffId":""})),
            ("vat", json!({"enabled":true,"rateBps":10001})),
            ("vat", json!({"enabled":"true","rateBps":0})),
        ] {
            let mut policy = client_policy();
            policy[key] = value;
            assert!(SalesChannelPolicy::parse(&policy).is_err(), "{key}");
        }
        let mut policy = client_policy();
        policy["unknown"] = json!(true);
        assert!(SalesChannelPolicy::parse(&policy).is_err());
        policy.as_object_mut().unwrap().remove("unknown");
        policy.as_object_mut().unwrap().remove("payment");
        assert!(SalesChannelPolicy::parse(&policy).is_err());
    }

    #[test]
    fn incompatible_direct_workflow_and_hidden_sender_are_rejected() {
        let mut policy = client_policy();
        policy["workflow"] = json!("DIRECT_SHIPMENT");
        assert!(SalesChannelPolicy::parse(&policy).is_err());
        policy["payment"] = json!("DIRECT_SETTLEMENT");
        assert!(SalesChannelPolicy::parse(&policy).is_err());
        policy["pricing"] = json!("RETAIL_PRICE");
        assert!(SalesChannelPolicy::parse(&policy).is_err());
        policy["sender"] = json!("BUSINESS_DEFAULT");
        assert!(SalesChannelPolicy::parse(&policy).is_ok());
        assert!(read_channel_policy(&json!({"policy":policy.clone(),"senderId":"stale"})).is_err());
        policy["sender"] = json!("REGISTERED_SENDER");
        assert!(read_channel_policy(&json!({"policy":policy.clone()})).is_err());
        assert!(read_channel_policy(&json!({"policy":policy,"senderId":"sender-1"})).is_ok());
    }

    #[test]
    fn legacy_identity_preserves_historical_retail_and_rejects_unknown_markers() {
        for (order, expected) in [
            (json!({"orderType":"AGENCY"}), LegacyOrderKind::Agency),
            (json!({"orderType":"DEALER"}), LegacyOrderKind::Dealer),
            (json!({"orderType":"RETAIL","directShipmentVersion":1}), LegacyOrderKind::DirectShipmentV1),
            (json!({"orderType":"RETAIL"}), LegacyOrderKind::HistoricalRetail),
            (json!({"orderType":"RETAIL","directShipmentVersion":null}), LegacyOrderKind::HistoricalRetail),
            (json!({}), LegacyOrderKind::Unspecified),
        ] {
            let before = order.clone();
            assert_eq!(classify_legacy_order(&order).unwrap(), expected);
            assert_eq!(order, before);
        }
        for order in [json!({"orderType":"RETAIL","directShipmentVersion":2}),
            json!({"orderType":"RETAIL","directShipmentVersion":"1"}),
            json!({"orderType":"AGENCY","directShipmentVersion":1}),
            json!({"orderType":"UNKNOWN"}), json!({"orderType":false})] {
            assert!(classify_legacy_order(&order).is_err());
        }
    }

    #[test]
    fn migration_defaults_never_reassign_historical_orders_or_invent_tariff() {
        let agency = migration_defaults(LegacyOrderKind::Agency).unwrap();
        let dealer = migration_defaults(LegacyOrderKind::Dealer).unwrap();
        assert_eq!(agency.sender, SenderPolicy::RecognizedClient);
        assert_eq!(dealer.sender, SenderPolicy::BusinessDefault);
        assert_eq!(agency.workflow, dealer.workflow);
        assert_eq!(agency.pricing, dealer.pricing);
        assert_eq!(agency.vat, VatPolicy { enabled:false, rate_bps:1000 });
        assert_eq!(dealer.vat, agency.vat);
        let direct = migration_defaults(LegacyOrderKind::DirectShipmentV1).unwrap();
        assert_eq!(direct.freight, MigrationFreight::RegisterLegacyDirectTariff);
        assert_eq!(direct.payment, PaymentPolicy::DirectSettlement);
        assert_eq!(direct.vat, VatPolicy { enabled:true, rate_bps:0 });
        assert!(migration_defaults(LegacyOrderKind::HistoricalRetail).is_none());
        assert!(migration_defaults(LegacyOrderKind::Unspecified).is_none());
    }
}
