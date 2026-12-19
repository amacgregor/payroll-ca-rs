//! `oracle t4`: a year of pays, with the T4 and RL-1 slips. The names are those of `schema/t4-request.schema.json`
//! and `schema/t4-result.schema.json`.

use super::{flag, keys, need, object, opt, put, whole, year, Refused};
use payroll_ca::pension::Plan;
use payroll_ca::slips::{Catch, EmploymentCode, Rl1, SlipPlace, Slips, Year, YearPay, T4};
use payroll_ca::Place;
use serde_json::{Map, Value};

const PAY_NUMBERS: [&str; 14] = ["I", "PI", "IE", "IP", "fedTax", "provTax", "C", "C2", "EI", "QPIP", "RPP", "U1", "DONATIONS", "QI"];
const PAY_OTHERS: [&str; 8] = ["province", "alone", "codes", "days", "catch", "boxes", "O", "rl1Codes"];

/// An object of amounts by name.
fn amounts(o: &Map<String, Value>, field: &str) -> Result<Option<Vec<(String, i64)>>, String> {
    let Some(v) = o.get(field) else { return Ok(None) };
    let entries = v.as_object().ok_or(format!("{field} must be an object"))?;
    entries.iter().map(|(k, x)| Ok((k.clone(), whole(k, x)?))).collect::<Result<_, _>>().map(Some)
}

fn catch(v: &Value) -> Result<Catch, String> {
    let o = object(v, "catch")?;
    keys(o, &["type", "gross", "crew", "wages", "share"], &[])?;
    let gross = need(o, "gross")?;
    let share = opt(o, "share").unwrap_or(10000);
    match need(o, "type")? {
        1 => Ok(Catch::Owner { gross, crew: opt(o, "crew").unwrap_or(0), wages: opt(o, "wages").unwrap_or(0), share }),
        // The other kind of catch has no field for these.
        2 if o.contains_key("crew") || o.contains_key("wages") => Err("crew and wages are for type 1".to_string()),
        2 => Ok(Catch::Crew { gross, share }),
        _ => Err("type must be 1 or 2".to_string()),
    }
}

fn pay(j: &Value) -> Result<YearPay, String> {
    let o = object(j, "a pay")?;
    keys(o, &PAY_NUMBERS, &PAY_OTHERS)?;
    let name = o.get("province").ok_or("missing field province")?.as_str().ok_or("province must be a string")?;
    let place = SlipPlace::from_code(name).ok_or(format!("unknown province {name}"))?;
    let mut x = YearPay::new(place, need(o, "I")?);
    let quebec = place == SlipPlace::Canada(Place::Quebec);
    x.pensionable_pay = opt(o, "PI");
    x.insurable_pay = opt(o, "IE");
    x.qpip_eligible_pay = opt(o, "IP");
    x.quebec_income = opt(o, "QI");
    x.days_worked = match o.get("days") {
        None => None,
        Some(v) => Some(whole("days", v)?),
    };
    let set = |field: &mut i64, k: &str| *field = opt(o, k).unwrap_or(*field);
    set(&mut x.federal_tax, "fedTax");
    set(&mut x.provincial_tax, "provTax");
    set(&mut x.cpp, "C");
    set(&mut x.cpp2, "C2");
    set(&mut x.ei, "EI");
    set(&mut x.qpip, "QPIP");
    set(&mut x.pension_contributions, "RPP");
    set(&mut x.union_dues, "U1");
    set(&mut x.donations, "DONATIONS");
    x.lump_alone = flag(o, "alone")?;
    if let Some(v) = o.get("codes") {
        for (k, amount) in v.as_object().ok_or("codes must be an object")? {
            // A code is a number, written without zeros in front.
            let code: u32 = k.parse().ok().filter(|c: &u32| c.to_string() == *k).ok_or(format!("unknown code {k}"))?;
            x.other_information.push((code, whole(k, amount)?));
        }
    }
    if let Some(v) = o.get("catch") {
        x.catch = Some(catch(v)?);
    }
    let boxes = amounts(o, "boxes")?;
    let kinds = amounts(o, "O")?;
    let codes = amounts(o, "rl1Codes")?;
    if !quebec {
        // The oracle refuses these outside Quebec, even with nothing in them. The typed API cannot tell an amount
        // of 0 or an empty list that is given from one that is not.
        if o.get("QPIP").is_some() && x.qpip == 0 {
            return Err("QPIP of 0 is given outside Quebec".to_string());
        }
        for (k, list) in [("boxes", &boxes), ("O", &kinds), ("rl1Codes", &codes)] {
            if list.as_ref().is_some_and(|l| l.is_empty()) {
                return Err(format!("{k} is given outside Quebec with nothing in it"));
            }
        }
    }
    x.quebec_boxes = boxes.unwrap_or_default();
    x.other_income = kinds.unwrap_or_default();
    x.quebec_codes = codes.unwrap_or_default();
    Ok(x)
}

fn plan(j: &Value) -> Result<Plan, String> {
    let o = object(j, "a plan")?;
    let get = |k: &str| opt(o, k).unwrap_or(0);
    match o.get("type").ok_or("missing field type")?.as_str() {
        Some("MP") => {
            keys(o, &["contributions", "forfeitures", "surplus"], &["type"])?;
            Ok(Plan::MoneyPurchase { contributions: get("contributions"), forfeitures: get("forfeitures"), surplus: get("surplus") })
        }
        Some("DPSP") => {
            keys(o, &["contributions", "forfeitures", "paidOut"], &["type"])?;
            Ok(Plan::ProfitSharing { contributions: get("contributions"), forfeitures: get("forfeitures"), paid_out: get("paidOut") })
        }
        Some("DB") => {
            keys(o, &["benefit", "offset"], &["type"])?;
            Ok(Plan::DefinedBenefit { benefit: need(o, "benefit")?, offset: opt(o, "offset").unwrap_or(60000) })
        }
        _ => Err("type must be MP, DPSP or DB".to_string()),
    }
}

/// The year of a request.
pub fn request(j: &Value) -> Result<Year, String> {
    let o = object(j, "a request")?;
    keys(o, &["year", "P", "PM", "ER", "compensation"], &["pays", "plans", "died", "CPT30", "dental", "work"])?;
    let mut y = Year::new(year(o)?, need(o, "P")?);
    let pays = o.get("pays").ok_or("missing field pays")?.as_array().ok_or("pays must be a list")?;
    y.pensionable_months = opt(o, "PM").unwrap_or(y.pensionable_months);
    y.ei_multiple = opt(o, "ER").unwrap_or(y.ei_multiple);
    y.compensation = opt(o, "compensation");
    y.dental_benefits_code = match o.get("dental") {
        None => None,
        Some(v) => Some(whole("dental", v)?),
    };
    y.employment_code = match o.get("work") {
        None => None,
        // The API has a name for each employment code, and none for another number.
        Some(v) => Some(v.as_u64().and_then(|n| u32::try_from(n).ok()).and_then(EmploymentCode::from_code).ok_or("work must be from 11 to 17")?),
    };
    for p in pays {
        y.add(pay(p)?);
    }
    if let Some(v) = o.get("plans") {
        y.plans = v.as_array().ok_or("plans must be a list")?.iter().map(plan).collect::<Result<_, _>>()?;
    }
    y.died = flag(o, "died")?;
    y.cpp_election_filed = flag(o, "CPT30")?;
    Ok(y)
}

/// A T4 slip as the oracle writes it: `slipJson`.
fn t4_json(s: &T4) -> Value {
    let mut o = Map::new();
    o.insert("box10".to_string(), s.place.code().into());
    put(&mut o, "box24", Some(s.insurable_earnings));
    put(&mut o, "box26", Some(s.pensionable_earnings));
    put(&mut o, "box14", s.employment_income);
    put(&mut o, "box16", s.cpp);
    put(&mut o, "box16A", s.cpp2);
    put(&mut o, "box17", s.qpp);
    put(&mut o, "box17A", s.qpp2);
    put(&mut o, "box18", s.ei);
    put(&mut o, "box20", s.pension_contributions);
    put(&mut o, "box22", s.income_tax);
    put(&mut o, "box44", s.union_dues);
    put(&mut o, "box46", s.donations);
    put(&mut o, "box52", s.pension_adjustment);
    put(&mut o, "box55", s.qpip);
    put(&mut o, "box56", s.qpip_insurable_earnings);
    put(&mut o, "box29", s.employment_code.map(|w| i64::from(w.code())));
    put(&mut o, "box45", s.dental_benefits_code);
    let marks: Vec<&str> = [("CPP", s.cpp_exempt), ("EI", s.ei_exempt), ("QPIP", s.qpip_exempt)].iter().filter(|m| m.1).map(|m| m.0).collect();
    if !marks.is_empty() {
        o.insert("box28".to_string(), marks.into());
    }
    if !s.other_information.is_empty() {
        let codes: Map<String, Value> = s.other_information.iter().map(|(c, x)| (c.to_string(), Value::from(*x))).collect();
        // Every code is there once, and `code` finds it.
        assert_eq!(codes.len(), s.other_information.len());
        assert!(s.other_information.iter().all(|(c, x)| s.code(*c) == Some(*x)));
        o.insert("codes".to_string(), codes.into());
    }
    Value::Object(o)
}

/// An RL-1 slip as the oracle writes it: `rl1Json`.
fn rl1_json(s: &Rl1) -> Value {
    let mut o = Map::new();
    put(&mut o, "boxG", Some(s.pensionable_earnings));
    put(&mut o, "boxI", Some(s.qpip_insurable_earnings));
    put(&mut o, "boxA", s.employment_income);
    put(&mut o, "boxBA", s.qpp);
    put(&mut o, "boxBB", s.qpp2);
    put(&mut o, "boxC", s.ei);
    put(&mut o, "boxD", s.pension_contributions);
    put(&mut o, "boxE", s.income_tax);
    put(&mut o, "boxF", s.union_dues);
    put(&mut o, "boxH", s.qpip);
    put(&mut o, "boxN", s.donations);
    put(&mut o, "boxO", s.other_income);
    if let Some(code) = s.other_income_code {
        o.insert("codeO".to_string(), code.into());
    }
    for (letter, x) in &s.lettered_boxes {
        assert_eq!(s.lettered_box(letter), Some(*x));
        o.insert(format!("box{letter}"), (*x).into());
    }
    if !s.blank_box_codes.is_empty() {
        let codes: Map<String, Value> = s.blank_box_codes.iter().map(|(c, x)| (c.to_string(), Value::from(*x))).collect();
        assert_eq!(codes.len(), s.blank_box_codes.len());
        assert!(s.blank_box_codes.iter().all(|(c, x)| s.code(c) == Some(*x)));
        o.insert("codes".to_string(), codes.into());
    }
    // Box O by kind: the kinds add up to the box.
    let kinds = [
        "CA", "CB", "CC", "CD", "RA", "RB", "RC", "RD", "RG", "RH", "RI", "RJ", "RK", "RL", "RM", "RN", "RO", "RP", "RQ", "RR", "RS", "RT", "RU",
        "RV", "RX",
    ];
    assert_eq!(kinds.iter().filter_map(|k| s.box_o(k)).sum::<i64>(), s.other_income.unwrap_or(0));
    Value::Object(o)
}

/// The slips as the oracle writes them: the end of `runT4`.
pub fn json(x: &Slips) -> Value {
    let mut o = Map::new();
    o.insert("slips".to_string(), x.t4.iter().map(t4_json).collect::<Vec<_>>().into());
    o.insert("check".to_string(), super::review::json(&x.review));
    if let Some(l) = &x.pension_limits {
        let mut p = Map::new();
        put(&mut p, "most", Some(l.maximum));
        put(&mut p, "over", Some(l.excess));
        put(&mut p, "profitSharingMost", Some(l.profit_sharing_maximum));
        put(&mut p, "profitSharingOver", Some(l.profit_sharing_excess));
        o.insert("pension".to_string(), p.into());
    }
    if let Some(s) = &x.rl1 {
        o.insert("rl1".to_string(), rl1_json(s));
    }
    Value::Object(o)
}

/// The result of a request.
pub fn run(j: &Value) -> Result<Value, Refused> {
    Ok(json(&request(j)?.slips()?))
}
